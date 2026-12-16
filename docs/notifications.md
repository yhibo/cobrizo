# Verify Mercado Pago webhook signatures in Rust with Cobrizo

A valid v1 signature authenticates a small manifest. The JSON body, topic, environment, seller, amount and payment status are outside it. **Confirm the resource with an authenticated API read before acting.**

## How do I test a webhook without a server?

Run the [offline example](../examples/webhook.rs) with `cargo run --locked --example webhook`. It verifies an independently signed synthetic manifest with a fixed clock and rejects the same signature after the query ID changes. The public vector and simulated timestamp belong only in tests. For live deliveries use `Delivery::verify` with the application's own signing key and a trusted clock.

The [Rust implementation](../src/webhook.rs) and [regressions](../tests/webhook.rs) cover duplicate inputs, invalid signatures, timestamp handling and binding the event to an expected resource. Use `cargo test --locked --test webhook` to reproduce them. The [local QR example](../examples/qr.rs) separately demonstrates reading an order.

## Run an Axum receiver locally

`cargo run --locked --example webhook_axum` starts an [Axum receiver](../examples/webhook_axum.rs) on a temporary loopback port. A synthetic sender signs a current manifest. Six altered deliveries fail, including duplicate headers, a repeated query key and a mismatched body ID. Two concurrent valid deliveries share one authenticated lookup against the local Orders simulator. The receiver shuts down on completion.

The single-sale lock lasts only for the process lifetime. A deployed consumer needs durable deduplication, trusted routing, bounded processing and recovery after a crash. The fixture uses a public key string for HMAC demonstration only. It cannot establish whether a given QR integration receives signed events. See [product boundaries](#product-boundaries).

## Checkout API order events

In [Argentina](argentina-tests.md#signed-order-webhook-and-automatic-capture), Cobrizo verified the signatures on a dashboard simulation and a separate `order.processed` delivery from a Checkout API test purchase. Both lacked a top-level notification ID. The receiver could not match the second delivery to a stored sale at arrival. We later correlated the delivery history in the test dashboard with the API log and authenticated order reads.

Run `cargo test --frozen --test checkout_order_webhook` to replay a [signed order notice](../tests/checkout_order_webhook.rs) with no notification ID. A processed notice arrives before the authenticated GET confirms accreditation. The receiver holds the sale. A later delivery confirms the same payment and a duplicate cannot credit it twice. The local receiver requires explicit `live_mode: false` on the notice, order and payment. This is a policy of the fixture. A synthetic body with a missing or conflicting flag still passes manifest verification and stays on hold. Changing an unsigned notification ID cannot credit the sale again. A failed refund on an otherwise accredited payment also puts this fixture on hold.

To check [Orders notifications](https://www.mercadopago.com.ar/developers/es/docs/checkout-api-orders/notifications) with Mercado Pago, select the dedicated Checkout API application in **Prueba**. Use a test-only HTTPS endpoint and select **Order (Mercado Pago)**. Keep the test signing key local. Simulate an event with a unique synthetic data ID, verify the signature and repeat verification locally with an altered ID as a negative control. Record the result separately from notifications correlated with an actual test order. An HTTP 200 from a receiver alone proves neither signature validity nor payment.

## Handling a delivery

1. Choose the application's Webhook signing key from trusted endpoint configuration. Keep it separate from the API token, OAuth secret and TLS provider. Reject oversized requests before buffering. Preserve every occurrence of the two HTTP headers and decoded query parameter.
2. Call `webhook::Delivery::from_values(signatures, request_ids, data_ids)` with slices of `x-signature`, `x-request-id` and URL query `data.id` in that order. Use `&[]` for absence. Reject invalid encodings, duplicate inputs and proxy normalization that loses multiplicity. Never fill in missing query data from the body.
3. Call `delivery.verify(signing_key, tolerance)`. Choose a short clock window appropriate to measured delivery latency, e.g. 300 seconds. Use `verify_at` with a trusted receipt clock when testing. On failure reject and record the error category only. Do not retry with a different canonicalization, another seller's key or no verification.
4. Require `manifest.matches_resource_id(stored_id)` to bind the event to one expected resource in the application's own account. If there is no signed ID, a lookup is ambiguous, or the body ID differs, quarantine the event. Never let a body choose a URL or credential. `Notification::parse` extracts untrusted routing hints from up to one MiB of JSON, ignores unrelated fields and accepts future topics. It performs no authentication.
5. Persist accepted work and deduplicate before acknowledging. The [QR guide](https://www.mercadopago.com.ar/developers/es/docs/qr-code/notifications) expects HTTP 200 or 201 within 22 seconds and describes redelivery after 15 minutes with longer intervals later. A timestamp window alone cannot prevent replays. A notification ID can be missing or forged. Make state transitions idempotent against the authenticated resource, including reordered deliveries and partial refunds.
6. Retrieve the resource using its stored original ID and the seller's authenticated client. For an order, reconcile the product, seller, external reference, currency, expected amount, paid transaction, final status and subsequent refunds. Leave unresolved writes and ambiguous states pending. Avoid logging query strings, bodies, signatures, tokens and personal details, including in proxies.

## Product boundaries

| Delivery | Evidence and handling |
|---|---|
| Payment, subscription, chargeback, integration and other documented v1 topics | The [general guide](https://www.mercadopago.com.ar/developers/es/docs/checkout-pro-orders/resources/notifications/webhooks.md) lists topics and resource lookups. Verify only where v1 is configured for the specific app. Choose the read operation from trusted local context. |
| Online and Point Orders | The [Checkout API](https://www.mercadopago.com.ar/developers/es/docs/checkout-api-orders/notifications.md) and [Point](https://www.mercadopago.com.ar/developers/es/docs/mp-point/notifications.md) guides describe v1 verification. We verified [signed online order delivery](argentina-tests.md#signed-order-webhook-and-automatic-capture) in Prueba. Point webhook delivery remains unverified. |
| QR Orders | The [product guide](https://www.mercadopago.com.ar/developers/es/docs/qr-code/notifications.md) shows signatures, while the [general QR Webhooks page](https://www.mercadopago.com.ar/developers/es/docs/qr-code/additional-content/your-integrations/notifications/webhooks) excludes QR and directs integrators to support. The [Node](https://github.com/mercadopago/sdk-nodejs/blob/5215c03d77573ca6ae746ced6a3faab48ad299a3/src/utils/webhook/index.ts) and [Go](https://github.com/mercadopago/sdk-go/blob/a6faa108d825a51cbf18c7bfef6350cbc32d92fb/pkg/webhook/webhook.go) comments also exclude QR. Treat signature availability as unresolved. Require v1 on signed routes. For absent or invalid signatures reject the delivery and independently reconcile locally pending orders by authenticated GET. |
| IPN and reporting callbacks | Separate protocols. This module covers v1 Webhooks only. In particular [report notifications](https://www.mercadopago.com.ar/developers/es/docs/qr-code/resources/reports/activities-reports/api) can carry a different body signature. |

The [QR integration test](https://www.mercadopago.com.ar/developers/es/docs/qr-code/test-integration) involves a test buyer. The [QR notification guide](https://www.mercadopago.com.ar/developers/es/docs/qr-code/notifications) refers to a production-mode setting inside a test seller account. The [mobile QR purchase](argentina-tests.md#mobile-qr-purchase) used authenticated order reads to confirm payment. The check used neither that setting nor a callback. Notification delivery remains unverified. A future isolated check needs a provider-approved test-only route. Compare a test QR purchase with a dashboard simulation separately. Retain only whether a signature was present, whether the documented check succeeded and whether an independent order read matched. A dashboard sample cannot establish the behavior of actual QR events.

## Public notification examples

On December 16, 2026, we fetched five JSON examples from Mercado Pago's Argentine guides. After removing Markdown escapes, we parsed them with `webhook::Notification::parse`. The [Checkout API example](https://www.mercadopago.com.ar/developers/es/docs/checkout-api-orders/notifications) covered `order.processed`. The [QR examples](https://www.mercadopago.com.ar/developers/es/docs/qr-code/notifications) covered `order.processed`, `order.expired`, `order.canceled` and `order.refunded`. All five matched the source topic, action, resource ID and optional notification ID, product and mode.

These checks cover body parsing only. The [signed test deliveries](argentina-tests.md#signed-order-webhook-and-automatic-capture) covered online order processing. A signed refund delivery remains unverified. The QR example establishes no Checkout API event name.

## Canonicalization and local experiments

The "Without SDKs" sections in the product guides specify HMAC-SHA256. Construct the exact ASCII bytes `id:<lowercase data.id>;request-id:<x-request-id>;ts:<timestamp>;` in this order. Omit absent ID pairs including their delimiters. All-blank IDs count as missing. Request ID case and timestamp digits are preserved. The SDK accepts 1–512 ASCII letters, digits, hyphens, underscores or periods in supplied IDs except standalone dot segments. It caps the signature header at 8192 bytes. These are local safety bounds. Only a 64-character lowercase hex v1 tag is recognized. Additional versions never replace it. [RustCrypto](https://docs.rs/hmac/0.13.0/hmac/trait.Mac.html#tymethod.verify_slice) compares full decoded tags in constant time. The mandatory clock check accepts ten-digit seconds or thirteen-digit milliseconds, inclusive of the configured boundary in either direction.

Run `cargo test --test webhook`. The first 18 tests follow the [Node suite](https://github.com/mercadopago/sdk-nodejs/blob/5215c03d77573ca6ae746ced6a3faab48ad299a3/src/utils/webhook/webhook.spec.ts) in order, including explicit deviations. Independent expected tags were produced with Python standard-library `hmac.digest` using SHA-256 and the public fixture bytes `public-vector`. For example, signing `id:ord42;request-id:Req-7;ts:1742505638683;` yields the `TAG` fixture. Additional tests check manifest ambiguity, body parsing, case-sensitive hex syntax and redaction.

The following 13 offline comparisons used the pinned npm 3.7.0 validator, Go 1.17.0 `webhook.ValidateSignature` and Rust `verify_at`. Reproduce outside the checkout with that fixture and a fixed Unix clock of 1742505638683 ms. Keep the query ID lowercase unless specified. For omission cases remove the entire corresponding manifest pair and recompute the tag. Use a 60-second window for Rust throughout. Enable upstream tolerance only on the two window cases to isolate other differences.

| Synthetic input | Node | Go | Rust |
|---|---|---|---|
| Lowercase order ID | Accept | Accept | Accept |
| Millisecond timestamp, window enabled | Reject | Accept | Accept |
| Second timestamp 1742505638, window enabled | Accept | Accept | Accept |
| Uppercase query ID, lowercase signed ID | Reject | Reject | Accept |
| Uppercase query ID, uppercase signed ID | Accept | Accept | Reject |
| Request ID omitted | Accept | Accept | Accept |
| Data ID omitted | Accept | Accept | Accept, no resource binding |
| Both IDs omitted | Accept | Accept | Accept, no resource binding |
| Missing signature, QR-shaped input | Reject | Reject | Reject |
| Numeric payment ID 24 | Accept | Accept | Accept |
| Repeated timestamp | Accept last | Accept last | Reject |
| Repeated v1 tag | Accept last | Accept last | Reject |
| Ambiguous identifier containing a manifest delimiter | Accept | Accept | Reject |

This experiment verifies local algorithms. It cannot establish which signatures a live product emits. In particular, no raw-case fallback is attempted.
