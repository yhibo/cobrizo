# Releasing Cobrizo

Cobrizo follows **Trunk-Based Development**, **Semantic Versioning 2.0.0**, **Conventional Commits**, and a **signed-tag release pipeline** ([release workflow](../.github/workflows/release.yml)).

## Current distribution status

Check [distribution status](licenses.md) before enabling crates.io publication. While `publish = false` and no distribution license is set in `Cargo.toml`, pushing a signed `vX.Y.Z` tag that passes the checks below builds a deterministic source archive with `SHA256SUMS`, attaches a GitHub **SLSA Build Provenance** attestation, generates grouped release notes from [`cliff.toml`](../cliff.toml), and publishes a GitHub Release. It skips the crates.io upload.

**Check the merge method first.** Each release needs a maintainer SSH signature on the exact commit that reaches `main`. A [GitHub squash](https://docs.github.com/en/pull-requests/reference/pull-request-merges) replaces that commit. If the protected branch cannot accept the original signed commit through a reviewed PR, keep the release on hold. Do not change branch protections or the signer list to make a check pass.

## Prepare the release PR

Use Python 3.11+ and Git configured for SSH signing. Install git-cliff 2.14.2 if the Unreleased section is empty. Start on an up-to-date `main`. Populate both offline caches and check the working tree.

```sh
cargo fetch --locked
cargo fetch --locked --manifest-path fuzz/Cargo.toml
python3 -B scripts/test_release.py
python3 .github/scripts/check_docs.py
cargo fmt --all -- --check
cargo clippy --frozen --all-targets --all-features -- -D warnings
cargo test --frozen --all-features
cargo package --frozen

# Preview proposed edits without signing or writing files.
python3 -B scripts/release.py 0.1.0 --dry-run
```

The stable Linux job also builds the unpacked crate with `cargo package --frozen`. This works while upload is disabled.

Even the first release needs a dated `CHANGELOG.md` entry and matching `CITATION.cff`. The [helper](../scripts/release.py) validates the proposed versions in both Cargo workspaces. A successful preview only describes a release PR. To create its signed commit on a clean branch, run the following when preparing an authorized release.

```sh
git switch -c release/0.1.0
python3 -B scripts/release.py 0.1.0 --execute
git rev-parse HEAD
```

Record that SHA. Review the diff and dates, push the branch and open a PR. Require all checks and verify that integration preserves the recorded SHA on `main`.

## Check and tag the merged commit

From a clean checkout, confirm that `HEAD` and the fetched `origin/main` both match the recorded SHA. Wait for successful push runs of **Offline contracts**, **Dependency security** and **PR & workflow checks** on that exact commit. The local preflight checks the fetched tip, SSH signature, versions, dates and offline Cargo metadata. It cannot confirm remote CI or the availability of a signing key.

```sh
git fetch origin --tags
git switch main
git merge --ff-only origin/main
git rev-parse HEAD
python3 -B scripts/release.py 0.1.0 --tag-only --dry-run
```

Only after the checks pass and publication is authorized, create the local signed annotated tag and push just that tag. Pushing triggers the release workflow. The helper rejects the old `--push` option to keep the PR and tag separate.

```sh
python3 -B scripts/release.py 0.1.0 --tag-only --execute &&
  git push origin refs/tags/v0.1.0
```

Execution rechecks the remote branch and tag before signing. If signature verification fails, the newly created tag may still exist locally. Stop and inspect it with `git show --no-patch v0.1.0`. Confirm the tag is absent on the remote with `git ls-remote --tags origin refs/tags/v0.1.0` before cleaning up an unpublished local attempt. Never push a tag that failed verification.

Prerelease tags such as `v0.2.0-rc.1` automatically publish as GitHub prereleases and never publish to crates.io. Never move a published tag.

## Enabling crates.io Trusted Publishing (once licensed)

The workflow requires a nonempty `license` and exactly `publish = ["crates-io"]` in `Cargo.toml`. Omitting the registry list keeps uploads disabled. Complete these steps only after approval of the distribution license and publication.

Review the package contents and verify the [registry prerequisites](https://doc.rust-lang.org/cargo/reference/publishing.html), including the publisher’s verified email. Use a clean checkout of the exact signed release commit.

```sh
cargo package --list --locked
cargo publish --dry-run --locked --registry crates-io
```

1. Perform the initial `cargo publish --locked --registry crates-io` upload manually using a short-lived token, then revoke the token.
2. Add a [Trusted Publisher](https://crates.io/docs/trusted-publishing) on crates.io with the settings below.

| Field | Value |
| --- | --- |
| Provider | GitHub Actions |
| Repository owner | `yhibo` |
| Repository | `cobrizo` |
| Workflow filename | `release.yml` |
| GitHub environment | `crates-io` |

Subsequent stable `vX.Y.Z` tags publish automatically via OpenID Connect without storing a long-lived `CARGO_REGISTRY_TOKEN`.

## Verify downloaded release archives

```sh
sha256sum -c SHA256SUMS
gh attestation verify cobrizo-v0.1.0-source.tar.gz --repo yhibo/cobrizo
```

## Signature and CI requirements

The workflow verifies both Git objects with the maintainer public key in [release-signers](../.github/release-signers). Update this file through a reviewed change when rotating the key. The annotated tag must name the exact checked-out commit and that commit must be reachable from `origin/main`. The verifier waits up to 65 minutes for push checks on that SHA. Never push a failed or unverified tag.
