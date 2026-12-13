# Mercado Pago in Rust · verification by workflow

[English](../README.md) · [Español](../README.es.md) · [API inventory](coverage.md) · [External results](argentina-tests.md) · [Reproduction](verification.md)

Cobrizo tests multi-request business flows against a local HTTP server. It exercises the actual Rust client, serialization, request headers and response parsing. The server supplies synthetic outcomes, including failures. **A passing flow cannot establish that a seller can use the product, that Mercado Pago accepted a request or that a buyer paid.** The last column describes the provider evidence separately.

## Checkout and payments

| Workflow | What the local check establishes | Provider evidence for this integration |
|---|---|---|
| [Checkout Pro via Preferences](checkout-pro.md) | [Open a preference](../examples/checkout_pro.rs) with an ARS cart. [Handle a signed payment event](../tests/hosted_checkout.rs), read the payment, resolve its Merchant Order, wait through pending and release the synthetic sale once on duplicate delivery. Reject wrong seller, reference, amount, currency, environment or a refund. | [Argentina](argentina-tests.md#checkout-pro-via-preferences) confirmed creation, GET and search. The matching result reported `live_mode: true` despite the test seller. The sandbox check stopped before a [buyer test](https://www.mercadopago.com.ar/developers/es/docs/checkout-pro-preferences/integration-test/test-purchases). |
| [Checkout Pro via Orders](https://www.mercadopago.com.ar/developers/es/docs/checkout-pro-orders/create-order) | [Create a manual online order](../examples/checkout_pro_orders.rs), check the return URLs, obtain the checkout URL, [bind a synthetic signed order ID](../tests/hosted_checkout.rs), check the original order, application, payment and totals. Reconcile a partial search receipt and [an ambiguous cancellation](../tests/hosted_cancel.rs) by ID. | [Argentina, test seller](argentina-tests.md#checkout-pro-via-orders) confirmed creation, search, GET by ID, the hosted guest card form, a [manual cart readback](verification.md#optional-checkout-readback) beyond the default test window and cancellation of a second cart before payment. The approval check rejected the order still in `created` with no payments listed. No completed [test purchase](https://www.mercadopago.com.ar/developers/es/docs/checkout-pro-orders/integration-test/test-purchase-with-card) observed. |
| [Checkout API via Orders · cash vouchers](https://www.mercadopago.com.ar/developers/es/docs/checkout-api-orders/payment-integration/websites/rapipago-pagofacil) | [Wait for Rapipago instructions and withhold a canceled Pago Fácil voucher](../tests/checkout_flows.rs). Reject the wrong network in the [optional readback](verification.md#optional-checkout-readback). | [Rapipago](argentina-tests.md#checkout-api-via-orders-with-rapipago) reached an unpaid voucher after `processing`. [Pago Fácil](argentina-tests.md#checkout-api-via-orders-with-pago-fácil) already included instructions at creation. The same payment still included a link and barcode after cancellation. Both method checks passed while waiting for payment. |
| [Checkout API via Orders · manual orders and capture](../tests/checkout_flows.rs) | Read a manual order with a returned item and checkout link. Separately add and process a manual transaction. After a capture returns HTTP 503, retry only the readback, identify the transaction and reconcile a partial refund. | A [manual order](argentina-tests.md#manual-order-in-the-checkout-api-application) returned a link and one item despite a request without items or payments. The variant remained uncertain. No further write or link visit followed. [Card tokenization](argentina-tests.md#checkout-api-card-tokenization) stopped in the browser on `live_mode: true` before a card order was submitted. |
| [Payments API and refunds](../tests/checkout_flows.rs) | Check a [pending payment voucher](https://www.mercadopago.com.ar/developers/es/docs/checkout-api-payments/integration-configuration/other-payment-methods). Resolve a creation conflict by sale reference and ID, cancel a hold, capture part of an authorization, reconcile an incomplete refund receipt and handle a rejected payment in HTTP 201. | No processor authorization, capture or refund observed. |
| [Response compatibility](../tests/checkout_compat.rs) | Preserve numeric IDs, read empty optional values and current Merchant Order fields, reject malformed totals and invalid root IDs, and check dated searches. | Synthetic variants based on [preference](https://www.mercadopago.com.ar/developers/es/reference/online-payments/checkout-pro-preferences/get-preference/get) and [payment](https://www.mercadopago.com.ar/developers/es/reference/online-payments/checkout-pro-preferences/get-payment/get) reference examples. |

Run the four suites without credentials from the repository root.

```sh
cargo test --locked --test hosted_checkout --test hosted_cancel --test checkout_flows --test checkout_compat
```

The hosted example assumes one full ARS payment, no shipping and no discounts. Its in-memory set models an atomic unique sale key for a single process. A merchant must persist that constraint and the fulfillment decision together, and separately reconcile reversals. With split payments, reconcile all legs and refunds against the [Merchant Order](https://www.mercadopago.com.ar/developers/es/reference/online-payments/checkout-pro-preferences/merchant-orders/get-merchant-order/get) before fulfillment. No browser redirect or unverified event can settle a sale.

## Other server products

| Workflow | Local sequence | External scope |
|---|---|---|
| [Argentine QR](qr.md) | [Order lifecycle](../tests/qr_lifecycle.rs), [lost response](../examples/qr_recovery.rs), [partial refund reconciliation](../examples/qr_refund.rs) | [Verified with a test seller](argentina-tests.md) for stores, registers, cancellation in all three modes, immediate dynamic replay and expiry of a three-line dynamic order and payment. Buyer approval, notification delivery and refunds remain open. |
| [Identity, payment methods and installments](../tests/catalog.rs) | Fixture shape, query rules and redaction, with [payment method variants](../tests/payment_method.rs) | [Argentine seller, ID types, methods and quote](argentina-tests.md) observed. A quote cannot establish eligibility or approval. |
| [Customers, saved cards and card tokens](../tests/recurring_flows.rs) | Create and find a customer, associate a token, reconcile a saved card and query token status. Strict request fields and numeric response variants. | No external server token or saved card request. A separate [browser test with a fictional card](argentina-tests.md#checkout-api-card-tokenization) stopped at the environment check. |
| [Subscriptions and invoices](../tests/recurring_flows.rs) | Update a plan, enroll, read back an ambiguous pause, resume, cancel and distinguish a processed invoice from an approved payment. | Local only. The [Argentine testing guide](https://www.mercadopago.com.ar/developers/es/docs/subscriptions/integration-test/payment-approval) requires production credentials of a test seller. This verification excludes production credentials. |
| [Point](../tests/platform_flows.rs) | Terminal setup, five event outcomes, [installments and conflicting refunds](../tests/point_response.rs), [pending and final cancellations](../tests/node_variants.rs), print action and legacy intent. | GETs on [four Argentine virtual orders](argentina-tests.md#point-with-a-virtual-terminal) confirmed simulated processing and full refund on one order, then decline, cancellation and expiry on separate orders. No hardware, buyer payment, webhook delivery or Point cancel or refund endpoint verified. |
| [Advanced payments and disbursements](../tests/platform_flows.rs) | Capture, release date, split-specific refund, aggregate refunds and ambiguous cancellation. | Partner credentials and settlement behavior remain outside the local checks. |
| [Chargebacks](../tests/platform_flows.rs) | Search and retrieve by seller, isolate caller headers, reject invalid filters and handle a forbidden read. | No customer disputes accessed. |
| [OAuth](../tests/platform_flows.rs) | PKCE exchange and refresh with isolated, synthetic credentials. | No authorization grant, production client secret or live refresh used. |
| [Webhooks](notifications.md) | [Known signature vectors](../tests/webhook.rs), timestamps, resource binding and fresh API lookups in the hosted flow. | No live delivery. Product-specific signing rules still apply. |

```sh
cargo test --locked --test recurring_flows --test platform_flows --test point_response
cargo test --locked --test qr_lifecycle --test catalog --test payment_method --test webhook
cargo test --locked --all-features
```

See the [operation-by-operation table](coverage.md) for standalone methods, the [Go differential record](go-differential.md) for upstream behavior, and [opt-in Checkout checks](verification.md#optional-checkout-readback) for replaying a read against a known test sale. CI only runs local tests.
