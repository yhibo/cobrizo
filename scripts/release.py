#!/usr/bin/env python3
"""Prepare a signed cobrizo release. Only --execute writes to the repository."""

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
    git("-c", f"gpg.ssh.allowedSignersFile={SIGNERS}", "-c",
        "gpg.minTrustLevel=fully", f"verify-{kind}", ref)
    # Git may also trust GPG keys configured on a maintainer's machine.
    obj = git("cat-file", "-p", ref)
    marker = "-----BEGIN SSH SIGNATURE-----"
    if kind == "commit":
        valid = "gpgsig " + marker in obj.partition("\n\n")[0].splitlines()
    else:
        valid = obj.endswith("-----END SSH SIGNATURE-----") and marker in obj
    if not valid:
        raise SystemExit(f"Missing SSH signature on {ref}")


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


def check_versions(packages, version):
    lock = read("Cargo.lock")
    for package in packages:
        manifest = tomllib.loads(read(MANIFESTS[package]))["package"]
        if (manifest["name"], manifest["version"]) != (package, version):
            raise SystemExit(f"{package} does not match {version}")
        if lock_version(lock, package, version) != lock:
            raise SystemExit(f"Stale Cargo.lock for {package}")
    lock = read("fuzz/Cargo.lock")
    if lock_version(lock, "cobrizo", version) != lock:
        raise SystemExit("Stale fuzz/Cargo.lock")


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
    # Cargo requires local path dependencies to satisfy their declared versions.
    for path in ["fuzz/Cargo.toml"]:
        text = changes.get(path, read(path))
        for package in packages:
            pattern = rf'^(\s*{re.escape(package)}\s*=\s*\{{(?=[^}}]*\bpath\s*=)[^}}]*\bversion\s*=\s*")[^"]+'
            text = re.sub(pattern, lambda m: m[1] + version, text, flags=re.M)
        changes[path] = text
    changes["CHANGELOG.md"] = changelog(tag, version)
    citation = replace_one(read("CITATION.cff"), r"^(version: ).*$", f'"{version}"')
    released = f'date-released: "{date.today().isoformat()}"'
    if "date-released:" in citation:
        citation = re.sub("^date-released: .*$", released, citation, flags=re.M)
    else:
        citation += released + "\n"
    changes["CITATION.cff"] = citation
    return {path: data for path, data in changes.items() if data != read(path)}


def commit(changes, tag, packages, version):
    before = git("rev-parse", "HEAD")
    originals = {path: Path(path).read_bytes() for path in changes}
    try:
        for path, data in changes.items():
            Path(path).write_text(data, encoding="utf-8")
        check_versions(packages, version)
        subprocess.run(["cargo", "metadata", "--format-version", "1", "--locked", "--offline"],
                       stdout=subprocess.DEVNULL, check=True)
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
    parser.add_argument("--tag-only", action="store_true", help="Tag an already versioned commit")
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--dry-run", action="store_true", help="Preview only (default)")
    mode.add_argument("--execute", action="store_true", help="Sign the commit and annotated tag")
    parser.add_argument("--push", action="store_true", help="With --execute, push main and the tag atomically")
    args = parser.parse_args()
    if not re.fullmatch(VERSION, args.version):
        parser.error("expected SemVer without build metadata")
    if args.push and not args.execute:
        parser.error("--push requires --execute")
    packages = list(MANIFESTS)
    tag = "v" + args.version
    if git("tag", "--list", tag):
        parser.error(f"{tag} already exists")
    if args.execute:
        if git("branch", "--show-current") != "main" or git("status", "--porcelain"):
            parser.error("execution requires a clean main checkout")
        if git("config", "--get", "gpg.format") != "ssh":
            parser.error("configure Git SSH signing before release")
        if args.push and git("ls-remote", "--tags", "origin", f"refs/tags/{tag}"):
            parser.error(f"{tag} already exists on origin")

    print(f"Prepare {tag} at {git('rev-parse', '--short', 'HEAD')}")
    if args.tag_only:
        check_versions(packages, args.version)
    else:
        changes = prepare(packages, args.version, tag)
        if not changes:
            parser.error("nothing to update, use --tag-only")
        for path in changes:
            print(f"  {path}")
        if args.execute:
            commit(changes, tag, packages, args.version)
    if not args.execute:
        print("Dry run. Use --execute to sign locally.")
        return
    verify_signature("commit", "HEAD")
    git("tag", "-s", tag, "-m", f"Release {tag}")
    verify_signature("tag", f"refs/tags/{tag}")
    if args.push:
        git("push", "--atomic", "origin", "main", f"refs/tags/{tag}")
    else:
        print(f"Push main, wait for green CI, then run git push origin refs/tags/{tag}")


if __name__ == "__main__":
    main()
