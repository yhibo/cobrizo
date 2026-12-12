# Verification record

[Operation matrix](coverage.md) · [Go comparison](go-differential.md) · [Node comparison](differential.md) · [Open items](progress.md)

## What the evidence covers

The local fixtures exercise outgoing requests, response decoding, typed errors and recovery boundaries with synthetic data. The primary comparison used the Go 1.17.0 package at the [verified commit](go.md). Of 118 recorded cases, 115 matched on the compared properties. Two token exchanges omit an extra bearer credential and one preference omits an empty descriptor. Review the individual [Go outcomes](go-differential.md) before relying on a particular field.

The Go package ran 132 top-level tests. Its 22 integration cases were inventoried only. The secondary [Node package](upstream.md) ran 190 unit tests with 59 external cases excluded. Source case counts and Rust regression counts have different units. Aliases and helpers can exercise the same endpoint. See [Go mappings](go.json) and [Node mappings](node-coverage.json).

The [CI workflow](../.github/workflows/ci.yml) is configured for Linux on 1.90.0 and stable, and macOS on stable. No hosted result is claimed. CI needs public dependencies, uses read-only repository permissions and skips the ignored readback even with all features enabled.

## Independent checks

An independent reviewer compared the public interfaces and test names against both upstream trees. The transaction endpoints originally exposed only a subset of the Go receipt. The [wire regressions](../tests/wire.rs) now check the created cash-out, payment, refund and chargeback, plus an updated payment ID, amount and status. The [safety cases](../tests/guardrails.rs) require a recognizable receipt before a successful decode, support numeric seller and application IDs on recovery and reject implicit full captures through patches.

The primary and translated README use identical runnable samples and relative links. Independent local render checks covered narrow and desktop layouts in light and dark themes with no horizontal page or code overflow. The [simulator](../examples/qr.rs) and [amount example](../examples/payment.rs) ran from an independent clean clone. No live account or GitHub-hosted check was involved.

## Reproduce locally

Use Rust 1.90 or later, Cargo, a C toolchain and CMake. Install rustfmt and Clippy for the current stable toolchain. Fetch dependencies once with `cargo fetch --locked`. Use `--frozen` in place of `--locked` on a machine with the complete cache. Tests and examples use local sockets or in-memory data.

```sh
cargo fmt --all --check
cargo clippy --locked --all-targets --all-features -- -D warnings
cargo test --locked
cargo test --locked --all-features
cargo +1.90.0 test --locked --all-features
RUSTDOCFLAGS="-D warnings" cargo doc --locked --all-features --no-deps
cargo run --locked --example qr
cargo run --locked --example payment
cargo build --locked --release --examples
cargo bench --locked --bench offline
```

The [bench](../benches/offline.rs) measures order construction and encoding, response parsing and HMAC verification in separate loops. It uses a counting system allocator and 10,000 iterations per fixture. Results include allocation counter overhead and exclude networking and provider latency. See [fuzzing](fuzzing.md) for independent parser checks.

## Dependencies and advisories

```sh
cargo tree --locked -e features
cargo tree --locked --duplicates
cargo audit
cargo audit --file fuzz/Cargo.lock
cargo deny --locked check
cargo deny --config deny.toml --manifest-path fuzz/Cargo.toml --locked check
```

On 2026-12-12 cargo-audit scanned 169 primary and 163 fuzz lockfile dependencies against 1,641 advisories with no reported vulnerability. The two cargo-deny checks passed for advisories, bans, licenses and sources. The all-target graph includes two major versions of the procedural macro parser syn. The LLVM fuzz exception is unused in the main graph. These warnings remain visible. The native host duplicate check was empty. Feature inspection found AWS-LC and no active OpenSSL or ring dependency in the native graph. [Design](../PORTING.md) and [rights](licenses.md) describe the provider and license decisions.

## Optional sandbox readback

**Unverified.** No seller, payment, QR scan, signed delivery, refund, OAuth exchange, Point device or printer was exercised against a provider. No production operation belongs in this test suite. A developer portal session alone cannot establish a suitable test environment.

1. Follow [test credentials](https://www.mercadopago.com.ar/developers/es/docs/your-integrations/credentials) and [Argentine QR testing](https://www.mercadopago.com.ar/developers/es/docs/qr-code/test-integration). Independently verify a dedicated test application, test seller, register and existing QR test order. Never use a production token, customer or order. Do not rely on prefixes.
2. Only in a private local process with protected environment injection, supply `COBRIZO_TEST_ACCESS_TOKEN`, `COBRIZO_TEST_APPLICATION`, `COBRIZO_TEST_SELLER`, `COBRIZO_TEST_REGISTER` and `COBRIZO_TEST_ORDER`. The register must be the provider ID. Set `COBRIZO_TEST_CONTEXT` to `confirmed-dedicated-mla-qr-test` only after those checks. Do not save credentials in files, command history, CI or issue reports.
3. The explicit command is `cargo test --locked --features sandbox --test sandbox -- --ignored --exact isolated_qr_readback`. It uses the shared API host, refuses CI and checks the MLA test-user identity, register ownership, order, application and external register match. Stop if anything is ambiguous. It performs only reads.

A readback cannot prove QR signature delivery or the write lifecycle. Those require separately authorized isolated experiments. A Point simulation cannot substitute for a QR test.
