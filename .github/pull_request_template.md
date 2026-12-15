## Summary

<!-- Describe what changed and why. Use a Conventional Commit PR title (e.g. feat(qr): ..., fix(webhooks): ..., docs: ...). -->

## Verification

- [ ] `python3 .github/scripts/check_docs.py`
- [ ] `cargo fmt --all -- --check`
- [ ] `cargo clippy --frozen --all-targets --all-features -- -D warnings`
- [ ] `cargo test --frozen --all-features`
- [ ] `RUSTDOCFLAGS="-D warnings" cargo doc --frozen --all-features --no-deps`
- [ ] No live credentials, webhook secrets, merchant records, or real payment payloads included
- [ ] Updated `README.md` / `README.es.md`, `docs/coverage.md`, and `CHANGELOG.md` where applicable
