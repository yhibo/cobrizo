# Verification record

[Verification by workflow](flows.md) · [Operation matrix](coverage.md) · [Go comparison](go-differential.md) · [Node comparison](differential.md) · [Open items](progress.md)

## What the evidence covers

The local fixtures exercise outgoing requests, response decoding, typed errors and recovery boundaries with synthetic data. The primary comparison used the Go 1.17.0 package at the [verified commit](go.md). Of 118 recorded cases, 115 matched on the compared properties. Two token exchanges omit an extra bearer credential and one preference omits an empty descriptor. Review the individual [Go outcomes](go-differential.md) before relying on a particular field.

The Go package ran 132 top-level tests. Its 22 integration cases were inventoried only. The secondary [Node package](upstream.md) ran 190 unit tests with 59 external cases excluded. Source case counts and Rust regression counts have different units. Aliases and helpers can exercise the same endpoint. See [Go mappings](go.json) and [Node mappings](node-coverage.json).

The [CI workflow](../.github/workflows/ci.yml) is configured for Linux on 1.90.0 and stable, and macOS on stable. Stable Linux also packages and builds the crate offline with `cargo package --frozen`. The [hosted run at f9c165d](https://github.com/yhibo/cobrizo/actions/runs/49198280357) passed on all three targets. Each ran 338 tests with default features and 366 with all features, including six doctests in each suite. The counts overlap. The all-features run skipped three external reads. The [Argentine Orders search](argentina-tests.md#checkout-api-orders-search) ran separately. Check [Actions](https://github.com/yhibo/cobrizo/actions/workflows/ci.yml) for each subsequent revision. CI needs public dependencies, uses read-only repository permissions and skips the opt-in external readbacks even with all features enabled.

Both Linux jobs in the [run at bfc1c93](https://github.com/yhibo/cobrizo/actions/runs/49352530882) passed 385 default and 430 all-feature tests, including six doctests per suite. Both ran all 25 examples. GitHub canceled the macOS job before assigning a runner. The same suites passed locally on macOS, along with strict Clippy, rustdoc and a release build. The [catalog revision](https://github.com/yhibo/cobrizo/commit/85425862443e258df18d414017b1315b11f8af49) passed 431 tests with all features locally, with seven external reads skipped.

At [245aecd](https://github.com/yhibo/cobrizo/commit/245aecdfe70f4653cad5e6015f7f4986885644cf), 434 all-feature tests passed locally on macOS including six doctests. Eight opt-in external reads were skipped. Formatting and strict Clippy passed. The [Visa credit offer check](argentina-tests.md#point-catalog-check) passed separately with the Argentine Point test application.

Local tests at `b30613d` passed with default features (369 tests) and all features (400 tests). The counts overlap and include six doctests each. The all-features suite skipped four opt-in reads. Strict Clippy and rustdoc passed. Separate Argentine checks covered [Customers](argentina-tests.md#customers-search-by-email), [Merchant Orders search](argentina-tests.md#merchant-orders-search) and [a virtual Point debit decline](argentina-tests.md#point-debit-decline).

At [`d8c9fe9`](https://github.com/yhibo/cobrizo/commit/d8c9fe99c34e068b9cdcb964e16fb519b1d29fb7), 146 focused all-feature tests passed locally. These cover the [empty Orders page and customer record comparisons](go-differential.md#orders-pagination-and-customer-records), saved cards and [QR recovery](qr.md#recovery-and-limits) when the returned limit differs from the requested one. To reproduce the selection, run the following command.

```sh
cargo test --locked --all-features --test recurring_flows --test wire --test node_variants --test go_models --test coverage --test safety --example qr_recovery
```

At [`a1ce334`](https://github.com/yhibo/cobrizo/commit/a1ce3345c010b8036faa1f4e9b49b35018870762), 237 focused checks passed with all features on macOS. Three opt-in external reads were skipped. Strict Clippy passed on all targets. The [additional Node comparisons](differential.md#orders-and-payment-expansion) and [migration notes](migration.md#orders-and-recurring-payments) describe the resulting changes. Reproduce the focused selection locally with the following command.

```sh
cargo test --all-features --locked --test qr_receipt_shape --test split_refund --test safety --test recurring_flows --test node_variants --test go --test guardrails --test checkout_compat --test sandbox --example qr_recovery --test expanded_payment --test coverage --test go_models --test checkout_flows --test wire --test point_response
```

At [`ad31e38`](https://github.com/yhibo/cobrizo/commit/ad31e38d2312d2610f3bf077eae66e16b3bb0a49), 79 focused checks passed on macOS, with three opt-in network reads skipped. They include [QR register and payload checks](../tests/qr_receipt_shape.rs), [Checkout receipt shapes](../tests/checkout_compat.rs), a seller lookup that stops before reading a sale, and recovery and refund examples. These use local fixtures. The [Go comparison](go-differential.md#checkout-mode-decoding) does not explain the service's `live_mode: true` responses.

```sh
cargo test --locked --all-features --test sandbox --test checkout_compat --test qr_receipt_shape --test checkout_flows --example checkout_mode --example qr_refund --example qr_recovery
```

At [`2ebeaea`](https://github.com/yhibo/cobrizo/commit/2ebeaea8c84f77a220e2fd3578875fbd5bfdb251), 47 focused local checks passed on macOS. Three opt-in network checks were skipped. Reproduce with `cargo test --locked --all-features --test sandbox --test checkout_compat --example checkout_mode`. The [new cases](../tests/checkout_compat.rs) reject contradictory result counts, duplicate mode keys and positional lists. See the [separate test-seller follow-up](argentina-tests.md#checkout-pro-via-preferences).

The [offline mode replay](../examples/checkout_mode.rs) added seven checks in [`763e637`](https://github.com/yhibo/cobrizo/commit/763e637db789e6e6379eed97f7c5df004d7dc55d). The local macOS suites passed 306 tests with default features and 331 with all features. Both totals include six doctests and overlap. Three opt-in external checks were skipped. [`afb9eed`](https://github.com/yhibo/cobrizo/commit/afb9eed410d33752b1af3e0d1129e7b84ce46be2) refines the Preferences diagnostics and adds cases to an existing replay test. The [browser key comparison](argentina-tests.md#checkout-environment-diagnostics) was a separate external check.

At [`b759eea`](https://github.com/yhibo/cobrizo/commit/b759eeac6a61a1efd28fc8d43645e073f9b4b0de) the macOS run passed 299 tests with default features and 324 with all features. Both counts include six doctests and overlap. The latter skipped three external reads. [Point scenarios](../tests/platform_flows.rs) now cover distinct event and response methods, plus a delayed `action_required` transition. See the [Argentine observations](argentina-tests.md#point-qr-decline-and-terminal-check) for the separate external checks and [the refund receipt](argentina-tests.md#point-qr-method-and-refund-receipt).

At [`c6cc6a4`](https://github.com/yhibo/cobrizo/commit/c6cc6a4e3f73cb8a01a90cc2eb463bf00a4dc975) the focused QR run on macOS passed 35 local checks and skipped three external reads. Run `cargo test --locked --all-features --test qr_lifecycle --test sandbox --example qr_recovery` for that subset. The [Argentine observations](argentina-tests.md#qr-pricing-and-item-categories) include a delayed expiry and two separately retrieved QR pricing configurations. No buyer payment was submitted for those orders.

At [`c679c67`](https://github.com/yhibo/cobrizo/commit/c679c6726a10241d02b37eb7b6247d058dd836f8) on macOS, the focused run passed 68 local tests and skipped three external readbacks. It included the QR and Checkout Pro examples, accreditation, cancellation, environment conflicts and sandbox controls. Reproduce this subset with `cargo test --locked --all-features --test hosted_cancel --test hosted_checkout --test sandbox --test checkout_flows --examples`. This count covers a subset of the suite and provides no new buyer payment evidence.

At [`85cab09`](https://github.com/yhibo/cobrizo/commit/85cab09202611ee1beb09cd3bfa0a748433c3b68) on macOS, the all-features suite passed 304 tests including nineteen local sandbox checks and six doctests. It skipped two opt-in external reads. [Separate queries of the original cart](argentina-tests.md#guest-card-form) checked that an order in `created` could not pass the accreditation test. The [guest order](argentina-tests.md#guest-card-approval) passed the same check. A later [Payments search](argentina-tests.md#payments-search-environment-conflict) raised an unresolved environment conflict.

At [`3941be3`](https://github.com/yhibo/cobrizo/commit/3941be3b176642d215c2ab8e2e7215a2396157ed) on macOS, the default suite passed 285 tests. The all-features suite passed 299 including fourteen local sandbox safeguards and skipped two external reads. Both counts include six doctests and overlap. Formatting, strict Clippy, rustdoc with warnings denied and all seven examples passed. See [workflow evidence](flows.md) and the separate [provider record](argentina-tests.md).

### Earlier baseline

At revision `8dc3904` on aarch64-apple-darwin, all three runs passed on 2026-12-12. The counts include four doctests. The `sandbox` feature adds five local safety cases and one ignored external readback. That [readback](#optional-sandbox-readback) also passed in a separate protected process. Neither the ordinary test run nor CI sends requests to Mercado Pago.

| Rust | Feature selection | Passed | Failed | Ignored |
|---|---|---:|---:|---:|
| 1.90.0 | All | 210 | 0 | 1 |
| 1.100.1 | Default | 205 | 0 | 0 |
| 1.100.1 | All | 210 | 0 | 1 |

The runs overlap. Do not sum their totals. Stable formatting, strict Clippy on all targets and features, rustdoc with warnings denied and both local examples passed. Release example measurements below are from the earlier `6ebfe94` checkpoint. In one earlier concurrent build a second compilation replaced the library artifact while rustdoc was reading it. The complete rerun passed including the four doctests. Use separate target directories for simultaneous toolchains.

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
cargo build --locked --release --examples
cargo bench --locked --bench offline
```

### Run every example

Fetch dependencies once. In Bash, run every binary and stop at the first failure. These programs need no credentials, browser, terminal hardware or external server. They exit automatically. For the method map see [executable examples](coverage.md#executable-examples).

```bash
set -euo pipefail
cargo fetch --locked
for path in examples/*.rs; do
  name="$(basename "$path" .rs)"
  cargo run --frozen --example "$name"
done
cargo test --frozen --examples
```

The [workflow](../.github/workflows/ci.yml) discovers every top-level Rust example. The loop executes each main function. The last command runs test functions, including negative cases. The [manifest](../Cargo.toml) enables those checks in the default suite. No example takes an access token from the environment. Sample write keys and resource IDs are synthetic. Generate and persist a unique key for each new real intent.

At an earlier checkpoint with only the eight QR example checks included, Rust 1.100.1 on aarch64-apple-darwin passed 213 tests by default and 218 with all features, with the external readback ignored. Both optimized binaries ran with only a system path in the environment. A clean checkout of the staged sources also passed both examples and their eight checks on Rust 1.90.0.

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

On 2026-12-14 cargo-audit scanned 174 primary and 163 fuzz lockfile dependencies against 1,645 advisories with no reported vulnerability. The two cargo-deny checks passed for advisories, bans, licenses and sources. The all-target graph includes two major versions of the procedural macro parser syn. The LLVM fuzz exception is unused in the main graph. These warnings remain visible. The native host duplicate check was empty. Feature inspection found AWS-LC and no active OpenSSL or ring dependency in the native graph. [Design](../PORTING.md) and [rights](licenses.md) describe the provider and license decisions.

## Order environment checks

The Checkout and QR test readers require the expected seller, site `MLA` and tag `test_user`. A reported seller country must agree with Argentina. The [Orders GET reference](https://www.mercadopago.com.ar/developers/es/reference/online-payments/checkout-pro/get-order/get) does not promise a `live_mode` field. The SDK preserves a boolean when supplied on an order or a payment. Both [`order::OrderResponse`](../src/order.rs) and [`qr::Order`](../src/qr/orders.rs) expose `reports_live_mode()`. This method returns true when the order or any payment explicitly reports live mode. The sandbox readers and the local QR and Checkout Pro examples stop on this signal. Missing fields and `false` cannot replace independent verification in the test panel. The [model compatibility notes](migration.md#order-response-fields) explain how malformed fields are handled.

## Provider readbacks

All ten external checks are ignored by default, including with `--all-features`. They accept only explicit test contexts outside CI. Use the [protected build and execution procedure](#optional-sandbox-readback) for each test. Only the applicable product-specific variables belong in the process. Check the application, country, test seller and **Prueba** selector independently. Never use production credentials. These tests issue GET requests only. A passing simulation or quote cannot establish production eligibility.

| Scenario | Exact test filter after `--ignored --exact` |
|---|---|
| [QR identity](#optional-sandbox-readback) | `isolated_qr_readback` |
| [QR accreditation](#qr-payment-accreditation) | `qr_accredited::isolated_qr_accredited_readback` |
| [Full QR refund](#qr-full-refund-readback) | `qr_accredited::isolated_qr_refunded_readback` |
| [Partial QR refund](#qr-partial-refund-readback) | `qr_accredited::isolated_qr_partially_refunded_readback` |
| [Static QR cancellation](#static-qr-cancellation) | `qr_accredited::isolated_qr_static_canceled_readback` |
| [Preference identity only](#preference-identity-only) | `checkout::isolated_preference_identity_only` |
| [Checkout](#optional-checkout-readback) | `checkout::isolated_checkout_readback` |
| [Uniform Visa catalog](#catalog-and-installments) | `catalog::isolated_catalog_readback` |
| [Visa credit offer](#catalog-and-installments) | `catalog::isolated_credit_offer_readback` |
| [Point](#point-cancellation) | `point::isolated_point_readback` |

### Catalog and installments

For either [catalog test](../tests/sandbox/catalog.rs), supply only `COBRIZO_TEST_ACCESS_TOKEN`, `COBRIZO_TEST_SELLER` and the corresponding `COBRIZO_TEST_CONTEXT` below. Supply the seller as 1–20 positive decimal digits without leading zeros. Both checks require the expected seller, MLA, AR, the test-user tag and DNI in the identification catalog. They cannot independently identify the application.

| Context | What the check requires |
|---|---|
| `confirmed-dedicated-mla-catalog-test` | All Visa rows must be active and explicitly marked `credit_card`. A matching single-payment quote suffices. |
| `confirmed-dedicated-mla-credit-offer` | Other catalog rows may have different types. A single quote must include both the baseline and an eligible plan with at least two installments. Plans from different quotes cannot be combined. |

Before requesting prices, both checks require one active Visa credit row whose stated limits allow ARS 1,000.00. Only the method ID and amount enter the [quote query](extensions.md#installment-quotes). The reader sends no BIN, issuer or card data. Both checks reject another method ID. The uniform check requires every quote to identify Visa credit explicitly and contain plans. The offer check skips quotes with a different or missing type and rows with no plans. Only explicit Visa credit quotes can count. Both checks reject malformed credit amounts and counts, including amounts that cannot be expressed in whole cents. The baseline is a single installment of ARS 1,000.00. Only plans whose stated limits permit that price count toward the result.

A successful offer check does not imply that every catalog entry or quote identified credit. A failure does not establish that financing is unavailable. A passing result cannot establish which plans a terminal will offer. See the [Point application result](argentina-tests.md#point-catalog-check).

### Point cancellation

Use [the Point test](../tests/sandbox/point.rs) only for a previously canceled test order on the standard virtual terminal. Set `COBRIZO_TEST_CONTEXT=confirmed-dedicated-mla-point-cancellation`. Supply `COBRIZO_TEST_ACCESS_TOKEN`, `COBRIZO_TEST_APPLICATION` and `COBRIZO_TEST_SELLER` from Prueba. Supply `COBRIZO_TEST_ORDER`, `COBRIZO_TEST_PAYMENT`, `COBRIZO_TEST_EXTERNAL_REFERENCE` and `COBRIZO_TEST_CENTS` from the original intent. The order ID starts with `ORDTST` and the payment ID with `PAY`. Each has a nonempty suffix of uppercase ASCII letters or digits, with a maximum of 64 bytes including the prefix. The original reference allows 1–64 ASCII letters, digits, underscores or hyphens. Use a positive integer amount in ARS cents without leading zeros and distinct positive decimal seller and application IDs.

The two reads require a test seller, the expected virtual terminal, ARS, `no_ticket`, the original order and its only payment. The payment must show `canceled_by_api`. This check cannot cancel anything. It models the [previously observed synchronous outcome](argentina-tests.md#point-api-cancellation). The new reader has local test coverage only.

## Optional sandbox readback

**The identity check passed separately on 2026-12-12.** The [operation record](argentina-tests.md) distinguishes this readback from separately authorized writes and the later [payment check](#qr-payment-accreditation). No production operation belongs in this test suite.

Run the synthetic checks with `cargo test --locked --features sandbox --test sandbox`. They exercise identity mismatches and a local HTTP server. External checks remain ignored.

1. Build **without credentials** so Cargo and dependency build scripts never inherit them. Run `cargo test --locked --features sandbox --test sandbox --no-run` and note the exact executable path Cargo prints for `tests/sandbox.rs`.
2. Before any API call, verify a dedicated Argentine QR application, test seller, test register and existing test order. In the [QR credentials panel](https://www.mercadopago.com.ar/developers/es/docs/qr-code/create-application), confirm the **Prueba** environment. Both test and production tokens can start with `APP_USR`. The shared API host and token prefix cannot establish the environment.
3. Inject the following values only into that test executable through a protected local process. Keep secrets and identifiers out of files, shell history, logs, CI and issue reports.

   | Variable | Source |
   |---|---|
   | `COBRIZO_TEST_ACCESS_TOKEN` | Access Token from **Prueba** |
   | `COBRIZO_TEST_APPLICATION`, `COBRIZO_TEST_SELLER` | Application number and user ID from the **test credential details**. The parent application number can differ. |
   | `COBRIZO_TEST_REGISTER` | Provider ID of the dedicated register |
   | `COBRIZO_TEST_ORDER`, `COBRIZO_TEST_EXTERNAL_REFERENCE` | Provider order ID and original external reference from the independently recorded test request |
   | `COBRIZO_TEST_CONTEXT` | `confirmed-dedicated-mla-qr-test` only after the preceding checks |

4. Run the executable directly with arguments `--ignored --exact isolated_qr_readback`. Check that exactly one test ran. It refuses to run when `CI` is set. The three GET requests check the expected seller with site `MLA` and tag `test_user`, [register ownership](https://www.mercadopago.com.ar/developers/es/reference/in-person-payments/qr-code/pos/get-pos/get) and the [QR order](https://www.mercadopago.com.ar/developers/es/reference/in-person-payments/qr-code/orders/get-order/get). The order must match the expected ID, seller, application, external reference and nonempty external register ID, with country `ARG` and currency `ARS`.

The test accepts positive decimal seller, application and register IDs up to 20 digits, an alphanumeric order ID beginning with `ORD` and an external reference in the QR request format. These are conservative input checks for this test. The seller tag is an additional safeguard. A missing tag, mismatch or lookup failure ends the check. The [create-order error table](https://www.mercadopago.com.ar/developers/es/reference/in-person-payments/qr-code/orders/create-order/post) mentions production credentials under `401 invalid_credentials`, conflicting with the [QR testing guide](https://www.mercadopago.com.ar/developers/es/docs/qr-code/test-integration). Stop on authentication failure. Never substitute production credentials.

A readback cannot prove QR signature delivery or the write lifecycle. Those require separately authorized isolated experiments. A Point simulation cannot substitute for a QR test.

### QR payment accreditation

**The accreditation check passed on December 14, 2026.** It confirmed [two mobile purchases with dynamic QR](argentina-tests.md#mobile-qr-purchase) and a [hybrid purchase](argentina-tests.md#hybrid-purchase-with-the-register-qr) in Argentina. The second dynamic order passed before its [full refund](argentina-tests.md#full-refund-of-a-dynamic-qr-order). The accreditation check rejects a refunded sale. An [expired Argentine test order](argentina-tests.md#dynamic-qr-expiry-and-accreditation) failed the accreditation check as expected. The [mobile test](https://www.mercadopago.com.ar/developers/es/docs/qr-code/test-integration/test-purchase) requires the Mercado Pago app and an Argentine buyer test account separate from the seller. The identity check above can pass on a canceled order. To check a completed QR purchase with one payment at full price, use the [dedicated test](../tests/sandbox/qr_accredited.rs) instead.

1. Build the same sandbox test executable without credentials. Verify the dedicated test application, seller, register, original order and reference independently, as described above.
2. Use the same protected input mechanism and replace `COBRIZO_TEST_CONTEXT` with `confirmed-dedicated-mla-qr-accreditation`. Supply `COBRIZO_TEST_PAYMENT` from the original order creation response (the alphanumeric ID beginning with `PAY`). Keep the numeric buyer receipt reference separate. Supply `COBRIZO_TEST_CENTS` from the original sale (positive integer ARS centavos without signs or leading zeros).
3. Set `COBRIZO_TEST_QR_MODE` to the mode stored on the original order. The only accepted values are `dynamic`, `static` and `hybrid`. Omission preserves the original `dynamic` check. A blank or unknown value fails locally. The response must include the exact expected mode. For a hybrid order, use `hybrid` even if the buyer scanned the register code.
4. Run only `--ignored --exact qr_accredited::isolated_qr_accredited_readback`. Check that exactly one test ran. It verifies the seller, register and original order using three GETs. The last GET uses the general order model so the same response also exposes reported chargebacks, cash-outs and splits.

The order must show automatic processing and one of the [documented successful QR details](qr.md#validate-the-sale). The only payment must report `processed/accredited`. The item subtotal, order total, paid total, payment amount and paid amount must match. Compare the returned items against the original cart separately. The check verifies the subtotal and excludes reported refunds, adjustments, additional attempts and multiple installments. This intentionally strict check requires `total_paid_amount`. The [QR GET reference](https://www.mercadopago.com.ar/developers/es/reference/in-person-payments/qr-code/orders/get-order/get) does not guarantee it. Even a valid purchase can remain unconfirmed if a required field is missing. An absent refund field cannot prove a zero balance. No readback can verify which phone scanned a QR or authorize delivery, cancellation or a refund.

### QR full refund readback

**This check passed on December 14, 2026** for the [full dynamic QR refund](argentina-tests.md#full-refund-of-a-dynamic-qr-order). This [optional test](../tests/sandbox/qr_accredited.rs) checks an existing refund by ID. It only sends three GET requests. It cannot create a refund.

1. Start with the protected inputs for [QR payment accreditation](#qr-payment-accreditation), including the original payment ID, full price in centavos and expected mode. Keep the same original order ID and reference.
2. Set `COBRIZO_TEST_CONTEXT` to `confirmed-dedicated-mla-qr-full-refund`. Set `COBRIZO_TEST_REFUND` to the refund ID from the original acknowledgement. This test accepts 1 to 64 ASCII letters or digits and rejects the order and payment IDs. If the acknowledgement was lost, keep the operation unresolved. Never infer an ID from the amount.
3. Run the compiled sandbox test executable with `--ignored --exact qr_accredited::isolated_qr_refunded_readback`. Check that exactly one test ran. The test refuses to run when `CI` is set.

This check covers a single full-price payment with exactly one full refund and no itemized refund allocations. The order and payment must both report `refunded/refunded`. The refund must be `processed` and reference the original payment. Its amount and the cumulative `refunded_amount` must match the original total. Missing totals, partial refunds and pending responses fail this strict check. See the [Argentine refund timeline](argentina-tests.md#full-refund-of-a-dynamic-qr-order) for the separate write and follow-up reads.

### QR partial refund readback

The [partial reader](../tests/sandbox/qr_accredited.rs) has synthetic coverage only. Start with the [QR purchase inputs](#qr-payment-accreditation) and use `COBRIZO_TEST_CONTEXT=confirmed-dedicated-mla-qr-partial-refund`. Add `COBRIZO_TEST_REFUND` from the original acknowledgement and `COBRIZO_TEST_REFUND_CENTS` from the independent intent. Use a positive integer with no leading zeros, strictly less than `COBRIZO_TEST_CENTS`. Run only `--ignored --exact qr_accredited::isolated_qr_partially_refunded_readback`.

The specific fixture expects one partial refund in `processed`, linked to the payment, and an exact cumulative refund amount. It conservatively expects the order to show `processed/partially_refunded` and payment to show `processed/accredited`. More than one refund or a pending result needs separate reconciliation. For multiple refunds see [the local example](../examples/qr_refund.rs).

## Static QR cancellation

Use the [QR purchase inputs](#qr-payment-accreditation) for a previously canceled test sale. Set `COBRIZO_TEST_CONTEXT=confirmed-dedicated-mla-qr-static-cancellation` and explicitly supply `COBRIZO_TEST_QR_MODE=static`. Run only `--ignored --exact qr_accredited::isolated_qr_static_canceled_readback`. The three reads verify the seller, register and original order. The order must report `canceled/canceled` and its only payment `canceled/canceled_by_api`. Reported paid, confirmed and refunded totals must be zero. The reader checks cart arithmetic and the original transaction ID. It cannot cancel an order or identify a [buyer decline](qr.md#an-open-order-after-a-scan).

The [Argentine cancellation run](argentina-tests.md#static-qr-cancellation-with-the-original-payment) passed with two item lines and a single payment ID.

## Preference identity only

Follow the [Checkout preparation](#optional-checkout-readback) with the test seller, application, access token, original resource ID, reference and amount. Use a separate context, `COBRIZO_TEST_CONTEXT=confirmed-dedicated-mla-preference-identity`, without a product or status variable. Run the compiled executable with `--ignored --exact checkout::isolated_preference_identity_only --nocapture`. Never provide a checkout link or card token.

The [Argentine run](argentina-tests.md#checkout-pro-via-preferences) matched one cart with `GET live_mode=None` and `search live_mode=Some(true)`. The direct GET omitted the field. Explicit null on the direct receipt fails decoding.

This test performs three GETs. It requires an exact Argentine test seller and a matching ARS subtotal. The direct receipt and the unique search result must agree on ID, application, collector and reference. The search must report MLA. An explicit country mismatch stops the check. It records both `live_mode` observations as `Some(true)`, `Some(false)` or `None`. These observations do not decide whether the two reads refer to the same cart. Malformed flags still fail decoding. A pass confirms identity only. The separate strict `preference` test continues to check the environment flag. Neither test opens the checkout or attempts a charge.

A separate [registered buyer checkout](argentina-tests.md#registered-buyer-approval) produced one paid Merchant Order with `is_test: true` and one linked, captured Visa payment with `live_mode: true` in search. This is evidence of a test approval. The direct payment and Merchant Order GETs remain outstanding. Run `cargo test --locked --test hosted_checkout conflicting_modes` to reproduce the search sequence and the hold on fulfillment with synthetic data.

## Optional Checkout readback

The [Checkout readback](../tests/sandbox/checkout.rs) is a separate, ignored test. It issues only GET requests and requires a pre-existing synthetic sale. Its [loopback checks](flows.md) run with the sandbox feature in CI. The [Argentine Checkout Pro Orders run](argentina-tests.md#checkout-pro-via-orders) verified the same created order with both `order` and `pro_created`. The [two-line cancellation](argentina-tests.md#cancellation-before-payment) used a separate controlled run. On December 13, 2026, `pro_accredited` passed twice on the same [third cart](argentina-tests.md#guest-card-approval). Its scope ends at Orders. A separate [Payments search](argentina-tests.md#payments-search-environment-conflict) produced an unresolved environment signal. An ordinary run that skips it provides no external evidence.

1. Build the executable without secrets as in the [QR instructions](#optional-sandbox-readback). Check the exact application, product, API, seller and **Prueba** environment in [Mercado Pago Developers](https://www.mercadopago.com.ar/developers/es/docs/your-integrations/application-details) independently. Never substitute another product's application or a production credential.
2. Use private process injection for the variables below, only on the compiled test executable. Do not pass credentials through Cargo, command arguments, logs, URLs or shared files.
3. Give that executable the arguments `--ignored --exact checkout::isolated_checkout_readback`. Check that exactly one test ran. It stops if `CI` is present or the seller lookup does not return the expected MLA test user. Treat missing fields and mismatches as unresolved.

| Variable | Expected input |
|---|---|
| `COBRIZO_TEST_CONTEXT` | `confirmed-dedicated-mla-checkout-test` |
| `COBRIZO_TEST_PRODUCT` | `preference`, `order`, `pro_created`, `pro_accredited`, `api_card_accredited`, `api_card_declined`, `api_card_refund_failed`, `api_card_auto_refund_failed`, `api_card_auto_partial_refund`, `rapipago`, `pagofacil` or `payment` |
| `COBRIZO_TEST_ACCESS_TOKEN`, `COBRIZO_TEST_SELLER` | Test access token and independently established test seller ID |
| `COBRIZO_TEST_RESOURCE` | The preference ID, an online test order ID starting with `ORDTST`, or a numeric payment ID |
| `COBRIZO_TEST_EXTERNAL_REFERENCE`, `COBRIZO_TEST_CENTS` | Unique sale reference and positive integer ARS centavos for the full sale |
| `COBRIZO_TEST_APPLICATION` | Expected test application ID for all products except `payment` |
| `COBRIZO_TEST_STATUS` | Independently expected status for `order` or `payment`. Use `created` for `pro_created`, `processed` for `pro_accredited`, `api_card_accredited`, `api_card_refund_failed`, `api_card_auto_refund_failed` or `api_card_auto_partial_refund`, `failed` for `api_card_declined` and `action_required` for `rapipago` or `pagofacil` |

For the [automatic Visa check in Argentina](argentina-tests.md#automatic-visa-approval) with `api_card_accredited`, also provide `COBRIZO_TEST_PAYMENT` with the original Orders payment ID starting with `PAY`. Use the dedicated Checkout API Orders test application. The seller must explicitly report Argentina. The order must use automatic processing. The reader expects a single Visa credit payment in one installment, exact paid amounts and `processed/accredited` on both resources. It checks line arithmetic when items are supplied and rejects other activity, mismatched transaction IDs and explicit live signals on the order or payment. The reader never accepts a browser token. Use the provider's test panel to verify the operation independently.

For `api_card_declined`, use the same seller and application checks with the **declined** order and payment IDs. If [HTTP 402](argentina-tests.md#visa-issuer-decline-after-http-402) left no IDs, reconcile the original reference first. Supply the verified payment ID as `COBRIZO_TEST_PAYMENT`. The reader expects `failed/failed` on the order, `failed/rejected_by_issuer` on its only payment, an explicit zero paid total and no positive payment activity. The issuer reason describes this one test case. Other failure details fail the check.

Use [`api_card_refund_failed`](argentina-tests.md#manual-visa-capture-and-a-failed-partial-refund) for manual capture or [`api_card_auto_refund_failed`](argentina-tests.md#partial-refund-after-automatic-capture) for automatic capture. Both require automatic processing and the exact, explicit capture mode. Provide the original `COBRIZO_TEST_PAYMENT` and set `COBRIZO_TEST_REFUND_CENTS` to the requested partial amount in centavos, strictly between zero and `COBRIZO_TEST_CENTS`. The reader checks an already captured Visa payment and a single failed refund with its own ID, matching transaction and amount. A pass confirms a failed attempt. It cannot confirm a successful refund or rule out a later change.

For an independently identified **successful** partial refund after automatic capture, select `api_card_auto_partial_refund` with `COBRIZO_TEST_STATUS=processed`. Provide the original `COBRIZO_TEST_PAYMENT`, partial `COBRIZO_TEST_REFUND_CENTS` and expected `COBRIZO_TEST_REFUND`. This fixture accepts a distinct refund ID of 1–64 ASCII letters or digits. It requires one processed refund linked to that payment, an exact refunded amount, the original gross amounts and `processed/partially_refunded` on both the order and payment. This mode has only synthetic coverage. See the [HTTP 422 investigation](refund-422.md).

Order and payment statuses use different vocabularies. The check accepts the [Orders states](https://www.mercadopago.com.ar/developers/es/reference/online-payments/checkout-pro/get-order/get), including `processing`, `expired` and `canceled`, and the [Payments states](https://www.mercadopago.com.ar/developers/es/reference/online-payments/checkout-pro-preferences/get-payment/get), including `in_process`, `in_mediation` and `cancelled`, only for the corresponding resource. Both allow `charged_back`. A match only confirms the expected state. An online GET cannot establish which checkout product created a sale, whether the creation response contained a link or whether anyone opened it.

For a [Checkout Pro cart](argentina-tests.md#guest-card-form) with no reported payment activity, `pro_created` checks more than `order`. It requires `manual` processing, `created` status and a matching subtotal from positive quantities and unit prices. Any reported item currency must be ARS. The check excludes listed payments, refunds, chargebacks, cash-outs, splits, taxes and payment method discounts. Reported shipping costs and marketplace fees must be zero. The check compares the subtotal only. Verify individual lines against the original cart separately.

If reported, the status detail must be `created` and the paid total must equal zero. An absent or null paid total cannot establish a zero balance. This mode does not open a link, check its validity period or authorize a purchase. On December 13, 2026, `pro_created` passed against the [original Argentine test cart](argentina-tests.md#guest-card-form) while neither value was reported. Local tests also cover an explicit zero and reject conflicting payment activity.

For a [simulated card approval](https://www.mercadopago.com.ar/developers/es/docs/checkout-pro-orders/integration-test/test-purchase-with-card), use `pro_accredited` only for one reported Visa credit payment in a single installment. The same manual cart checks apply. Require a single payment with an ID and [`processed` with detail `accredited`](https://www.mercadopago.com.ar/developers/es/docs/checkout-pro-orders/payment-management/status/order-status) on both the order and payment. The order's paid total, payment amount and paid amount must all equal the expected sale in centavos.

- Any reported confirmation or installment amounts must match the sale. Refunded amounts, tips and payment taxes must be zero when present. A reported partial refund, extra attempt or discount fails this check.
- If reported, the attempt number must be one and the capture mode must be `automatic_async`. The [guest checkout](argentina-tests.md#guest-card-approval) reported `attempt_number = 1` and omitted the attempt history after an email correction. The test distinguishes the permission to retry (`config.online.retries.allowed`) from a reported extra attempt. It cannot count form submissions.
- Missing reversal fields cannot establish a zero refund balance. The read cannot identify how the buyer signed in or which test cardholder name was entered. Record those observations separately without storing the customer's details. See the [negative control](argentina-tests.md#guest-card-form).

Run the approval and environment checks with synthetic data and no credentials.

```sh
cargo run --locked --example checkout_api
cargo test --locked --features sandbox --test sandbox api_card_
cargo test --locked --features sandbox --test sandbox partial_refund
cargo test --locked --features sandbox --test sandbox pro_accredited
cargo test --locked --features sandbox --test sandbox contradictory_mode
```

For an [unpaid Argentine voucher](https://www.mercadopago.com.ar/developers/es/docs/checkout-api-orders/integration-test/rapipago-pagofacil), select the exact network. The [Rapipago check](argentina-tests.md#checkout-api-via-orders-with-rapipago) passed with `rapipago` after processing. The [Pago Fácil check](argentina-tests.md#checkout-api-via-orders-with-pago-fácil) passed with `pagofacil` before cancellation. Generic `order` only checks the order-level identity, amount and expected state. A card challenge can also produce `action_required`.

Both network checks require automatic processing and one payment with an ID, the full amount and the expected `ticket` method. The order and payment must both report `action_required` and `waiting_payment`. The order must report zero paid. Any reported payment amounts for paid, confirmed or refunded funds must equal zero. The check rejects refunds, chargebacks, cash-outs and the other network. It checks for a nonblank barcode and an HTTPS URL matching the Argentine ticket path without opening it.

An early read during `processing` will fail. Recheck the existing order later within a bounded window. A canceled order fails the network check even if it still contains both instructions. Never display a canceled voucher. The readback does not cancel, compare the payment ID across states or establish that a barcode works.

The preference fixture must have priced ARS items and no shipping, discounts or other adjustments. The test checks the subtotal, any reported total, seller and application. It stops before search if the direct GET explicitly reports `live_mode: true` or supplies a malformed flag. An absent flag permits the search. The test still requires one matching [search result](https://www.mercadopago.com.ar/developers/es/reference/online-payments/checkout-pro-preferences/search-preferences/get) with site MLA and `live_mode: false`. The [single-result check](migration.md#preference-response-fields) rejects conflicting counts even when the sole visible row reports test mode. When a matching search reports live mode, the error distinguishes an omitted flag on the direct GET from an explicit test flag. A missing or null search flag gets a separate error. These messages contain no identifiers. A matching subtotal alone cannot confirm the cart lines. A missing, null or true search flag fails this check, as in the [Argentine run](argentina-tests.md#checkout-pro-via-preferences). The order check matches application, seller, site country, currency, amount, reference and status. A [direct payment lookup](https://www.mercadopago.com.ar/developers/es/reference/online-payments/checkout-pro-preferences/get-payment/get) checks seller, `live_mode: false`, amount, currency, reference and status. It cannot independently bind the application ID. Select the correct application in the portal before using this mode.

A pending, rejected or canceled receipt cannot establish payment. Reconcile the underlying transactions separately. This check does not authorize fulfillment, validate a browser session or establish webhook delivery.
