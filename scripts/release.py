#!/usr/bin/env python3
"""Prepare a signed SemVer release for cobrizo.

Defaults to --dry-run. Pass --execute to modify files, commit, and tag locally.
Never pushes automatically unless --push is also passed.
"""

from __future__ import annotations

import argparse
from datetime import date
from pathlib import Path
import re
import shutil
import subprocess
import tomllib

ROOT = Path(__file__).resolve().parents[1]
MANIFEST = ROOT / "Cargo.toml"
PACKAGE_NAME = "cobrizo"
SEMVER_RE = re.compile(
    r"^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)"
    r"(?:-([0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*))?"
    r"(?:\+([0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*))?$"
)


def run(cmd: list[str], *, check: bool = True, capture: bool = True) -> subprocess.CompletedProcess[str]:
    return subprocess.run(cmd, cwd=ROOT, text=True, check=check, capture_output=capture)


def git(*args: str, check: bool = True) -> str:
    return run(["git", *args], check=check).stdout.strip()


def validate_git_state(*, allow_branch: bool, allow_dirty: bool, tag: str) -> None:
    branch = git("rev-parse", "--abbrev-ref", "HEAD")
    if not allow_branch and branch != "main":
        raise SystemExit(f"Release must run from 'main' (currently on '{branch}'). Pass --allow-branch to override.")
    if not allow_dirty and git("status", "--porcelain"):
        raise SystemExit("Working tree is not clean. Commit or stash changes before preparing a release.")
    if git("tag", "-l", tag):
        raise SystemExit(f"Tag '{tag}' already exists locally.")
    for key, expected in (("gpg.format", "ssh"), ("commit.gpgsign", "true"), ("tag.gpgsign", "true")):
        actual = git("config", "--get", key, check=False)
        if actual != expected:
            raise SystemExit(f"Expected git config {key}={expected!r}, got {actual!r}.")
    if not git("config", "--get", "user.signingkey", check=False):
        raise SystemExit("git user.signingkey is not configured.")


def bump_manifest(new_version: str) -> tuple[str, str]:
    text = MANIFEST.read_text(encoding="utf-8")
    old_version = tomllib.loads(text)["package"]["version"]
    updated, count = re.subn(
        r'(?m)^(\[package\][\s\S]*?^version\s*=\s*")[^"]+(")',
        rf"\g<1>{new_version}\g<2>",
        text,
        count=1,
    )
    if count != 1:
        raise SystemExit(f"Could not update [package].version in {MANIFEST}")
    return old_version, updated


def bump_citation(path: Path, new_version: str) -> str | None:
    if not path.exists():
        return None
    text = path.read_text(encoding="utf-8")
    today = date.today().isoformat()
    text = re.sub(r'(?m)^version:\s*.*$', f'version: "{new_version}"', text, count=1)
    text = re.sub(r'(?m)^date-released:\s*.*$', f'date-released: "{today}"', text, count=1)
    return text


def update_changelog(path: Path, tag: str, version: str) -> str:
    today = date.today().isoformat()
    text = path.read_text(encoding="utf-8") if path.exists() else "# Changelog\n\n## [Unreleased]\n"
    unreleased_re = re.compile(r"(?m)^## (?:\[?Unreleased\]?|" + re.escape(version) + r" · Unreleased)\s*$")
    match = unreleased_re.search(text)
    if match:
        rest = text[match.end() :]
        next_heading = re.search(r"(?m)^## ", rest)
        body = rest[: next_heading.start()] if next_heading else rest
        tail = rest[next_heading.start() :] if next_heading else ""
        if body.strip():
            return text[: match.start()] + f"## [Unreleased]\n\n## [{version}] - {today}\n\n{body.strip()}\n\n" + tail
    if shutil.which("git-cliff"):
        proc = run(["git-cliff", "--unreleased", "--tag", tag, "--strip", "all"], check=False)
        if proc.returncode == 0 and proc.stdout.strip():
            section = proc.stdout.strip() + "\n"
            return f"# Changelog\n\n## [Unreleased]\n\n{section}\n" + re.sub(r"^# Changelog\s*", "", text)
    last_tag = git("describe", "--tags", "--abbrev=0", "--match", "v*", check=False)
    rev_range = f"{last_tag}..HEAD" if last_tag else "HEAD"
    raw = git("log", "--no-merges", "--format=%h %s", rev_range, check=False)
    lines = [f"## [{version}] - {today}", ""]
    for row in raw.splitlines():
        sha, _, subject = row.partition(" ")
        if subject.startswith("chore(release)"):
            continue
        lines.append(f"- {subject} (`{sha}`)")
    if len(lines) == 2:
        lines.append("- Maintenance release.")
    section = "\n".join(lines) + "\n"
    return f"# Changelog\n\n## [Unreleased]\n\n{section}\n" + re.sub(r"^# Changelog\s*", "", text)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("version", help="SemVer version without leading v (e.g. 0.1.0 or 0.2.0-rc.1)")
    parser.add_argument("--tag-only", action="store_true", help="Create signed tag on HEAD without modifying files")
    parser.add_argument("--execute", action="store_true", help="Apply changes (default is dry-run)")
    parser.add_argument("--push", action="store_true", help="Push branch and tag after --execute")
    parser.add_argument("--allow-branch", action="store_true", help="Allow running from a branch other than main")
    parser.add_argument("--allow-dirty", action="store_true", help="Skip clean worktree check")
    args = parser.parse_args()

    if not SEMVER_RE.fullmatch(args.version):
        raise SystemExit(f"Invalid SemVer version: {args.version!r}")
    if args.push and not args.execute:
        raise SystemExit("--push requires --execute")

    tag = f"v{args.version}"
    validate_git_state(
        allow_branch=args.allow_branch or not args.execute,
        allow_dirty=args.allow_dirty or not args.execute,
        tag=tag,
    )

    if args.tag_only:
        current = tomllib.loads(MANIFEST.read_text(encoding="utf-8"))["package"]["version"]
        if current != args.version:
            raise SystemExit(f"--tag-only requires Cargo.toml version {args.version}, found {current}")
        print(f"Plan (tag-only): create signed tag '{tag}' on HEAD ({git('rev-parse', '--short', 'HEAD')})")
        if not args.execute:
            print("Dry run complete. Re-run with --execute to create the signed tag.")
            return
        run(["git", "tag", "-s", tag, "-m", f"{PACKAGE_NAME} {args.version}"], capture=False)
        run(["git", "verify-tag", tag], capture=False)
        if args.push:
            run(["git", "push", "origin", tag], capture=False)
        else:
            print(f"\nSigned tag ready. Push with:\n  git push origin {tag}")
        return

    old_v, new_manifest = bump_manifest(args.version)
    print(f"Release plan for {PACKAGE_NAME} -> {args.version} (tag: {tag}):")
    print(f"  - Cargo.toml: {old_v} -> {args.version}")
    print("  - Cargo.lock: refresh lockfile")
    print("  - CHANGELOG.md: promote Unreleased / append release notes")
    if (ROOT / "CITATION.cff").exists():
        print("  - CITATION.cff: update version and date-released")
    print(f"  - git commit -S -m 'chore(release): prepare {tag}'")
    print(f"  - git tag -s {tag} -m '{PACKAGE_NAME} {args.version}'")

    if not args.execute:
        print("\nDry run complete. No files were modified. Re-run with --execute to apply.")
        return

    MANIFEST.write_text(new_manifest, encoding="utf-8")
    (ROOT / "CHANGELOG.md").write_text(update_changelog(ROOT / "CHANGELOG.md", tag, args.version), encoding="utf-8")
    citation_text = bump_citation(ROOT / "CITATION.cff", args.version)
    if citation_text is not None:
        (ROOT / "CITATION.cff").write_text(citation_text, encoding="utf-8")
    run(["cargo", "metadata", "--offline", "--format-version", "1"])

    files = ["Cargo.toml", "Cargo.lock", "CHANGELOG.md"]
    if (ROOT / "CITATION.cff").exists():
        files.append("CITATION.cff")
    run(["git", "add", "--", *files], capture=False)
    run(["git", "commit", "-S", "-m", f"chore(release): prepare {tag}"], capture=False)
    run(["git", "tag", "-s", tag, "-m", f"{PACKAGE_NAME} {args.version}"], capture=False)
    run(["git", "verify-commit", "HEAD"], capture=False)
    run(["git", "verify-tag", tag], capture=False)
    if args.push:
        run(["git", "push", "origin", "HEAD", tag], capture=False)
    else:
        print(f"\nSigned release commit and tag ready. Push with:\n  git push origin main {tag}")


if __name__ == "__main__":
    main()
