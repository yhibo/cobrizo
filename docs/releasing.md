# Releasing Cobrizo

Cobrizo follows **Trunk-Based Development**, **Semantic Versioning 2.0.0**, **Conventional Commits**, and a **signed-tag release pipeline** ([release workflow](../.github/workflows/release.yml)).

## Current distribution status

Check [distribution status](licenses.md) before enabling crates.io publication. While `publish = false` and no distribution license is set in `Cargo.toml`, pushing a signed `vX.Y.Z` tag builds a deterministic source archive with `SHA256SUMS`, attaches a GitHub **SLSA Build Provenance** attestation, generates grouped release notes from [`cliff.toml`](../cliff.toml), and publishes a GitHub Release while cleanly skipping crates.io upload.

## Prepare a release

Run [`scripts/release.py`](../scripts/release.py) from a clean, up-to-date `main` checkout. It defaults to `--dry-run`.

```sh
# 1. Verify docs, formatting, clippy, and offline contracts
python3 .github/scripts/check_docs.py
cargo fmt --all -- --check
cargo clippy --frozen --all-targets --all-features -- -D warnings
cargo test --frozen --all-features

# 2. Preview a release
python3 scripts/release.py 0.1.0 --tag-only

# Or bump version + CHANGELOG.md + CITATION.cff + Cargo.lock:
python3 scripts/release.py 0.2.0

# 3. Execute locally (creates signed commit and/or signed annotated tag)
python3 scripts/release.py 0.1.0 --tag-only --execute

# 4. Push main (if bumped) and push the signed tag
git push origin v0.1.0
```

Prerelease tags such as `v0.2.0-rc.1` automatically publish as GitHub prereleases and never publish to crates.io. Never move a published tag.

## Enabling crates.io Trusted Publishing (once licensed)

When a distribution license is selected and `Cargo.toml` sets `license = "..."` and `publish = ["crates-io"]`:

1. Perform the initial `cargo publish --locked --registry crates-io` upload manually using a short-lived token, then revoke the token.
2. Add a [Trusted Publisher](https://crates.io/docs/trusted-publishing) on crates.io:

| Field | Value |
| --- | --- |
| Provider | GitHub Actions |
| Repository owner | `yhibo` |
| Repository | `cobrizo` |
| Workflow filename | `release.yml` |
| GitHub environment | `crates-io` |

3. Subsequent stable `vX.Y.Z` tags publish automatically via OpenID Connect without storing a long-lived `CARGO_REGISTRY_TOKEN`.

## Verify downloaded release archives

```sh
sha256sum -c SHA256SUMS
gh attestation verify cobrizo-v0.1.0-source.tar.gz --repo yhibo/cobrizo
```
