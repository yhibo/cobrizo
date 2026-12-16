# HTTP 422 on a Mercado Pago Checkout API partial refund

On December 16, 2026, two Argentine test orders returned `422 unprocessable_entity` from `POST /v1/orders/{id}/refund`. **Each request left a failed refund linked to the original payment.** The responses gave no specific cause. We have yet to verify a successful partial refund in this environment.

## What the two orders tell us

Both orders used the same verified test application and seller, automatic processing, a fictional Visa in one installment, ARS 2,501.00 paid and a single refund request for ARS 501.00. Two reads before each request showed the full amount accredited. Each operation had a separate persisted idempotency key.

| Capture | Local interval before starting the refund | Authenticated reads after the 422 |
|---|---|---|
| [Manual](argentina-tests.md#manual-visa-capture-and-a-failed-partial-refund) | About 2.7 seconds from starting the capture | One linked `failed` refund. Gross amounts unchanged. |
| [Automatic](argentina-tests.md#partial-refund-after-automatic-capture) | About 3.4 seconds from starting creation | One linked `failed` refund. Gross amounts unchanged. |

These intervals come from local operation markers. They include network requests and validation. They cannot measure elapsed time inside Mercado Pago or the precise interval since accreditation. Changing capture mode alone did not avoid the failure. Neither read reported a refunded balance.

The [Argentine refund reference](https://www.mercadopago.com.ar/developers/es/reference/online-payments/checkout-api/refund-order/post) describes one transaction with its payment ID and a string amount. The test application logs matched this shape and the correct payment in both requests. Both refund keys were distinct UUIDs as specified in the [MLA OpenAPI operation](https://github.com/mercadopago/openapi/blob/4bf7b8751434d29f5a1d9a2dfe498c69ce50d3cb/by-site/MLA/spec3.yaml#L978-L1035).

The [refund guide](https://www.mercadopago.com.ar/developers/es/docs/checkout-api-orders/payment-management/refunds-cancellations) requires sufficient available seller funds and a payment approved within 180 days. Both sales were new. The seller's **available** funds at the time remain unknown. Neither the buyer's funds nor the gross paid total establishes that balance.

## Evidence about timing

The [refund reference](https://www.mercadopago.com.ar/developers/es/reference/online-payments/checkout-api/refund-order/post) and the [API error guide](https://www.mercadopago.com.ar/developers/es/docs/checkout-api-orders/payment-management/integration-errors/api) give no minimum wait or specific diagnosis for this response. Mercado Pago's integration tests differ. [Java](https://github.com/mercadopago/sdk-java/blob/0f3ac07bc2074dc02c966ad5795e2ac677007d85/src/test/java/com/mercadopago/client/order/OrderClientIT.java#L292-L335) waits three seconds and [PHP](https://github.com/mercadopago/sdk-php/blob/5c27ecebb063f027838ed060384f3e11cd4ce477/tests/MercadoPago/Client/Integration/Order/OrderClientITTest.php#L244-L268) waits five seconds before requesting a partial refund. The [Node test](https://github.com/mercadopago/sdk-nodejs/blob/5215c03d77573ca6ae746ced6a3faab48ad299a3/e2e/order/refund.spec.ts#L37-L61) has no explicit sleep at that step.

| Public report | Observation | Limit |
|---|---|---|
| [Tempest](https://github.com/mauriciobenjamin700/tempest-fastapi-sdk/blob/ed1a137e082daf38f5f6656dbdd67113e85b3b02/vendor/mercadopago-evidence.md?plain=1#L430-L442) | Seven 422s and one 409 in ten trials. The author reports success within about five seconds with the original keys. | Brazilian tests used `automatic_async`. |
| [PartyX](https://github.com/ZanonDeAndrade/PartyX/blob/a6a199998bc04a4ead5dae82b738cde2d2e485fc/docs/registros/reembolso-pelo-painel.md?plain=1#L21-L36) | One 422 in six attempts. The project reports success eight seconds later with the same key. | The author saw no clear relationship to time since payment. |
| [Nippon Ten card](https://github.com/doda-s/nippon-ten/commit/0fe20751a8d330d54137a90b50d363102918c630) and [Pix](https://github.com/doda-s/nippon-ten/commit/7e37d553a4752694f749f37435f173dfcc839a57) | A recent card payment could be refunded minutes later. A Pix case kept failing while the underlying payment was pending. | Different instruments can produce the same HTTP code. |

These reports do not isolate a partial Visa refund in Argentina. A delay in post-processing is plausible. There is no demonstrated safe retry interval. A useful control is a **fresh test sale** under the same terms, waiting at least 60 seconds after verified accreditation and rechecking immediately before its only refund request. This interval is an experimental choice. A single success would still leave balance, timing and provider variability as possible explanations.

## Handling the result in Rust

1. Check the original order, payment ID, card terms and refundable amount against persisted records. Build `order::Refund::online_partial(payment_id, amount)?` with a positive whole amount or exactly two fractional digits. It constructs a single transaction. The caller must check the remaining refundable balance.
2. Persist a distinct key for this intent. Call `client.order().refund(&order_id, &request, &key).await` once. On 422 the error retains `Failure::Validation` and reports `is_indeterminate()` for the write. Keep the original key and request. Never rotate the key to work around the response.
3. Read the original order, checking the seller, application, reference, currency and payment. Record a matching `failed` attempt separately. If the history is missing, pending or contradictory, leave the amount unresolved and reconcile with bounded reads. Preserve the request ID privately for support if available.
4. For this single-refund scenario, require a distinct refund ID, the original `transaction_id`, exact amount, `processed` refund and matching `refunded_amount`. Check `processed/partially_refunded` on both the [order](https://www.mercadopago.com.ar/developers/es/docs/checkout-api-orders/payment-management/status/order-status) and [payment](https://www.mercadopago.com.ar/developers/es/docs/checkout-api-orders/payment-management/status/transaction-status). A missing field or unchanged gross amount alone cannot prove the outcome.

## Reproduce the checks

On December 16, 2026, we used the payment identifier and amount in the [MLA partial refund example](https://github.com/mercadopago/openapi/blob/4bf7b8751434d29f5a1d9a2dfe498c69ce50d3cb/by-site/MLA/spec3.yaml#L987-L1007) as inputs to `Refund::online_partial`. Its serialized JSON matched the example exactly. This check required no payment request.

We fetched the public partial and total refund fixtures in the pinned [Java SDK](https://github.com/mercadopago/sdk-java/tree/0f3ac07bc2074dc02c966ad5795e2ac677007d85/src/test/java/com/mercadopago/resources/mocks/response/order) and [PHP SDK](https://github.com/mercadopago/sdk-php/tree/5c27ecebb063f027838ed060384f3e11cd4ce477/tests/MercadoPago/Resources/Mocks/Response/Order). Cobrizo decoded all four as `order::OrderResponse`. Each preserved the refund ID, transaction ID, reference ID, status and amount despite missing payment rows and paid totals. This checks response compatibility only.

Run the [synthetic equivalents](../tests/checkout_flows.rs), [request checks](../tests/safety.rs), [example](../examples/checkout_api.rs) and [reader checks](../tests/sandbox/checkout.rs) offline with cached dependencies.

```sh
cargo test --frozen --test checkout_flows short_order_refund_receipts
cargo test --frozen --test safety refund
cargo run --frozen --example checkout_api
cargo test --frozen --features sandbox --test sandbox automatic_partial_refund
```

The [opt-in reader](verification.md#optional-checkout-readback) can check a pre-existing test sale by GET. The successful automatic partial refund branch has only synthetic coverage.
