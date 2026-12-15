"""Offline contracts for the local release helper and tag workflow."""

import json
import os
import re
import subprocess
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

    def test_version_plan(self):
        version = "9.8.7-rc.1"
        with patch.object(release, "changelog", return_value="## [9.8.7-rc.1]"):
            edits = release.prepare(list(release.MANIFESTS), version, "v" + version)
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

    def test_registry_policy(self):
        with patch.object(gate, "registered") as registered:
            self.assertEqual(gate.publication("cobrizo", "1.2.3-rc.1"), "prerelease")
            registered.assert_not_called()
            with patch.object(gate, "read", return_value='[package]\npublish = false'):
                self.assertEqual(gate.publication("cobrizo", "1.2.3"), "disabled")
                registered.assert_not_called()
            with patch.object(gate, "read", return_value='[package]\nlicense = "MIT"'):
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
