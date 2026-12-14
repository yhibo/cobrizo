# Product and country compatibility

This is a **documentation matrix**. No row certifies any account, product, hardware or live payment. Confirm seller country, application permissions, payment method availability and the current local API contract before integration.

## Country evidence

The [pinned site schemas](https://github.com/mercadopago/openapi/tree/4bf7b8751434d29f5a1d9a2dfe498c69ce50d3cb/by-site) describe supported currencies. The [tag metadata](https://github.com/mercadopago/openapi/blob/4bf7b8751434d29f5a1d9a2dfe498c69ce50d3cb/by-site/MLA/spec3.yaml#L41-L123) gives site lists for QR Orders and Terminals. The table also checks each site's public product guides. “Tag only” means that the standard country guide path returned 404 at review. “Unconfirmed” means neither source established the product there. These observations do not prove unavailability.

| Site | Local currency | QR purchase orders | Point | Subscriptions |
|---|---|---|---|---|
| Argentina · MLA | ARS | [Guide](https://www.mercadopago.com.ar/developers/es/docs/qr-code/payment-processing.md) and tag | [Guide](https://www.mercadopago.com.ar/developers/es/docs/mp-point/payment-processing.md) and tag | [Guide](https://www.mercadopago.com.ar/developers/es/docs/subscriptions/overview) |
| Brazil · MLB | BRL | [Guide](https://www.mercadopago.com.br/developers/pt/docs/qr-code/payment-processing.md) and tag | [Guide](https://www.mercadopago.com.br/developers/pt/docs/mp-point/payment-processing.md) and tag | [Guide](https://www.mercadopago.com.br/developers/pt/docs/subscriptions/overview) |
| Chile · MLC | CLP | [Guide](https://www.mercadopago.cl/developers/es/docs/qr-code/payment-processing.md) and tag | [Guide](https://www.mercadopago.cl/developers/es/docs/mp-point/payment-processing.md) and tag | [Guide](https://www.mercadopago.cl/developers/es/docs/subscriptions/overview) |
| Colombia · MCO | COP | Tag only | Unconfirmed | [Guide](https://www.mercadopago.com.co/developers/es/docs/subscriptions/overview) |
| Mexico · MLM | MXN | [Separate cash-out guide](https://www.mercadopago.com.mx/developers/es/docs/qr-code-ca/payment-processing.md), purchases unconfirmed | [Guide](https://www.mercadopago.com.mx/developers/es/docs/mp-point/payment-processing.md) and tag | [Guide](https://www.mercadopago.com.mx/developers/es/docs/subscriptions/overview) |
| Peru · MPE | PEN | Tag only | Unconfirmed | [Guide](https://www.mercadopago.com.pe/developers/es/docs/subscriptions/overview) |
| Uruguay · MLU | UYU | [Guide](https://www.mercadopago.com.uy/developers/es/docs/qr-code/payment-processing.md) and tag | [Guide only](https://www.mercadopago.com.uy/developers/es/docs/mp-point/payment-processing.md) | [Guide](https://www.mercadopago.com.uy/developers/es/docs/subscriptions/overview) |

For reproducibility, inspect `info.description` and `tags[].x-mp-sites` in each site file. Compare each country's developer domain at `/developers/{language}/docs/` with `qr-code/payment-processing.md`, `mp-point/payment-processing.md`, `mp-point/integration-test.md` and `subscriptions/overview.md`. The locale is Portuguese for Brazil and Spanish elsewhere. The [upstream README](https://github.com/mercadopago/openapi/blob/4bf7b8751434d29f5a1d9a2dfe498c69ce50d3cb/README.md) disagrees with its schema tags about QR, terminal and subscription sites. The general Orders path also serves several products. Mere route presence cannot establish QR or Point access. See [upstream inventory](upstream.md) for method-level evidence.

## Wire constraints

- The specialized QR builder targets **Argentina**. Static, dynamic and hybrid presentations all refer to one order. The local guide uses decimal strings with zero or two fractional digits. The builder computes exact totals to cents. Brazil and Uruguay also document those scales, but their payment rules and eligibility require separate verification.
- Chile's [QR contract](https://www.mercadopago.cl/developers/es/docs/qr-code/payment-processing.md) requires integer CLP, including for amounts carried in strings. Do not reuse an ARS total ending in `.00`. Other site descriptions allow decimals, subject to product-specific rules. Currency code syntax alone cannot enforce site or product restrictions.
- Prefer Orders for new online integrations where available. The [catalog](https://www.mercadopago.com.ar/developers/es/reference) also lists the legacy Payments API. Use exact JSON numbers for its numeric fields. Ask the seller's API for supported payment methods, installments and identification types. A list from another site cannot establish eligibility.
- Existing Point payment-intent operations are for migration support. Follow the [Point Orders migration guide](https://www.mercadopago.com.ar/developers/es/docs/mp-point/resources/migrate-payment-intent-to-orders) for new work. Older in-store QR routes are deprecated in the [schema](https://github.com/mercadopago/openapi/blob/4bf7b8751434d29f5a1d9a2dfe498c69ce50d3cb/spec3.yaml). Avoid retrying writes against alternate paths.
- Advanced payments, disbursements, partner fields and marketplace flows can have additional contractual or permission requirements. Confirm access separately. A successful local fixture does not grant access.

## Payment method catalog

The [Argentine example](https://www.mercadopago.com.ar/developers/es/reference/online-payments/checkout-api/payment-methods/get) shows single objects for `settings` and `financial_institutions` and a string for `processing_modes`. The [MLA schema](https://github.com/mercadopago/openapi/blob/4bf7b8751434d29f5a1d9a2dfe498c69ce50d3cb/by-site/MLA/spec3.yaml#L2410-L2441) lists arrays for the last two fields. Cobrizo accepts single entries and arrays for these three fields and serializes populated fields as arrays. [Synthetic tests](../tests/payment_method.rs) cover both representations and malformed entries.

## Customer lookup

[Checkout API via Orders](https://www.mercadopago.com.ar/developers/es/docs/checkout-api-orders/resources/migrate-payments-to-orders) keeps the Customers routes. The [Argentine search reference](https://www.mercadopago.com.ar/developers/es/reference/online-payments/checkout-api/customers/search-customer/get) requires an email address. Set `customer::Search::email` to the exact address. Cobrizo accepts broader queries for compatibility with the Go client. Keep URLs containing email addresses out of logs. Confirm the expected customer ID before using any saved card.

The [Argentine saved cards guide](https://www.mercadopago.com.ar/developers/es/docs/checkout-api-orders/payment-management/improve-payment-approval/saved-cards) shows a customer address object with null fields. Check the values of its fields before treating an address as populated. An embedded `cards: [{}]` leaves the card details unknown. Use `customer().list_cards` to verify the list for a known customer. The [test application results](argentina-tests.md#customer-creation-in-test-mode) distinguish profile creation from card operations.

The [local tests](../tests/recurring_flows.rs) cover a literal plus sign in the email address, an empty result and a matching customer with a saved card. They use synthetic records. No customer data was requested from the provider.

## Argentine online orders

The [Checkout API creation reference](https://www.mercadopago.com.ar/developers/es/reference/online-payments/checkout-api/create-order/post) allows manual processing. One [manual test order](argentina-tests.md#manual-order-in-the-checkout-api-application) returned a checkout link and, on retrieval, one item even though the request supplied no items. Keep the original cart and application context. A link alone cannot identify the checkout product, and a missing paid total cannot establish a zero balance.

For [cash vouchers](https://www.mercadopago.com.ar/developers/es/docs/checkout-api-orders/payment-integration/websites/rapipago-pagofacil), check the order and payment separately. [Rapipago](argentina-tests.md#checkout-api-via-orders-with-rapipago) returned `processing` before instructions were available. [Pago Fácil](argentina-tests.md#checkout-api-via-orders-with-pago-fácil) returned instructions at creation and still reported them after cancellation. Neither observation guarantees timing for either network. Only offer instructions for a matching unpaid ticket while both states are `action_required` with detail `waiting_payment`. The [read-only checks](verification.md#optional-checkout-readback) distinguish the two networks.

## Point order responses

The [Argentine Point order reference](https://www.mercadopago.com.ar/developers/es/reference/in-person-payments/point/orders/get-order/get) describes `payment_method.installments` as an integer but quotes it in the example. The shared order response accepts either `6` or `"6"` and serializes the count as a number. [Regression tests](../tests/point_response.rs) keep request counts and configured defaults numeric and reject fractions, signs and overflow. This checks decoding only.

In the [Argentine virtual terminal run](argentina-tests.md#point-with-a-virtual-terminal), the payment carried the requested amount throughout. The order did not report `total_amount`. Both paid amounts persisted after the simulated refund. Check the payment ID, amount and `refunded_amount` against the refund entry's `transaction_id` and amount. The first test did not record the refund entry’s own ID or exact status. A [separate QR simulation on Point](argentina-tests.md#point-qr-method-and-refund-receipt) verified a distinct ID and entry status `processed` while the order and payment were both `refunded`. A paid total alone cannot determine the remaining balance.

## Point status simulation

The [Point API reference](https://www.mercadopago.com.ar/developers/es/reference/in-person-payments/point/orders/simulate-order/post) documents `POST /v1/orders/{order_id}/events` for a **Point order created with test credentials**. A value of `qr` for `payment_method_type` describes a simulated method on Point. It gives no authority to use this endpoint on a standalone QR order.

For debit, omit `installments` on the event. An [Argentine Visa Debit decline](argentina-tests.md#point-debit-decline) returned one installment in the subsequent payment record. Keep this response value separate from the request settings.

Cobrizo sends an idempotency key with each simulation. The Point reference does not guarantee that `/events` deduplicates requests. HTTP 204 acknowledges a simulation request. The [test guide](https://www.mercadopago.com.ar/developers/es/docs/mp-point/integration-test) describes transitions of up to ten seconds, or forty for `action_required` in PDV mode. Use a bounded wait and reconcile by ID. If a read still shows `created` or `at_terminal`, keep the outcome open. Do not repeat the event to advance the order. Confirm processing before simulating `refunded`.

The [Argentine run](argentina-tests.md#point-with-a-virtual-terminal) covered all six documented target statuses via authenticated GETs. The [simulated cancellation](argentina-tests.md#decline-cancellation-and-expiry) returned payment detail `cancel_by_terminal`. The [status table](https://www.mercadopago.com.ar/developers/es/docs/mp-point/resources/status-order-transaction) lists `canceled_on_terminal`. Cobrizo preserves the received string.

A [terminal check](argentina-tests.md#point-qr-decline-and-terminal-check) still showed `at_terminal` after a 45-second wait. A later GET returned `action_required` with detail `check_on_terminal` on the order and payment. Treat polling limits as a point to pause and reconcile. Avoid inferring a final result from elapsed time. In a separate decline, `payment_method.type` differed from the requested `payment_method_type` of `qr`. A separate processed simulation requested `qr` and returned `account_money` without `provider`. Preserve the actual method and optional provider independently.

For an [API cancellation](https://www.mercadopago.com.ar/developers/es/docs/mp-point/payment-processing), `cancel_at_terminal` allows a pending HTTP 202. Both the order and payment can remain `at_terminal` while the payment detail is `cancellation_requested`. Wait for the cancellation notification and verify the order and payment by ID. A [local test](../tests/platform_flows.rs) models this sequence and the final payment detail `canceled_by_api`.

A [separate virtual order](argentina-tests.md#point-api-cancellation) in `created` returned HTTP 200 from `cancel`. A fresh GET confirmed payment detail `canceled_by_api`.

The standard virtual device is excluded from integration quality measurement. A [Point refund request](argentina-tests.md#point-refund-after-simulated-accreditation) after a simulated Visa accreditation returned HTTP 412. A subsequent GET still showed accreditation without a refund. Physical terminal behavior, webhook delivery, buyer payment and cancellation while `at_terminal` remain unverified externally. Use the [QR test buyer flow](https://www.mercadopago.com.ar/developers/es/docs/qr-code/test-integration) separately. For signing limits and delivery evidence see [notifications](notifications.md).
