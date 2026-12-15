#!/usr/bin/env python3
"""Check a signed release from a full checkout and wait for its exact main CI run."""

import json
import os
import re
import subprocess
import sys
import time
import tomllib
from urllib.error import HTTPError
from urllib.request import Request, urlopen

sys.dont_write_bytecode = True
from release import MANIFESTS, VERSION, check_versions, git, read, verify_signature


WORKFLOWS = ['ci.yml', 'dependencies.yml', 'pr-checks.yml']


def verify_tag(tag, sha):
    if not re.fullmatch("v" + VERSION, tag):
        raise SystemExit("Invalid release tag")
    package, version = "cobrizo", tag[1:]
    ref = "refs/tags/" + tag
    head = git("rev-parse", "HEAD")
    if git("rev-parse", "--verify", sha + "^{commit}") != head:
        raise SystemExit("Checkout does not match the event commit")
    git("merge-base", "--is-ancestor", head, "refs/remotes/origin/main")
    # Reject lightweight tags, nested tags and a signed object reused under another name.
    header = git("cat-file", "tag", ref).splitlines()[:3]
    if header != [f"object {head}", "type commit", f"tag {tag}"]:
        raise SystemExit("Tag must directly name the checked-out commit")
    verify_signature("tag", ref)
    verify_signature("commit", head)
    check_versions(MANIFESTS, version)
    return package, version, head


def require_green(repo, head):
    # An atomic push can start the tag workflow before GitHub queues main.
    pending = set(WORKFLOWS)
    deadline = time.monotonic() + 65 * 60
    while pending:
        for workflow in sorted(pending):
            url = (f"repos/{repo}/actions/workflows/{workflow}/runs"
                   f"?branch=main&event=push&head_sha={head}&per_page=1")
            runs = json.loads(subprocess.check_output(["gh", "api", url]))["workflow_runs"]
            if not runs or runs[0]["status"] != "completed":
                continue
            run = runs[0]
            if run["head_sha"] != head or run["conclusion"] != "success":
                raise SystemExit(f"Required CI failed: {run['html_url']}")
            print(f"Passed: {run['html_url']}")
            pending.remove(workflow)
        if pending:
            if time.monotonic() >= deadline:
                raise SystemExit(f"No successful main run for {sorted(pending)}")
            print(f"Waiting for {sorted(pending)} on {head}", flush=True)
            time.sleep(30)


def registered(path):
    request = Request("https://crates.io/api/v1/crates/" + path,
                      headers={"User-Agent": "release-ci (https://github.com/yhibo/cobrizo)"})
    try:
        with urlopen(request, timeout=20) as response:
            json.load(response)
            return True
    except HTTPError as exc:
        if exc.code == 404:
            return False
        raise


def publication(package, version):
    manifest = tomllib.loads(read(MANIFESTS[package]))["package"]
    registries = manifest.get("publish", ["crates-io"])
    if "-" in version:
        return "prerelease"
    if not manifest.get("license") or not registries or "crates-io" not in registries:
        return "disabled"
    if not registered(package):
        return "bootstrap"
    if registered(f"{package}/{version}"):
        return "published"
    return "publish"


def notes_range(tag_prefix):
    # Several packages can be tagged on the same commit. Exclude all tags
    # on HEAD, then find the nearest earlier annotated release of this package.
    tags = git("tag", "--merged", "HEAD^", "--list", tag_prefix + "[0-9]*")
    if not tags:
        return ""
    previous = git("describe", "--abbrev=0", "--match", tag_prefix + "[0-9]*", "HEAD^")
    return git("rev-parse", "refs/tags/" + previous + "^{commit}") + "..HEAD"


def main():
    tag = os.environ["GITHUB_REF_NAME"]
    package, version, head = verify_tag(tag, os.environ["GITHUB_SHA"])
    require_green(os.environ["GITHUB_REPOSITORY"], head)
    outputs = {
        "version": version,
        "notes_range": notes_range("v"),
        "prerelease": "-" in version,
        "package": package,
        "publication": publication(package, version),
    }
    with open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf-8") as output:
        for name, value in outputs.items():
            print(f"{name}={str(value).lower() if isinstance(value, bool) else value}", file=output)


if __name__ == "__main__":
    main()
