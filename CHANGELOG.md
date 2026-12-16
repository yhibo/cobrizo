# Changelog

## 0.1.0 · Unreleased

- Added `order::Refund::online_partial` for one online payment, strict readback checks and an [HTTP 422 investigation](docs/refund-422.md). The Checkout API example checks the authorized payment before capture and verifies gross amounts and distinct refund IDs on readback.

- Verified [signed Checkout API delivery in Argentina](docs/argentina-tests.md#signed-order-webhook-and-automatic-capture) for a simulation and an online test purchase. The [local tests](tests/checkout_order_webhook.rs) cover missing notification IDs, conflicting environment flags and a failed refund on an accredited sale.
- Reproduced the [HTTP 422 partial refund failure after automatic capture](docs/argentina-tests.md#partial-refund-after-automatic-capture). Added an independent read-only check and extended the [executable example](examples/checkout_api.rs) to reconcile both capture modes.
- Mark HTTP 422 on any write as indeterminate while retaining `Failure::Validation`. [An Argentine manual capture](docs/argentina-tests.md#manual-visa-capture-and-a-failed-partial-refund) succeeded, and a subsequent rejected partial refund left a failed record. Added a read-only test for this outcome.
- Updated [Checkout API](examples/checkout_api.rs) to verify manual capture by GET after a brief or pending acknowledgment. Added local regressions for conflicting card terms, [partial refund reconciliation](tests/checkout_flows.rs) and [signed Orders notifications](tests/checkout_order_webhook.rs) that arrive before accreditation.
- Split [release preparation](docs/releasing.md) into a signed PR and a separate tag check. The helper rejects `--push` and checks both Cargo workspaces, the dated notes and the citation. Registry uploads require an explicit crates.io allowlist and a license.
- Confirmed [test buyer sign-in](docs/argentina-tests.md#hosted-checkout-from-a-preference) in Argentina. Recorded [empty Preferences and Payments searches](docs/argentina-tests.md#catalog-and-empty-searches-in-the-preferences-application) and a Visa credit quote that passed the offer check even though the separate catalog check failed.
- Confirmed a [registered test buyer’s Visa approval](docs/argentina-tests.md#registered-buyer-approval) in Argentina. The [Merchant Orders example](docs/checkout-pro.md#reconcile-a-registered-buyer) checks buyer identity. A [regression test](tests/hosted_checkout.rs) links a paid test order to a payment reporting `live_mode: true` after an empty filtered search. It keeps fulfillment on hold.

- Reconciled an [issuer decline after HTTP 402](docs/argentina-tests.md#visa-issuer-decline-after-http-402) without repeating the request. Added an optional `api_card_declined` readback and a local example.
- Verified [one automatic Visa payment](docs/argentina-tests.md#automatic-visa-approval) through Checkout API Orders in Argentina and added a [loopback example](examples/checkout_api.rs) for the original order and transaction IDs.
- Preserved optional [environment flags on Merchant Orders and their payments](docs/migration.md#merchant-order-search-results). The example now rejects contradictory signals before following a payment ID.
- Added read-only checks for [static QR cancellation](docs/verification.md#static-qr-cancellation), [preference identity](docs/verification.md#preference-identity-only) and an [automatic Visa order](docs/verification.md#optional-checkout-readback). The preference check can compare two receipts independently of the environment flags.
- Expanded the [local example set](docs/coverage.md#executable-examples) from eight to 25 programs. CI executes each one. Added a synthetic Axum webhook receiver and explicit checks for changed payment state, duplicate notifications and ambiguous refund responses.
- Added [read-only test variants](docs/verification.md#provider-readbacks) for catalog quotes, a previously canceled Point order and a single partial QR refund. Recorded [Point test outcomes](docs/argentina-tests.md#point-installment-preset).
- Updated the example and the credit check to validate every matching [Visa entry](docs/argentina-tests.md#point-catalog-check) before quoting. Duplicate method IDs alone no longer cause a rejection.
- Verified an [Argentine Visa credit quote](docs/argentina-tests.md#point-catalog-check) in the Point test application. The optional offer test checks single and multiple installments within one quote, with separate checks for type, price and eligibility limits.
- Verified a [simulated Point Visa Debit decline](docs/argentina-tests.md#point-debit-decline) by direct read and [a zero-match Merchant Orders response](docs/argentina-tests.md#merchant-orders-search) with a null list.
- Recorded a [Point refund request that returned 412](docs/argentina-tests.md#point-refund-after-simulated-accreditation). A local regression checks that only the follow-up read can retry.
- [Merchant order search results](docs/migration.md#merchant-order-search-results) preserve the difference between `elements: null` and an empty list. Named records and the `elements` key are required.
- Fixed [customer response decoding](docs/migration.md#named-checkout-and-qr-records) for numeric phone fields and unassigned address IDs. Added a local test for an isolated profile from creation through removal.
- Verified [customer creation, email searches with zero and one result and a read by ID](docs/argentina-tests.md#matching-a-customer-by-email-and-id) in the Argentine Checkout API test application.
- Verified a [full Argentine QR refund](docs/argentina-tests.md#full-refund-of-a-dynamic-qr-order) and added a [local regression](tests/qr_lifecycle.rs) for a refund still processing after acceptance. The [accreditation check](docs/verification.md#qr-payment-accreditation) now matches an explicitly selected QR mode and defaults to `dynamic`.
- Marked HTTP 402 write failures as potentially applied. Checkout can create an order even when one transaction fails. [Reconcile the original intent](docs/troubleshooting.md#reconciliation) before deciding whether to retry.

- Verified [two Argentine mobile QR purchases](docs/argentina-tests.md#mobile-qr-purchase) through their original orders and payments. The first payment reference matched the receipt. The second order [preserved a multiline description](docs/argentina-tests.md#multiline-description-after-payment) that the buyer’s Activity view omitted.
- Added exact optional minimum and maximum amounts to installment plans. Card settings now accept both documented card number length formats. Quote and card records require named fields. A [separate browser check](docs/argentina-tests.md#checkout-api-card-catalog) confirmed an issuer and installment options without creating a payment.

- Updated [customer and saved card decoding](docs/migration.md#named-checkout-and-qr-records) to require named records. Added coverage for duplicate IDs and environment flags, embedded cards and an empty email lookup.
- Verified an [empty second page in Argentine Checkout API Orders](docs/argentina-tests.md#checkout-api-orders-search). The [QR recovery example](docs/qr.md#recovery-and-limits) now stops before looking up an order if the returned limit differs from the requested page size.

- Added [full refunds for one split participant](docs/migration.md#orders-and-recurring-payments). Orders search now omits automatic offset and limit for page-based queries. QR, discount and refund records require named fields.
- Corrected the expansion header and preserved Mastercard network link IDs. Subscription update and search results now use strings for references and dates. Review the [source compatibility changes](docs/migration.md#orders-and-recurring-payments) and [Go and Node comparison](docs/upstream.md#go-and-node-check).

- Rejected positional arrays that could supply a test-mode flag, seller ID or QR code without named fields. The [migration notes](docs/migration.md#named-checkout-and-qr-records) cover the affected records and order items. The offline Checkout example now holds Payments search results with an inconsistent offset or limit for review.

- Fixed an ambiguous Preferences lookup. A visible row with `total: 1` could pass the test check despite `paging.total: 2`. [`single_result()`](docs/migration.md#preference-response-fields) checks both counts. Search rejects positional arrays and malformed pagination. See the [mode comparison with Go](docs/go-differential.md#checkout-mode-decoding).

- Reproduced the [Checkout API mode conflict](docs/argentina-tests.md#checkout-environment-diagnostics) with a matching test public key. Added a [local replay](examples/checkout_mode.rs) for Fields, Preferences and Payments search that retains conflicts per sale. The opt-in Preferences check now distinguishes a missing mode from an explicit disagreement between GET and search.

- Reconciled an [Argentine Point QR simulation](docs/argentina-tests.md#point-qr-method-and-refund-receipt) that reported `account_money`. Added a regression for the refund entry's distinct ID, status and link to the original payment.
- Verified [two Point simulations](docs/argentina-tests.md#point-qr-decline-and-terminal-check) through the original order and payment. Added local tests for a returned method that differs from the requested QR simulation and for `at_terminal` followed by `action_required` with `check_on_terminal`.

- Verified [QR item categories and an account money offer](docs/argentina-tests.md#qr-pricing-and-item-categories) on separate Argentine test orders. Added a regression for a hybrid payment still in `created` after its requested lifetime.
- Confirmed that the [QR accreditation test](docs/argentina-tests.md#dynamic-qr-expiry-and-accreditation) rejected an expired Argentine test order. Added local regressions for this case and empty order searches after a lost create reply.
- Verified [Point API cancellation from `created`](docs/argentina-tests.md#point-api-cancellation) on a fifth Argentine virtual order. The cancellation and follow-up GET both returned HTTP 200 with payment detail `canceled_by_api`. The SDK also decoded a terminal list response.
- Added [`reports_live_mode()`](docs/verification.md#order-environment-checks) to both order views. The QR and Checkout Pro examples stop if an order or any payment reports live mode.
- Preserved the optional environment flag in [direct preference responses](docs/migration.md#preference-response-fields). The sandbox reader stops before search on an explicit production signal.
- Added a separate [dynamic QR accreditation check](docs/verification.md#qr-payment-accreditation) for a known payment and exact full-price sale. Its positive cases use local receipts.
- Recorded an unresolved [Payments environment conflict](docs/argentina-tests.md#payments-search-environment-conflict) and added a regression for an approved search result that reports live mode.
- Added [`pro_accredited`](docs/verification.md#optional-checkout-readback) for a single simulated Visa payment. The check rejected the [Argentine order still in `created`](docs/argentina-tests.md#guest-card-form) with no payments listed. It passed twice on a [separate Argentine guest purchase](docs/argentina-tests.md#guest-card-approval). A new regression distinguishes retry permission from additional reported attempts.
- Added optional `live_mode` fields to Orders and QR responses. The sandbox readers reject explicit production signals in the order or any payment. See [migration notes](docs/migration.md#order-response-fields) for exhaustive structs and invalid wire values.

- Verified [the original Checkout Pro test cart](docs/argentina-tests.md#guest-card-form) with `pro_created`. A late read still returned a link. The [Orders example](examples/checkout_pro_orders.rs) now withholds it after a fixed window measured from the first attempt.
- Added [`pro_created`](docs/verification.md#optional-checkout-readback) to the optional Checkout readback. It checks a manual cart's subtotal and rejects conflicting payment activity while preserving the generic `order` check.
- Verified [three additional virtual Point orders](docs/argentina-tests.md#decline-cancellation-and-expiry) through reads after each event. Added regressions for insufficient funds, cancellation and expiry, including the observed `cancel_by_terminal` detail. Corrected local API cancellation scenarios to distinguish a pending HTTP 202 from final cancellation.
- Reconciled [simulated Point processing and refund](docs/argentina-tests.md#point-with-a-virtual-terminal) with the original payment through authenticated reads. Added regressions for a missing total, an unrelated refund and a one-cent mismatch.
- Extended the optional checkout check to distinguish Pago Fácil from Rapipago. Verified [Pago Fácil issuance and cancellation](docs/argentina-tests.md#checkout-api-via-orders-with-pago-fácil). The canceled payment still carried its instructions.
- Documented an [unexpected manual checkout response](docs/argentina-tests.md#manual-order-in-the-checkout-api-application) and a [browser token environment conflict](docs/argentina-tests.md#checkout-api-card-tokenization). Added local coverage for unknown and explicit token modes.

- Checked an [unpaid Rapipago voucher](docs/argentina-tests.md#checkout-api-via-orders-with-rapipago) through Checkout API and added a method-specific readback. Reproduced a delay before instructions became available.
- Recorded [Checkout Pro Preferences](docs/argentina-tests.md#checkout-pro-via-preferences) creation and retrieval. The sandbox check now reports a distinct error when search cannot confirm test mode.
- Accept numeric strings for selected installments on order responses. Keep numeric counts on requests and presets.
- Verified a [two-line Checkout Pro cancellation](docs/argentina-tests.md#cancellation-before-payment) with a separate Argentine test cart. Added a local regression for a canceled order that still returns a checkout link.

- Verified [Checkout Pro via Orders in Argentina](docs/argentina-tests.md#checkout-pro-via-orders) through the guest card form on the first cart. Preserved unreported paid totals in the example and added local checks for search summaries, contradictory payment activity and cancellation after an uncertain response.

- Added a runnable [Checkout Pro Orders example](examples/checkout_pro_orders.rs) and verified the separate Preferences redirect field `init_point` locally. Extended the optional readback to include expired orders, processing, failures, disputes and chargebacks.
- Added [multi-request tests](docs/flows.md) for hosted and API checkout, cash vouchers, subscriptions, customer cards, OAuth, Point, partners and chargebacks, plus an [opt-in readback](docs/verification.md#optional-checkout-readback) for existing test sales.
- Added checked `to_minor_units` conversions for Orders and Payments and scoped `X-Caller-Id` to chargeback reads through `for_seller`.
- Corrected Merchant Order search dates and cancellation spelling. Accepted provider variants of optional fields in checkout and recurring payment responses while keeping request validation strict.
- **Search change**. Authorized payment searches now require an identifier and use a limit of 12 by default, with an allowed range of 1 through 15. See the [Go comparison](docs/go-differential.md).

- Aligned the repository with the Cobrizo crate name. Added a [checkout migration guide](docs/migration.md#updating-an-existing-checkout), [Checkout Pro example](examples/checkout_pro.rs) and [webhook example](examples/webhook.rs).

- Added offline examples for recovering a QR order after a lost response and reconciling partial refunds by ID against the full payment history.
- Added typed Rust clients for the Go 1.17.0 server resources, with additional Node.js 3.7.0 helpers and card aliases.
- Added an Argentine QR workflow, store and register APIs, Point terminal operations and installment quotes.
- Added exact decimal representations, explicit patch states, isolated request options, caller-owned idempotency keys and optional bounded read retries.
- Added webhook signature verification, a local simulator, synthetic contract tests, fuzz targets and independent upstream comparisons.
- Confirmed the Argentine QR test lifecycle through cancellation and dynamic cart expiry and recorded the [external checks](docs/argentina-tests.md).
- Accepted single values alongside arrays for three payment catalog fields while retaining exact identifiers.
- Adopted Cobrizo as the package and import name during local development. No previous release or public migration is implied.
