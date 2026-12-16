"""Offline contracts for the local release helper and tag workflow."""

from contextlib import redirect_stderr, redirect_stdout
import io
import json
import os
import re
import subprocess
import sys
import tomllib
import unittest
from unittest.mock import patch

import release
import verify_release as gate


class ReleaseTests(unittest.TestCase):
    def test_version_grammar(self):
        for good in ("0.1.0", "1.0.0-rc.1", "2.10.0-alpha.0"):
            self.assertRegex(good, "^" + release.VERSION + "$")
        for bad in ("v1.2.3", "1.2", "1.02.3", "1.2.3-rc.01", "1.2.3-", "1.2.3+x"):
            self.assertIsNone(re.fullmatch(release.VERSION, bad))

    def plan(self):
        version = "9.8.7-rc.1"
        notes = f"## [Unreleased]\n\n## [{version}] - 2026-01-02\n\n- Example"
        with patch.object(release, "changelog", return_value=notes):
            return version, release.prepare(list(release.MANIFESTS), version, "v" + version)

    def test_version_plan(self):
        version, edits = self.plan()
        for name, path in release.MANIFESTS.items():
            manifest = tomllib.loads(edits[path])
            self.assertEqual(manifest["package"]["version"], version)
            self.assertEqual(release.lock_version(edits["Cargo.lock"], name, version), edits["Cargo.lock"])
            for package, dep in manifest.get("dependencies", {}).items():
                if package in release.MANIFESTS and "version" in dep:
                    self.assertEqual(dep["version"], version)
        fuzz = tomllib.loads(edits["fuzz/Cargo.toml"])
        self.assertEqual(fuzz["dependencies"]["cobrizo"]["version"], version)
        self.assertIn(version, edits["fuzz/Cargo.lock"])
        self.assertIn('date-released: "2026-01-02"', edits["CITATION.cff"])

    def test_inconsistent_metadata_stops_release(self):
        version, edits = self.plan()
        for path, old, new in (
            ("Cargo.lock", version, "1.0.0"),
            ("fuzz/Cargo.lock", version, "1.0.0"),
            ("fuzz/Cargo.toml", version, "1.0.0"),
            ("fuzz/Cargo.toml", 'path = ".."', 'path = "."'),
            ("CITATION.cff", version, "1.0.0"),
            ("CITATION.cff", "2026-01-02", "2026-02-01"),
            ("CHANGELOG.md", "[Unreleased]", "[Unreleased]\n- Still pending"),
            ("CHANGELOG.md", "2026-01-02", "2026-02-30"),
            ("CHANGELOG.md", "- Example", ""),
        ):
            with self.subTest(path=path, old=old), self.assertRaises(SystemExit):
                release.check_versions(release.MANIFESTS, version, {**edits, path: edits[path].replace(old, new)})

    def test_tag_preview_requires_the_trusted_main_commit(self):
        sha = "a" * 40
        replies = {
            ("tag", "--list", "v0.1.0"): "",
            ("--no-optional-locks", "status", "--porcelain"): "",
            ("branch", "--show-current"): "main",
            ("rev-parse", "HEAD"): sha,
            ("rev-parse", "refs/remotes/origin/main"): sha,
            ("cat-file", "-p", sha): "gpgsig -----BEGIN PGP SIGNATURE-----",
        }

        def git(*args):
            if args[-2:] == ("verify-commit", sha):
                self.assertIn(f"gpg.ssh.allowedSignersFile={release.SIGNERS}", args)
                self.assertIn("gpg.minTrustLevel=fully", args)
                raise subprocess.CalledProcessError(1, args)
            return replies[args]  # No other Git operations allowed in a preview.

        with (
            patch.object(sys, "argv", ["release.py", "0.1.0", "--tag-only", "--dry-run"]),
            patch.object(release, "git", side_effect=git),
            redirect_stderr(io.StringIO()) as errors,
        ):
            with self.assertRaisesRegex(SystemExit, "Missing maintainer SSH"):
                release.main()
            replies["cat-file", "-p", sha] = "gpgsig -----BEGIN SSH SIGNATURE-----"
            with self.assertRaisesRegex(SystemExit, "Untrusted commit"):
                release.main()
            replies["rev-parse", "refs/remotes/origin/main"] = "b" * 40
            with self.assertRaises(SystemExit):
                release.main()
            self.assertIn("origin/main tip", errors.getvalue())

            replies["rev-parse", "refs/remotes/origin/main"] = sha
            with (
                patch.object(release, "verify_signature") as verify,
                patch.object(release, "check_versions") as versions,
                patch.object(subprocess, "run") as cargo,
                redirect_stdout(io.StringIO()),
            ):
                release.main()
                verify.assert_called_once_with("commit", sha)
                versions.assert_called_once_with(list(release.MANIFESTS), "0.1.0")
                self.assertEqual([call.args[0][3] for call in cargo.call_args_list],
                                 ["Cargo.toml", "fuzz/Cargo.toml"])

    def test_tag_creation_checks_the_remote_and_verifies_the_local_tag(self):
        head = "a" * 40
        tag = "v0.1.0"
        lookup = ("ls-remote", "--refs", "origin", "refs/heads/main", "refs/tags/" + tag)
        create = ("tag", "-s", tag, "-m", "Release " + tag, head)
        expected = head + "\trefs/heads/main"
        replies = {
            ("tag", "--list", tag): "",
            ("--no-optional-locks", "status", "--porcelain"): "",
            ("branch", "--show-current"): "main",
            ("config", "--default", "openpgp", "--get", "gpg.format"): "ssh",
            ("rev-parse", "HEAD"): head,
            ("rev-parse", "refs/remotes/origin/main"): head,
        }
        with (
            patch.object(sys, "argv", ["release.py", "0.1.0", "--tag-only", "--execute"]),
            patch.object(release, "git", side_effect=lambda *args: replies[args]) as git,
            patch.object(release, "verify_signature") as verify,
            patch.object(release, "check_versions"),
            patch.object(release, "check_cargo"),
            redirect_stderr(io.StringIO()),
            redirect_stdout(io.StringIO()),
        ):
            for reply in ("", "b" * 40 + "\trefs/heads/main",
                          expected + "\n" + head + "\trefs/tags/" + tag):
                with self.subTest(reply=reply), self.assertRaises(SystemExit):
                    replies[lookup] = reply
                    release.main()
                self.assertEqual(git.call_args.args, lookup)
            replies[lookup] = expected
            replies[create] = ""
            release.main()
            self.assertEqual(git.call_args.args, create)
            verify.assert_called_with("tag", "refs/tags/" + tag)
            verify.side_effect = [None, SystemExit("Untrusted tag")]
            with self.assertRaisesRegex(SystemExit, "Untrusted tag"):
                release.main()

    def test_prepare_only_commits_on_a_pr_branch(self):
        replies = {
            ("tag", "--list", "v0.1.0"): "",
            ("--no-optional-locks", "status", "--porcelain"): "",
            ("branch", "--show-current"): "main",
            ("config", "--default", "openpgp", "--get", "gpg.format"): "ssh",
            ("rev-parse", "--short", "HEAD"): "aa11bb2",
        }
        argv = ["release.py", "0.1.0", "--execute"]
        with (
            patch.object(sys, "argv", argv),
            patch.object(release, "git", side_effect=lambda *args: replies[args]),
            patch.object(release, "commit") as commit,
            patch.object(release, "prepare", return_value={"file": "data"}),
            patch.object(release, "verify_signature") as verify,
            redirect_stderr(io.StringIO()),
            redirect_stdout(io.StringIO()),
        ):
            with self.assertRaises(SystemExit):
                release.main()
            replies["branch", "--show-current"] = "release/0.1.0"
            release.main()
            argv.append("--push")
            with self.assertRaises(SystemExit):
                release.main()
            commit.assert_called_once()
            verify.assert_called_once_with("commit", "HEAD")

    def test_registry_policy(self):
        with patch.object(gate, "registered") as registered:
            self.assertEqual(gate.publication("cobrizo", "1.2.3-rc.1"), "prerelease")
            registered.assert_not_called()
            licensed = '[package]\nlicense = "MIT"\n'
            enabled = 'publish = ["crates-io"]'
            for manifest in ("[package]\n" + enabled, licensed, licensed + "publish = false",
                             licensed + "publish = true", licensed + 'publish = ["crates-io", "other"]'):
                with patch.object(gate, "read", return_value=manifest):
                    self.assertEqual(gate.publication("cobrizo", "1.2.3"), "disabled")
                    registered.assert_not_called()
            with patch.object(gate, "read", return_value=licensed + enabled):
                registered.side_effect = [False, True, False, True, True]
                for expected in ("bootstrap", "publish", "published"):
                    self.assertEqual(gate.publication("cobrizo", "1.2.3"), expected)

    def test_waits_for_main_and_rejects_failed_ci(self):
        sha = "a" * 40

        def response(conclusion):
            return json.dumps({"workflow_runs": [
                {"head_sha": sha, "status": "completed", "conclusion": conclusion, "html_url": "local"}
            ]})

        with patch.object(gate, "WORKFLOWS", ["check.yml"]), patch("time.sleep") as sleep:
            with patch.object(subprocess, "check_output", side_effect=[
                '{"workflow_runs": []}', response("success")
            ]) as api:
                gate.require_green("example/project", sha)
                sleep.assert_called_once()
                self.assertIn("branch=main&event=push&head_sha=" + sha, api.call_args.args[0][-1])
            with patch.object(subprocess, "check_output", return_value=response("failure")):
                with self.assertRaises(SystemExit):
                    gate.require_green("example/project", sha)


if __name__ == "__main__":
    os.chdir(release.ROOT)
    unittest.main()
