**English** · [Español](README.es.md) · [Português](docs/pt-BR.md) &nbsp; | &nbsp; [API](docs/coverage.md) · [Examples](#examples) · [FAQ](docs/faq.md)

<img src="docs/assets/cobrizo.png" width="100%" alt="">

# Cobrizo · Mercado Pago SDK for Rust

**Cobrizo is an unofficial async Rust SDK for the Mercado Pago server APIs.** Create Checkout Pro preferences and Argentine QR orders, handle payments and refunds, and verify webhook signatures. The client uses Tokio, reuses connections and preserves decimal amounts without floating-point conversions.

**Preview 0.1.0** · [Install from Git](#install-with-cargo) · [Supported products and countries](docs/compatibility.md) · [Test results](docs/verification.md) · [Security](SECURITY.md)

## Quick start

Run your first Mercado Pago QR order on a local HTTP simulator. You need **Rust 1.90+**, Cargo, a C toolchain and CMake. No account or token is required.

```sh
git clone https://github.com/yhibo/cobrizo.git
cd cobrizo
cargo run --locked --example qr
```

Expected output is `Local QR order is still awaiting payment.` The [example](examples/qr.rs) creates a hybrid order for two units at ARS 24.99 each and reads it back. The simulator never moves money. See the [QR integration checklist](docs/pos-integration.md) for the IDs and amounts to save before sending an order.

## Examples

All 25 examples run without credentials, using synthetic data in memory or on `127.0.0.1`. Run them from the repository root.

```sh
cargo run --locked --example qr_cart
cargo run --locked --example checkout_api
cargo run --locked --example webhook_axum
```

Replace `qr_cart` with any name below. The merchant displays the ticket. The [buyer’s app](docs/argentina-tests.md#qr-preview-checks) controls which lines appear after scanning.

| Example | What it demonstrates |
|---|---|
| [`qr`](examples/qr.rs) | Create an Argentine QR order and check the unpaid state. |
| [`qr_cart`](examples/qr_cart.rs) | Show a three-line ticket, four wallet offers and cancellation in static, dynamic and hybrid modes. |
| [`qr_stores`](examples/qr_stores.rs) | Create, find, edit and retire a branch and an attended register. |
| [`qr_recovery`](examples/qr_recovery.rs) | Recover a lost reply without creating the order twice. |
| [`qr_refund`](examples/qr_refund.rs) | Distinguish two partial refunds of the same amount. |
| [`qr_full_refund`](examples/qr_full_refund.rs) | Follow one full refund from processing to confirmation by ID. |
| [`point`](examples/point.rs) | Reconcile six event types, pending cancellation and a rejected installment preset. |
| [`terminals`](examples/terminals.rs) | List and configure terminals, then check print actions. |
| [`point_legacy`](examples/point_legacy.rs) | Inspect devices, payment intents and events on the original Point API. |
| [`checkout_pro`](examples/checkout_pro.rs) | Create and read a [Checkout Pro preference](docs/checkout-pro.md). |
| [`checkout_pro_orders`](examples/checkout_pro_orders.rs) | Check a hosted checkout URL and reconcile the order. |
| [`checkout_api`](examples/checkout_api.rs) | Verify Visa approval, recover a decline after HTTP 402, edit transactions, capture and refund, including one split recipient. |
| [`vouchers`](examples/vouchers.rs) | Check unpaid Rapipago and Pago Fácil vouchers, then cancel Pago Fácil. |
| [`checkout_mode`](examples/checkout_mode.rs) | Detect conflicting `live_mode` signals before proceeding. |
| [`merchant_orders`](examples/merchant_orders.rs) | Recover a preference, handle zero search results and match a later order and payment to the registered buyer. |
| [`payment`](examples/payment.rs) | Inspect exact payment and partial refund serialization. |
| [`payments`](examples/payments.rs) | Authorize, search, capture, cancel and refund through Payments. |
| [`catalog`](examples/catalog.rs) | Check seller, documents, methods, installment quotes and a read retry. |
| [`customers`](examples/customers.rs) | Manage customers, synthetic card tokens and saved cards. |
| [`subscriptions`](examples/subscriptions.rs) | Follow plans, recurring agreements, invoices and payments. |
| [`marketplace`](examples/marketplace.rs) | Split an advanced payment and refund disbursements. |
| [`chargebacks`](examples/chargebacks.rs) | Look up chargebacks scoped to the seller and handle a forbidden request. |
| [`oauth`](examples/oauth.rs) | Build a PKCE authorization URL and rotate mock tokens. |
| [`webhook`](examples/webhook.rs) | Verify a [v1 signature](docs/notifications.md) and reject an altered ID. |
| [`webhook_axum`](examples/webhook_axum.rs) | Serve a local Axum endpoint, reject invalid deliveries and process duplicates once. |

[Run the entire set](docs/verification.md#run-every-example) or browse the [API map](docs/coverage.md#executable-examples). The [optional provider reads](docs/verification.md#provider-readbacks) require an independently verified test environment. The examples never switch to the external API.

### Recover a lost reply and verify a refund

```sh
cargo run --locked --example qr_recovery
cargo run --locked --example qr_refund
```

- [Lost reply](examples/qr_recovery.rs) drops the connection after the server receives the order. A lookup by reference and a direct read recover the pending order without sending another creation request.
- [Partial refund](examples/qr_refund.rs) distinguishes two refunds of ARS 5.00 on the same payment. It waits for the new refund ID and the full history to agree, even when the first read is stale.

Both examples use a local simulator and keep state in memory. See [recovery and limits](docs/qr.md#recovery-and-limits) before adapting them.

## Install with Cargo

Cobrizo is not published on crates.io. To use a pinned Git revision, add this block to your application's `Cargo.toml`.

```toml
[dependencies.cobrizo]
git = "https://github.com/yhibo/cobrizo"
rev = "17e72998299ea1367fe9a77510e9c981753de90d"
```

Updating Cobrizo? Check the [Orders, subscription and recurring payment changes](docs/migration.md#orders-and-recurring-payments) before switching revisions.

To use a local checkout next to your application, use the following block **instead**. It includes Tokio for the simulator. If you chose Git, add only the Tokio section to run the async example.

```toml
[dependencies.cobrizo]
path = "../cobrizo"

[dependencies.tokio]
version = "1"
features = [
    "macros",
    "rt-multi-thread",
    "net", "io-util",
]
```

This complete program builds the same order and checks the total entirely offline. The second argument to `CreateOrder::new` is the register's **external ID**.

```rust
use cobrizo::Error as E;
use cobrizo::qr::{
    CreateOrder, Item, Mode,
};

fn main() -> Result<(), E> {
    let item = Item::new(
        "Sample",
        "24.99".parse()?,
        2,
        "unit",
    );
    let qr = CreateOrder::new(
        "example_sale",
        "TESTPOS01",
        Mode::Hybrid,
        vec![item],
    )?;
    let sum =
        qr.total_amount();
    assert_eq!(
        sum.as_str(), "49.98"
    );
    Ok(())
}
```

For the full QR request cycle, copy [`examples/qr.rs`](examples/qr.rs) into `src/main.rs` and run `cargo run`. Use `Client::loopback` for a local simulator. **A client built with `Client::new` sends requests to the shared API.** Verify the test environment, application and seller independently before supplying a credential. A token prefix alone cannot establish the environment.

## Which Mercado Pago API should I use?

| Task | Start here |
|---|---|
| Create Argentine QR orders and manage stores and registers | [Static, dynamic and hybrid QR](docs/qr.md) |
| Create an online order with Checkout API | [Orders](docs/coverage.md#order) with `client.order()` and `Amount` |
| Open Checkout Pro via Preferences or Orders | [Integration and reconciliation](docs/checkout-pro.md) |
| Use the Payments API and issue refunds | [Payment example](examples/payment.rs) and [operations](docs/coverage.md#payment) |
| Work with customers, cards, subscriptions, OAuth or Point | [API map](docs/coverage.md) and [country support](docs/compatibility.md) |
| Manage Point terminals or look up installment options | [Additional operations and availability limits](docs/extensions.md) |
| Verify v1 webhook signatures and reconcile a delivery | [Notifications](docs/notifications.md) |
| Migrate from another Rust SDK, Go or Node.js | [Migration guide](docs/migration.md) and [porting decisions](PORTING.md) |

Use `Amount` for decimal strings on Orders and `NumberAmount` for numeric fields on Payments. For ARS comparisons, `to_minor_units(2)` returns centavos or `None` on excess scale or overflow. Run `cargo run --locked --example payment` to check the exact JSON amounts for a payment and a partial refund in memory.

Check local currency and product rules before constructing a request. Point event simulation applies only to Point test orders.

## Recover from an uncertain QR order request

1. Persist the request and its idempotency key **before sending**. Use a distinct key for each new operation that accepts one.
2. If a timeout, cancellation or lost response leaves the result uncertain, retrieve the order with the original seller's client. If creation returned no ID, search by external reference and date, then reconcile the matches. The SDK never automatically retries a write. If a retry is appropriate, reuse the original key and payload.
3. Before fulfilling a sale, match the seller, reference, currency, amount, payment and refund state. A scan or notification alone cannot confirm payment. Reject missing or invalid signatures on signed routes and reconcile pending orders independently.

Keep tokens, signatures, personal data and QR payloads out of logs. See [troubleshooting](docs/troubleshooting.md) and the [security policy](SECURITY.md).

## Verification by workflow

The [API map](docs/coverage.md) covers 81 methods across 19 resources from the [Go SDK 1.17.0](docs/go.md) and separately tracks [Node.js 3.7.0 compatibility](docs/node-coverage.md). The [verification matrix](docs/flows.md) distinguishes local scenarios from responses observed at Mercado Pago.

| Workflow | Evidence |
|---|---|
| [Checkout Pro via Orders](docs/checkout-pro.md) | The [Argentine test panel and Orders](docs/argentina-tests.md#guest-card-approval) showed one guest Visa payment of ARS 3,153.75 in one installment. The order and payment returned `processed/accredited`. A separate [Payments search](docs/argentina-tests.md#payments-search-environment-conflict) returned a candidate with `live_mode: true`. **Environment conflict unresolved.** |
| [Checkout Pro via Preferences](docs/argentina-tests.md#registered-buyer-approval) | Checkout showed approval for one test Visa payment of ARS 2,501.00. Merchant Orders returned one paid order with `is_test: true`. Payments returned the linked payment as `approved/accredited` with `live_mode: true`. The order search did not confirm the application ID. Direct lookups by order and payment ID remain open. |
| [Checkout API order search](docs/argentina-tests.md#checkout-api-orders-search) | Page 2 with a page size of 1 returned an empty list with offset 1 and limit 1. We used a new synthetic reference. |
| [Checkout API via Orders](docs/argentina-tests.md#automatic-visa-approval) | One automatic Visa credit order for ARS 2,501.00 in one installment returned `processed/accredited` on both the order and its payment. The [independent readback](docs/verification.md#optional-checkout-readback) matched both original IDs. Fields reported `live_mode: true` on the browser token. |
| [Visa decline after HTTP 402](docs/argentina-tests.md#visa-issuer-decline-after-http-402) | A second search by reference found the order. Two reads confirmed `rejected_by_issuer` and a zero paid total. We sent the order once. |
| [Cash vouchers](docs/argentina-tests.md#checkout-api-via-orders-with-rapipago) | We verified unpaid Rapipago and [Pago Fácil](docs/argentina-tests.md#checkout-api-via-orders-with-pago-fácil) vouchers. After cancellation, the Pago Fácil payment still included a link and barcode. |
| [Point in Argentina](docs/argentina-tests.md#point-with-a-virtual-terminal) | GETs confirmed all six simulated statuses on a virtual terminal, including [a Visa Debit decline](docs/argentina-tests.md#point-debit-decline), [a full refund after a QR simulation](docs/argentina-tests.md#point-qr-method-and-refund-receipt) and [a delayed transition to `action_required`](docs/argentina-tests.md#point-qr-decline-and-terminal-check). We also queried the terminal list and verified [API cancellation](docs/argentina-tests.md#point-api-cancellation) from `created`. A separate [refund request](docs/argentina-tests.md#point-refund-after-simulated-accreditation) returned 412. A later GET still showed the payment as accredited. Hardware and `cancel_at_terminal` remain unverified. A [three-installment preset](docs/argentina-tests.md#point-installment-preset) returned HTTP 400. The [catalog](docs/argentina-tests.md#point-catalog-check) returned different types for Visa. We verified one Visa credit quote for ARS 1,000 with single and multiple installment options. Terminal financing remains unverified. |
| [Checkout Pro reconciliation](tests/hosted_checkout.rs) | Local tests cover Preferences and Orders, a signed test event, a fresh payment lookup, Merchant Order reconciliation, duplicate delivery and [uncertain cancellation](tests/hosted_cancel.rs). Cobrizo decoded an [Argentine Merchant Orders response](docs/argentina-tests.md#merchant-orders-search) with `elements: null` and an explicit zero total. |
| [Manual Visa capture in Argentina](docs/argentina-tests.md#manual-visa-capture-and-a-failed-partial-refund) | The test order and payment both confirmed ARS 2,501.00 captured. A partial refund of ARS 501.00 returned HTTP 422. GET showed a failed refund linked to the original payment. |
| [Signed Checkout API webhook in Argentina](docs/argentina-tests.md#signed-order-webhook-and-automatic-capture) | Cobrizo verified a dashboard simulation and an `order.processed` delivery from a test purchase. Changing the signed order ID failed verification. We matched the order separately through the test panel and API. |
| [Automatic Visa capture in Argentina](docs/argentina-tests.md#partial-refund-after-automatic-capture) | A separate ARS 501.00 refund returned HTTP 422. A later read confirmed one failed attempt and the original ARS 2,501.00 payment. A successful partial refund remains unverified. |
| [Investigating HTTP 422 on a partial refund](docs/refund-422.md) | Build a single-payment request with `order::Refund::online_partial`. Check the original order before any further action. The cause of these two failures remains open. |
| [Manual capture and partial refunds](docs/flows.md#manual-capture-and-partial-refunds) | The local example verifies the original order after a pending capture. Tests cover refund conflicts and [signed Checkout API events](docs/notifications.md#checkout-api-order-events) arriving before accreditation. |
| [Checkout API and Payments](tests/checkout_flows.rs) | Local HTTP checks for creation, capture, uncertain responses, holds, rejection, pending cash vouchers and partial refunds. |
| [Customers and subscriptions](tests/recurring_flows.rs) | [In Argentina](docs/argentina-tests.md#matching-a-customer-by-email-and-id), we verified creation, empty and matching email searches and lookup by ID. Profile updates and removal, saved cards, plans and subscriptions have local coverage. |
| [Point, OAuth, partners and chargebacks](tests/platform_flows.rs) | Local HTTP checks for terminals, events, token refresh, advanced payments and seller-scoped reads. |
| [Argentine QR and catalogs](docs/argentina-tests.md) | We checked stores, registers, payment methods and an installment quote. We confirmed cancellation and expiry in all three QR modes. Separate orders retained an [item category and a wallet discount offer](docs/argentina-tests.md#qr-pricing-and-item-categories). The accreditation check rejected an [expired order](docs/argentina-tests.md#dynamic-qr-expiry-and-accreditation) and passed on [two mobile test purchases with dynamic QR](docs/argentina-tests.md#mobile-qr-purchase). Each order had one payment showing `processed/accredited` for the full ARS 5,500.00. A later GET confirmed a [full refund of the second payment](docs/argentina-tests.md#full-refund-of-a-dynamic-qr-order) after three reads in `processing`. We also verified a [hybrid test purchase with the register QR](docs/argentina-tests.md#hybrid-purchase-with-the-register-qr) for ARS 15,500.00. |

Repeat the local Checkout and Point cases without credentials.

```sh
cargo test --locked --test hosted_checkout --test hosted_cancel --test checkout_flows --test checkout_compat --test checkout_order_webhook
cargo test --locked --test platform_flows --test point_response --test node_variants
cargo test --locked --features sandbox --test sandbox
```

For QR, we still need to verify buyer payments with `mode=static`, webhook delivery and partial refunds. The [optional readback](docs/verification.md#optional-checkout-readback) checks an existing test sale without creating another charge.

## Verify and contribute

```sh
cargo test --locked
cargo doc --locked --no-deps
```

Open `target/doc/cobrizo/index.html` to browse the API. The default tests need no account. The [plain-text documentation index](llms.txt) links directly to the guides, source evidence and limits. See the [verification record](docs/verification.md), [CI configuration](.github/workflows/ci.yml) and [contribution guide](CONTRIBUTING.md) for the full checks.

Cobrizo is an independent community project with no affiliation with or endorsement by Mercado Pago. Publishing to crates.io is disabled. No redistribution license has been granted for the original work. Review [licenses and notices](docs/licenses.md) before distribution.
