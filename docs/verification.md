# Verification record

[Operation matrix](coverage.md) · [Go comparison](go-differential.md) · [Node comparison](differential.md) · [Open items](progress.md)

## What the evidence covers

The local fixtures exercise outgoing requests, response decoding, typed errors and recovery boundaries with synthetic data. The primary comparison used the Go 1.17.0 package at the [verified commit](go.md). Of 118 recorded cases, 115 matched on the compared properties. Two token exchanges omit an extra bearer credential and one preference omits an empty descriptor. Review the individual [Go outcomes](go-differential.md) before relying on a particular field.

The Go package ran 132 top-level tests. Its 22 integration cases were inventoried only. The secondary [Node package](upstream.md) ran 190 unit tests with 59 external cases excluded. Source case counts and Rust regression counts have different units. Aliases and helpers can exercise the same endpoint. See [Go mappings](go.json) and [Node mappings](node-coverage.json).

The [CI workflow](../.github/workflows/ci.yml) is configured for Linux on 1.90.0 and stable, and macOS on stable. No hosted result is claimed. CI needs public dependencies, uses read-only repository permissions and skips the ignored readback even with all features enabled.

At implementation revision `6ebfe94`, each run below passed 194 ordinary tests and four doctests on aarch64-apple-darwin. The single ignored test is the protected sandbox readback. Formatting, strict Clippy on all targets and features, rustdoc with warnings denied, release example builds and both optimized executables passed locally.

| Rust | Feature selection | Passed | Failed | Ignored |
|---|---|---:|---:|---:|
| 1.90.0 | All | 198 | 0 | 1 |
| 1.100.1 | Default | 198 | 0 | 0 |
| 1.100.1 | All | 198 | 0 | 1 |

The runs exercise the same cases. Do not sum the totals. In one earlier concurrent build a second compilation replaced the library artifact while rustdoc was reading it. The complete rerun passed including the four doctests. Use separate target directories for simultaneous toolchains.

## Independent checks

The [Go comparison](go-differential.md) and [Node comparison](differential.md) record observed upstream behavior separately from defects found in this port. For example, a second Node request inherited options from an earlier write. Rust isolates those options. The missing receipt fields and the partial capture guard below were issues in the Rust preview.

An independent reviewer compared the public interfaces and test names against both upstream trees. The transaction endpoints originally exposed only a subset of the Go receipt. The [wire regressions](../tests/wire.rs) now check the created cash-out, payment, refund and chargeback, plus an updated payment ID, amount and status. The [safety cases](../tests/guardrails.rs) require a recognizable receipt before a successful decode, support numeric seller and application IDs on recovery and reject implicit full captures through patches.

The primary and translated README use identical runnable samples and relative links. Independent local render checks covered narrow and desktop layouts in light and dark themes with no horizontal page or code overflow. The [simulator](../examples/qr.rs) and [amount example](../examples/payment.rs) ran from an independent clean clone at `8a42af3`. The reviewer also ran the English and Spanish snippets in separate downstream projects, then ran the simulator in each. Both examples ran again locally on the corrected implementation. No live account or GitHub-hosted check was involved.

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

The [bench](../benches/offline.rs) measures order construction and encoding, response parsing and HMAC verification in separate loops. It uses a counting system allocator and 10,000 iterations per fixture. Results include allocation counter overhead and exclude networking and provider latency. The [parser checks](fuzzing.md) completed 40,000 libFuzzer executions across amounts, identifiers and webhook handling.

## Local measurements

Measured on a shared arm64 macOS host with Rust 1.100.1 and the release profile. After the initial bench run, five more executions of the same binary yielded these medians of the per-run means. Times varied substantially with competing builds. Allocation counts stayed constant. These figures describe only the fixtures, allocator and machine used here.

| Offline operation | Median µs per call | Observed range µs | Allocations | Reallocations | Bytes allocated |
|---|---:|---:|---:|---:|---:|
| Build and encode an Argentine QR order | 4.205 | 2.709–10.774 | 10 | 2 | 694 |
| Decode the order response | 13.710 | 6.770–31.839 | 19 | 0 | 1,088 |
| Verify the webhook vector | 1.899 | 1.119–3.525 | 1 | 0 | 5 |

With a cold release target, cached dependencies, incremental compilation off and one Cargo job, building the examples took 45 minutes 41 seconds elapsed under heavy contention. Aggregate user CPU time was 6 minutes 45 seconds. This includes example and development dependencies. The resulting QR example occupied 6,445,280 bytes and the payment example 1,315,152 bytes. Both ran successfully. Dynamic dependencies reported by `otool -L` were the Security and CoreFoundation frameworks, libiconv and libSystem. The sizes include the application and linked dependencies. They cannot predict the marginal cost of adding the crate to another binary.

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
