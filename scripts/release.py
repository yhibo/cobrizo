#!/usr/bin/env python3
"""Plan a release PR or check its merged commit. Only --execute writes locally."""

import argparse
from datetime import date
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tomllib

sys.dont_write_bytecode = True
ROOT = Path(__file__).resolve().parents[1]
SIGNERS = ROOT / ".github/release-signers"
MANIFESTS = {
    "cobrizo": "Cargo.toml",
}
NUMBER = r"(?:0|[1-9][0-9]*)"
IDENT = rf"(?:{NUMBER}|[0-9]*[A-Za-z-][A-Za-z0-9-]*)"
VERSION = rf"{NUMBER}\.{NUMBER}\.{NUMBER}(?:-{IDENT}(?:\.{IDENT})*)?"


def git(*args):
    return subprocess.check_output(["git", *args], text=True).strip()


def verify_signature(kind, ref):
    # Git may also trust GPG keys configured on a maintainer's machine.
    obj = git("cat-file", "-p", ref)
    marker = "-----BEGIN SSH SIGNATURE-----"
    if kind == "commit":
        valid = "gpgsig " + marker in obj.partition("\n\n")[0].splitlines()
    else:
        valid = obj.endswith("-----END SSH SIGNATURE-----") and marker in obj
    if not valid:
        hint = " A GitHub squash changes the signed commit." if kind == "commit" else ""
        raise SystemExit(f"Missing maintainer SSH signature on {ref}.{hint}")
    try:
        git("-c", f"gpg.ssh.allowedSignersFile={SIGNERS}", "-c",
            "gpg.minTrustLevel=fully", f"verify-{kind}", ref)
    except subprocess.CalledProcessError:
        raise SystemExit(f"Untrusted {kind} signature on {ref}") from None


def read(path):
    return Path(path).read_text(encoding="utf-8")


def replace_one(text, pattern, replacement):
    result, count = re.subn(pattern, lambda match: match[1] + replacement, text, flags=re.M)
    if count != 1:
        raise SystemExit(f"Expected exactly one match for {pattern!r}, found {count}")
    return result


def lock_version(text, package, version):
    # Touch local packages only. Preserve every external checksum and resolution.
    pattern = rf'(\[\[package\]\]\nname = "{re.escape(package)}"\nversion = ")[^"]+(?="\n(?!source = ))'
    return replace_one(text, pattern, version)


def release_date(text, version):
    sections = re.split("^## ", text, flags=re.M)
    title = f"[{version}]"
    if (len(sections) < 3 or sections[1].strip() != "[Unreleased]"
            or sum(section.startswith(title) for section in sections[2:]) != 1):
        raise SystemExit(f"Expected empty Unreleased and one {title} section in CHANGELOG.md")
    heading, _, notes = sections[2].partition("\n")
    match = re.fullmatch(re.escape(title) + r" - ([0-9]{4}-[0-9]{2}-[0-9]{2})", heading)
    if not match or not notes.strip():
        raise SystemExit(f"Expected dated release notes for {title} first in CHANGELOG.md")
    try:
        return date.fromisoformat(match[1]).isoformat()
    except ValueError:
        raise SystemExit("Invalid release date in CHANGELOG.md") from None


def check_versions(packages, version, changes=None):
    def load(path):
        return changes[path] if changes and path in changes else read(path)

    lock = load("Cargo.lock")
    for package in packages:
        manifest = tomllib.loads(load(MANIFESTS[package]))["package"]
        if (manifest["name"], manifest["version"]) != (package, version):
            raise SystemExit(f"{package} does not match {version}")
        if lock_version(lock, package, version) != lock:
            raise SystemExit(f"Stale Cargo.lock for {package}")
    dependency = tomllib.loads(load("fuzz/Cargo.toml"))["dependencies"].get("cobrizo")
    if (not isinstance(dependency, dict) or dependency.get("path") != ".."
            or dependency.get("version") != version):
        raise SystemExit(f"Expected local cobrizo {version} in fuzz/Cargo.toml")
    lock = load("fuzz/Cargo.lock")
    if lock_version(lock, "cobrizo", version) != lock:
        raise SystemExit("Stale fuzz/Cargo.lock")
    released = release_date(load("CHANGELOG.md"), version)
    citation = load("CITATION.cff")
    for key, value in (("version", version), ("date-released", released)):
        if re.findall(rf"^{key}:.*$", citation, re.M) != [f'{key}: "{value}"']:
            raise SystemExit(f"Expected {key} {value} in CITATION.cff")


def changelog(tag, version):
    text = read("CHANGELOG.md")
    heading = re.search(r"^## (?:[0-9.]+ · )?\[?Unreleased\]?[ \t]*$", text, re.M)
    if not heading:
        raise SystemExit("Missing Unreleased heading in CHANGELOG.md")
    remaining = text[heading.end():]
    next_section = re.search("^## ", remaining, re.M)
    split = next_section.start() if next_section else len(remaining)
    curated = remaining[:split].strip()
    if curated:
        section = f"## [{version}] - {date.today().isoformat()}\n\n{curated}"
    else:
        if not shutil.which("git-cliff"):
            raise SystemExit("Install git-cliff 2.14.2 to generate release notes")
        section = subprocess.check_output(
            ["git-cliff", "--use-branch-tags", "--unreleased", "--tag", tag, "--strip", "all"],
            text=True,
        ).strip()
        if not section.startswith(f"## [{version}]"):
            raise SystemExit("Review git-cliff output before releasing")
    return (text[:heading.start()] + "## [Unreleased]\n\n" + section + "\n\n"
            + remaining[split:]).rstrip() + "\n"


def prepare(packages, version, tag):
    changes = {}
    lock = read("Cargo.lock")
    for package in packages:
        path = MANIFESTS[package]
        changes[path] = replace_one(read(path), r'^(version\s*=\s*")[^"]+', version)
        lock = lock_version(lock, package, version)
    changes["Cargo.lock"] = lock
    changes["fuzz/Cargo.lock"] = lock_version(read("fuzz/Cargo.lock"), "cobrizo", version)
    changes["fuzz/Cargo.toml"] = replace_one(
        read("fuzz/Cargo.toml"), r'^(cobrizo\s*=\s*\{[^}]*\bversion\s*=\s*")[^"]+', version
    )
    changes["CHANGELOG.md"] = changelog(tag, version)
    citation = replace_one(read("CITATION.cff"), r"^(version: ).*$", f'"{version}"')
    released = f'date-released: "{release_date(changes["CHANGELOG.md"], version)}"'
    if "date-released:" in citation:
        citation = re.sub("^date-released: .*$", released, citation, flags=re.M)
    else:
        citation += released + "\n"
    changes["CITATION.cff"] = citation
    check_versions(packages, version, changes)
    return {path: data for path, data in changes.items() if data != read(path)}


def check_cargo():
    for path in ("Cargo.toml", "fuzz/Cargo.toml"):
        subprocess.run(["cargo", "metadata", "--manifest-path", path, "--format-version", "1",
                        "--locked", "--offline"], stdout=subprocess.DEVNULL, check=True)


def commit(changes, tag, packages, version):
    before = git("rev-parse", "HEAD")
    originals = {path: Path(path).read_bytes() for path in changes}
    try:
        for path, data in changes.items():
            Path(path).write_text(data, encoding="utf-8")
        check_versions(packages, version)
        check_cargo()
        git("add", "--", *changes)
        git("diff", "--cached", "--check")
        git("commit", "-S", "-m", f"chore(release): prepare {tag}", "--", *changes)
    except BaseException:
        if git("rev-parse", "HEAD") == before:
            git("restore", "--staged", "--", *changes)
            for path, data in originals.items():
                Path(path).write_bytes(data)
        raise


def main():
    os.chdir(ROOT)
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("version", help="X.Y.Z or X.Y.Z-rc.N, without a leading v")
    parser.add_argument("--tag-only", action="store_true", help="Check the signed release commit on main")
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--dry-run", action="store_true", help="Preview only (default)")
    mode.add_argument("--execute", action="store_true", help="Sign a local PR commit or, with --tag-only, a tag")
    parser.add_argument("--push", action="store_true", help="Retired. See docs/releasing.md")
    args = parser.parse_args()
    if not re.fullmatch(VERSION, args.version):
        parser.error("expected SemVer without build metadata")
    if args.push:
        parser.error("--push retired. Use a release PR and push only the verified tag after main CI (docs/releasing.md)")
    packages = list(MANIFESTS)
    tag = "v" + args.version
    if git("tag", "--list", tag):
        parser.error(f"{tag} already exists")
    if args.execute or args.tag_only:
        if git("--no-optional-locks", "status", "--porcelain"):
            parser.error("use a clean checkout")
        branch = git("branch", "--show-current")
        if args.tag_only and branch != "main":
            parser.error("--tag-only requires main")
        if not args.tag_only and (not branch or branch == "main"):
            parser.error("prepare the release commit on a PR branch")
    if args.execute and git("config", "--default", "openpgp", "--get", "gpg.format") != "ssh":
        parser.error("configure Git SSH signing before release")

    if args.tag_only:
        head = git("rev-parse", "HEAD")
        if head != git("rev-parse", "refs/remotes/origin/main"):
            parser.error("expected HEAD at the fetched origin/main tip")
        verify_signature("commit", head)
        check_versions(packages, args.version)
        check_cargo()
        if not args.execute:
            print(f"Local checks passed for {tag} at {head}. Signing, remote tags and CI were not tested.")
            return
        refs = git("ls-remote", "--refs", "origin", "refs/heads/main", f"refs/tags/{tag}")
        if refs != f"{head}\trefs/heads/main":
            parser.error(f"origin/main moved, was unavailable, or {tag} already exists on origin")
        git("tag", "-s", tag, "-m", f"Release {tag}", head)
        verify_signature("tag", f"refs/tags/{tag}")
        print(f"Verified local {tag} at {head}. Check main CI and release authorization before pushing.")
        return

    changes = prepare(packages, args.version, tag)
    if not changes:
        parser.error("nothing to update, use --tag-only")
    print(f"Release PR for {tag} (working tree at {git('rev-parse', '--short', 'HEAD')})")
    for path in changes:
        print(f"  {path}")
    if not args.execute:
        print("Preview only. No signing or tag eligibility checks were performed.")
        return
    commit(changes, tag, packages, args.version)
    verify_signature("commit", "HEAD")
    print("Open a release PR preserving the signed commit SHA. See docs/releasing.md.")


if __name__ == "__main__":
    main()
