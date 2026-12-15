# AGENTS.md

Repository contract for AI coding agents and automated contributors working in `cobrizo`. Human contributors share the same rules in [CONTRIBUTING.md](CONTRIBUTING.md), [SECURITY.md](SECURITY.md), and [docs/releasing.md](docs/releasing.md).

## Architecture map

| Path | Responsibility |
| --- | --- |
| `src/` | Async Mercado Pago Rust SDK (pooled rustls HTTP client, idempotency, Checkout Pro, Orders, Payments, QR, Point, Refunds, Subscriptions, Customers, Webhooks) |
| `examples/` | 25 credential-free loopback/offline executable examples (all run in CI with `test = true`) |
| `tests/` | Contract tests, property tests, and lifecycle regressions on local loopback listeners |
| `benches/` | Offline microbenchmarks (`offline`) |
| `fuzz/` | Fuzz targets for parsers and webhook signature verification |
| `docs/` | API coverage map, Argentina verification evidence, product compatibility, licensing, and release guide |
| `llms.txt` | Canonical plain-text index for answer engines and LLM tooling |
| `.github/` | CI contracts, dependency security, PR checks, release workflow, and `scripts/check_docs.py` |
| `scripts/release.py` | Local signed release helper (`--dry-run` default) |

## Non-negotiable invariants

- **Safety and MSRV.** Edition 2024, MSRV `1.90`, `#![forbid(unsafe_code)]`. Keep `cargo fmt --all --check`, `cargo clippy --frozen --all-targets --all-features -- -D warnings`, and `RUSTDOCFLAGS="-D warnings" cargo doc --frozen --all-features --no-deps` clean.
- **No live credentials or real payment data.** Default tests and examples run 100% offline against loopback listeners with synthetic fixtures. Preserve token/secret redaction in errors and debug output. Never commit live or test access tokens, webhook secrets, buyer PII, or raw provider captures.
- **License & publication status.** Check [docs/licenses.md](docs/licenses.md) before modifying `Cargo.toml` licensing or `publish = false`.
- **Documentation parity.** Keep English (`README.md`) and Argentine Spanish (`README.es.md`) code examples identical, link every example from both READMEs, and keep `llms.txt` links canonical (`https://github.com/yhibo/cobrizo/blob/main/...`). Always pass `python3 .github/scripts/check_docs.py`.
- **Git and attribution.** Follow Trunk-Based Development with Conventional Commits (`feat:`, `fix:`, `docs:`, `ci:`, `chore:`, etc.). Sign commits and release tags cryptographically. Do not add AI co-author trailers (`Co-Authored-By`) to commits or PRs.

## Verification commands

```sh
python3 .github/scripts/check_docs.py
cargo fmt --all -- --check
cargo clippy --frozen --all-targets --all-features -- -D warnings
cargo test --frozen
cargo test --frozen --all-features
RUSTDOCFLAGS="-D warnings" cargo doc --frozen --all-features --no-deps
```
