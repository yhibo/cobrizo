# Offline parser fuzzing

The [independent fuzz workspace](../fuzz/Cargo.toml) is unpublished. It has no account access or HTTP calls. Keep its corpus synthetic. LibFuzzer may print and save the failing input.

- `webhook` passes arbitrary bytes to the untrusted notification parser. It also reads a signature followed by optional newline-separated request and data IDs. It checks clock boundaries and resource binding using the public vector from [notification verification](notifications.md).
- `values` checks plain-text and JSON decoding of amounts and identifiers. Accepted amounts must preserve every decimal digit across JSON strings and numbers. IDs must survive JSON round trips without becoming an empty or relative path segment.

With Rust nightly and [cargo-fuzz](https://rust-fuzz.github.io/book/cargo-fuzz.html) installed, run from the repository root. Start with a clean disposable corpus directory for a repeatable smoke run.

```sh
mkdir -p fuzz/corpus/webhook fuzz/corpus/values
printf '%s' 'ts=1742505638683,v1=9f7945a773a7ef79c1296f378ebc52b6f650533a2b395c7f8e78f05c931613e7' > fuzz/corpus/webhook/signature
printf '%s' '{"type":"order","data":{"id":"ORD42","type":"qr"}}' > fuzz/corpus/webhook/notification
printf '%s' '9007199254740993.10' > fuzz/corpus/values/decimal
printf '%s' '"ORD42"' > fuzz/corpus/values/id
cargo +nightly fuzz run --dev webhook -- -seed=3429 -runs=10000 -max_len=4096 -timeout=10
cargo +nightly fuzz run --dev values -- -seed=3429 -runs=10000 -max_len=4096 -timeout=10
cargo audit --file fuzz/Cargo.lock
cargo deny --config deny.toml --manifest-path fuzz/Cargo.toml check
```

The QR checkpoint at `f93434a` passed 10,000 executions per target with AddressSanitizer on aarch64-apple-darwin, cargo-fuzz 0.13.2 and Rust nightly `cb1dc3302`. At implementation revision `6ebfe94`, both targets completed 10,000 executions starting with an empty corpus and 10,000 more per target with the two documented seeds, using the same toolchain and limits. No crash was observed across those 40,000 executions. The seed and limits above describe a short run. Passing them cannot prove parser correctness. For a failure, minimize the input outside the repository and add a synthetic regression test before changing the parser.

[libfuzzer-sys](https://docs.rs/crate/libfuzzer-sys/0.4.13) is test tooling only. Its bundled runtime carries the [NCSA license](https://spdx.org/licenses/NCSA.html). Preserve all applicable notices if ever distributing that tooling. The SDK's runtime dependency graph excludes it.
