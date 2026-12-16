# Mercado Pago Argentina · QR, Point, Checkout Pro and Checkout API results

[QR](#observed-results) · [Mobile purchase](#mobile-qr-purchase) · [Full QR refund](#full-refund-of-a-dynamic-qr-order) · [Point](#point-with-a-virtual-terminal) · [Point refund request](#point-refund-after-simulated-accreditation) · [Checkout Pro via Orders](#checkout-pro-via-orders) · [Preferences](#checkout-pro-via-preferences) · [Merchant Orders](#merchant-orders-search) · [Orders search](#checkout-api-orders-search) · [Rapipago](#checkout-api-via-orders-with-rapipago) · [Pago Fácil](#checkout-api-via-orders-with-pago-fácil) · [Manual order](#manual-order-in-the-checkout-api-application) · [Visa approval](#automatic-visa-approval) · [Visa decline](#visa-issuer-decline-after-http-402) · [Signed order webhook](#signed-order-webhook-and-automatic-capture) · [Customers](#customers-search-by-email) · [Environment](#checkout-environment-diagnostics) · [Private readback](verification.md#optional-sandbox-readback) · [API coverage](coverage.md)

On 2026-12-12 an isolated Argentine **Código QR** test application exercised the shared Mercado Pago API. The seller was independently identified in the **Prueba** panel. The API returned the expected ID, site `MLA` and tag `test_user` from `GET /users/me`. The application ID on the test credential panel differed from the parent application's number. The **test** application ID matched the one on the retrieved orders.

All data submitted for orders and store fixtures was for integration testing. This record deliberately omits credentials, identifiers, request bodies, response bodies, QR images and customer data. The observations below apply to the stated test applications in Argentina. Each product has its own verification scope. Production eligibility and other countries require separate checks.

## Observed results

| SDK operation | External observation |
|---|---|
| `user().get` | HTTP 200. Confirmed seller before executing requests. |
| `qr().create_store`, `get_store`, `search_stores` | HTTP 201, 200 and 200. Matched a new test branch by its unique external ID and provider ID. A search for an absent branch returned 404. |
| `qr().update_store`, `delete_store` | HTTP 200 for a name-only change. A later lookup confirmed the new name. Deletion returned HTTP 200 with matching store and user. A subsequent search returned 404. |
| `qr().create_register`, `get_register`, `search_registers` | HTTP 201, 200 and 200 with POS v2. Matched the seller, store and external register. The attended register reported `pdv` and included a static QR payload. |
| `qr().update_register`, `delete_register` | Name change returned 200. Search showed the change. Removal returned 204. A later search by store returned zero registers before the temporary branch was deleted. |
| `qr().create`, `get`, `cancel` | Static, dynamic and hybrid orders each returned 201, 200 and 200. A further GET returned 200 and confirmed `canceled` for each order and its sole payment. Each order was for ARS 100.00 of test value. |
| Expired dynamic cart | A bounded `order().search` and a fresh `qr().get` both returned HTTP 200. The same order and payment showed `expired`. The description and all three lines matched by title, quantity and exact unit price. The requested total was ARS 5,500.00. Two direct reads showed no positive amount paid or refunded. Neither establishes whether anyone scanned the QR or which lines the buyer saw. |
| Dynamic order replay | Repeating the identical create request with its original key returned 201 with the **same order ID and payment ID**. A GET confirmed the original order was still open before cancellation. One immediate replay does not establish a retention period. |
| `order().get`, `order().search` | HTTP 200 for the general client as well. A bounded UTC date window and the original external reference recovered the same canceled QR order. |
| `identification_type().list`, `payment_method().get` | HTTP 200 for each catalog. Verified the presence of DNI and a nonempty payment method catalog with type and status. This does not establish Checkout eligibility. |
| `installments().get` | HTTP 200. A quote using an active catalog method and ARS 1000.00 of test value returned matching plans. No card details, issuer or BIN were supplied. |
| [Ignored readback test](../tests/sandbox.rs) | Passed separately against the dynamic test order, including its expected reference, test application, seller, register, country and currency. |

The temporary setup used to check updates and removal was separate from the register used for QR orders. The register supplied the reusable QR. Dynamic and hybrid creation also returned an order-specific payload. Static creation omitted that payload. The December 12 checks covered the server side. A [later dynamic order](#mobile-qr-purchase) also covered buyer approval.

### Static QR cancellation with the original payment

On December 15, 2026, the Argentine **Prueba** seller, store and register matched. A search for open QR orders in the previous 48 hours returned zero results. One static order for two units at ARS 7,000.00 and one at ARS 1,500.00 returned HTTP 201. The register QR stayed unchanged. We checked the same open order before sending one cancellation request, which returned HTTP 200.

The [independent readback](verification.md#static-qr-cancellation) matched the original order and payment IDs, register and ARS 15,500.00 subtotal. The order reported `canceled/canceled` and the payment reported `canceled/canceled_by_api`. No payment activity was reported. This run covered merchant cancellation only. It did not exercise a mobile purchase or decline.

## Observed exceptions

- The branch API rejected two location variants with HTTP 400. The accepted test case used the accented locality name and the corresponding jurisdiction. Preserve accents and use the correct locality and coordinates. The test does not establish a general rule for address normalization.
- An immediate store update returned HTTP 423. The SDK reported a lock and made no automatic retry. A later read confirmed the original name. A replacement request containing name, location and the unchanged external ID returned HTTP 400. A name-only update succeeded. The rejection did not isolate a single field. Use a minimal update and reconcile before another write.
- A successful update was followed by a search that did not yet match the expected state. A later search and direct read agreed. Do not retry a mutation solely because the first search result differs.
- The [store search reference](https://www.mercadopago.com.ar/developers/es/reference/in-person-payments/qr-code/stores/search-store/get) documents `store_not_found`. The SDK preserves HTTP 404 as an error. Never convert every 404 to an empty result or assume a previous create failed.

## Reproduce safely

Run the [QR lifecycle and recovery checks](../tests/qr_lifecycle.rs), Point simulations and Checkout cases locally without credentials. All ten external readbacks are opt-in and remain ignored in this run.

```sh
cargo test --locked --test qr_lifecycle --example qr_recovery
cargo test --locked --test platform_flows --test point_response --test node_variants
cargo test --locked --features sandbox --test checkout_flows --test sandbox
```

External writes were performed in a separately controlled test run. The repository contains no automatic external writer. For an authorized repetition follow the [official setup](https://www.mercadopago.com.ar/developers/es/docs/qr-code/create-store-and-pos) and [test procedure](https://www.mercadopago.com.ar/developers/es/docs/qr-code/test-integration/test-purchase).

1. Obtain the application and seller identifiers independently from the **Prueba** credential details for the dedicated Argentine QR application. Keep credentials out of Cargo, command arguments, logs and CI. Check the seller identity, site and test tag before creating anything. Stop on any ambiguity.
2. Use an exclusive test store and register. Compare owner, provider ID, external ID and store. Choose a fresh nonpersonal reference, one test item, an explicit short expiry and distinct create and cancellation keys. Keep the exact intent and keys in protected application state.
3. Create the dynamic order. Retrieve it by its returned ID and verify seller, test application, QR type, reference, register, mode, `ARG`, `ARS`, exact total and a single matching payment. Check for the dynamic payload without logging it.
4. For the replay check only, repeat the same successful create with identical bytes and key. Compare both IDs. Read the original order again. Do not perform this experiment after a timeout or unknown result.
5. Cancel only an independently matched test order still in `created` with its payment open. Use the cancellation key and retrieve the order again to check both states. If an assertion fails, reconcile the known order first. Never cancel an unrelated order. Use separate intents for static and hybrid runs.
6. Check recovery by searching only the expected reference within a narrow [RFC 3339 date range](https://www.mercadopago.com.ar/developers/es/reference/online-payments/checkout-api/search-order/get). Verify the full identity again before acting. Run the [private readback](verification.md#optional-sandbox-readback) while the register still exists. Remove only temporary fixtures whose ownership and lack of outstanding orders are established.

For an [expiry check](https://www.mercadopago.com.ar/developers/es/reference/in-person-payments/qr-code/orders/get-order/get), use a separate unpaid dynamic order with a short lifetime. After the deadline, retrieve the order by its original ID. If you also search within the creation window, keep the direct read independent of the search result. Match the original cart and identifiers. Check the order and its payment independently. Elapsed time alone cannot prove either state.

For a [mobile purchase](https://www.mercadopago.com.ar/developers/es/docs/qr-code/test-integration/test-purchase), use the app on a phone, a separate order and a different Argentine test buyer. Before scanning, check that the app is signed in as that buyer and use only test payment methods. After payment, run the [full-price QR check](verification.md#qr-payment-accreditation) against the original order and payment IDs. A successful scan alone cannot establish a payment. Verify the payment, any refunds and [notifications](notifications.md) independently. Point event simulation only applies to Point orders.

## Dynamic QR expiry and accreditation

On December 13, 2026, two lookups for the previous day's cart returned HTTP 200 with empty `data`. Both used the original creation window, one with the external reference and one without. This tells us only that those searches returned no matches. Keep the original order and payment IDs for direct reads. An empty page cannot establish deletion or justify another POST.

We used a **separate** dynamic order in the Argentine QR test application to check how the [accreditation test](verification.md#qr-payment-accreditation) handles an expired payment. We verified the seller, application and register, used a fresh reference and idempotency key, and requested a 60-second lifetime. Three fictional lines totaled ARS 5,500.00.

| Step | Observation |
|---|---|
| Create once and retrieve by ID | HTTP 201, then 200. The order and its only payment were both `created`. |
| Check the QR image locally | We encoded the returned payload with Segno. ZXing-C++ recovered the original bytes at native size and at widths of 216, 256 and 300 pixels. |
| Retrieve after the requested lifetime | HTTP 200. The same order and payment both had status and detail `expired`. The register, reference, description, line titles, quantities, unit prices and totals matched. No positive paid or refunded amount was reported. |
| Run the separate accreditation test | Three authenticated GETs ended in `QR accreditation not established`, the expected refusal. This message does not identify which individual condition failed. |

We did not present this short-lived QR to a buyer. The image check verifies the bytes only. The [mobile purchase](#mobile-qr-purchase) used a different order. The [local regression](../tests/sandbox/qr_accredited.rs) demonstrates why an order can pass identity checks and still fail accreditation.

## Mobile QR purchase

Two mobile purchases with dynamic QR passed the full-price check. We compared the payment reference with the receipt for the first purchase and checked a [multiline description after payment](#multiline-description-after-payment) for the second.

For the first purchase on December 14, 2026, we used Cobrizo at `6757df0` with the dedicated Argentine QR test application. We verified the seller (`MLA`, `test_user`) and the `pdv` register. This was a new dynamic order, separate from the expired carts.

| Step | Observation |
|---|---|
| Create and retrieve | We requested a 30-minute lifetime (`PT1800S`). The POST returned 201. A GET returned 200 and showed `created`. The description and all three line titles, quantities and unit prices matched the request. Four units totaled ARS 5,500.00. |
| Pay on a phone | The preview showed the order description and total without the individual cart lines. The receipt text showed the date and amount without line items. These observations apply to this purchase. |
| Reconcile by ID | A fresh GET returned 200. The order showed `processed` and its only payment showed `processed/accredited`. The [independent accreditation check](verification.md#qr-payment-accreditation) confirmed the original payment ID, country `ARG`, currency `ARS` and full amount paid. The response showed no refund at that time. |

**Receipt comparison.** A later search used the original external reference, `type=qr`, page 1, page size 1 and a three-minute window around creation. It returned one row with `paging.total` equal to `"1"`. A direct [QR order GET](https://www.mercadopago.com.ar/developers/es/reference/in-person-payments/qr-code/orders/get-order/get) then confirmed `processed/accredited` on both the order and the payment. The number on the buyer's receipt matched `transactions.payments[0].reference_id` exactly. We compared them locally. This is one observation, not a rule for other receipts or products. The check did not call Payments.

### QR preview checks

We reused the same three products and total in separate dynamic test orders. Each used a fresh reference and idempotency key. We compared the description, quantities, unit prices and total on retrieval.

| Description | Observation |
|---|---|
| Short summary, first attempt | POST returned 201 and GET returned 200. The buyer missed the scan. A later GET confirmed `expired` on the order and its only payment, with no paid amount reported. |
| Short summary, new order | The phone displayed the complete description with all three quantities and product names together in the heading. The preview showed the total without separate item rows. A subsequent GET still showed `created` with no paid amount reported. |
| Heading and three subtotals | The POST response (201) and GET response (200) preserved all three line feeds in `description`. The three structured items also matched. The phone preview showed the heading followed by an ellipsis and the total. It omitted all three [product lines](qr.md#show-the-cart). A GET after the scan still showed `created` with no paid amount reported. The buyer subsequently completed this test purchase. |

### Multiline description after payment

On December 14, 2026, a new GET of the last order above returned 200. The order was `processed` and its only payment was `processed/accredited`. The description still matched exactly, including the three line feeds. We checked the title, quantity and unit price of each item against the original cart. The [accreditation check](verification.md#qr-payment-accreditation) read the same order again through the general Orders client and confirmed the full ARS 5,500.00 against the original payment ID.

The buyer’s **Activity** screenshot showed approval, the total and a credit card payment method. The screenshot showed neither the order description nor the product lines. The buyer reported using a test card. The accreditation check does not identify the card type. We did not inspect a downloadable receipt for this second purchase. These observations apply to this test and app view.

### Products without an order description

For a separate preview, we kept the dynamic mode, test register, three products and ARS 5,500.00 total. We used a fresh reference and idempotency key. The serialized request omitted both `description` and `title` at the order level. Each item retained its own title, quantity and unit price.

Neither the create response (201) nor the direct GET (200) supplied an order description to the SDK. The GET matched all three items and showed the order and its single payment in `created`. The [local test](../tests/qr.rs) checks the distinction between an omitted field and a null value in the request. The buyer reported seeing only “Producto” in the heading and the ARS 5,500 total below it. The preview showed no product rows. Omitting the description did not make the cart visible in this test.

**Unexpected test accreditation.** This separate order was intended for preview only. A follow-up GET still showed `created` with no paid amount reported. The next GET showed the same order in `processed` and its only payment in `processed/accredited`. The [full-price check](verification.md#qr-payment-accreditation) retrieved the same order through the general Orders client and matched the original payment ID and ARS 5,500.00 paid. These reads cannot identify who initiated the payment or establish that scanning alone caused it. We stopped displaying the code. A test QR displayed for inspection can still be paid in the test environment.

### Hybrid QR with two line items

On December 14, 2026, we checked the dedicated Argentine test seller, store and register. A search for QR orders in `created` over the previous 48 hours returned zero matches. We submitted a hybrid order with a fresh reference, a new idempotency key, a 15-minute lifetime and a description distinct from both product titles.

The POST returned 201. A GET by ID returned 200 and confirmed the hybrid mode, the description, two tickets at ARS 7,000.00 each and one service charge at ARS 1,500.00. The titles, quantities, unit prices and units matched. Both the order and its only payment were in `created` for ARS 15,500.00.

We displayed the order-specific QR next to the merchant's itemized ticket. The buyer reported that the mobile preview showed only “Compra en local” and the total. Neither item appeared separately. After the scan we checked that the order and payment were still open, canceled the order and retrieved it again. Both states were `canceled`, with no paid amount reported.

### Hybrid purchase with the register QR

We used a second hybrid order for the same cart, seller, application, register and 15-minute lifetime. We used a new reference and idempotency key. The register's `qr_response.qr_code` matched before and after creation and differed from this order's `type_response.qr_data`. Only the reusable code appeared next to the ticket. We decoded the QR image at four sizes before display and compared the bytes with the register response.

The buyer reported the same preview as for the order-specific code, with “Compra en local” and the total but no product rows. This comparison covers two Argentine test orders. It cannot establish how a production wallet renders the cart.

The first read confirmed `created`. A later GET showed a processed order and one payment in `processed/accredited` for the entire ARS 15,500.00. A bounded search matched the seller, original reference and order ID. A fresh GET through the general Orders client linked the original payment ID to the same application and register. It confirmed the full amount, a credit card payment, the description and both line items. The response reported no refunds, cash-outs or chargebacks. We did not cancel or refund the purchase.

The general GET omitted `live_mode` on both the order and payment. We verified the [test environment](https://www.mercadopago.com.ar/developers/es/docs/qr-code/test-integration) separately through the test credentials panel and the dedicated Argentine `test_user` seller. The merchant screen displayed only the register code. The API identified the paid hybrid order but did not establish which code initiated payment. We then ran the [opt-in accreditation test](verification.md#qr-payment-accreditation) with `COBRIZO_TEST_QR_MODE=hybrid`. It verified the seller, register, original order and full payment through three separate GETs.

### Full refund of a dynamic QR order

On December 14, 2026, we refunded the [multiline test purchase](#multiline-description-after-payment) for ARS 5,500.00. The buyer reported using a test credit card. We identified this sale by its original reference, order and payment IDs. Several other orders had the same total.

| Step | Result in the Argentine QR test application |
|---|---|
| Verify before writing | The dedicated test seller, application, store, register, dynamic mode and three product lines matched. The [accreditation test](verification.md#qr-payment-accreditation) confirmed one full-price payment. A fresh GET reported no previous refund records. |
| Request one [full refund](https://www.mercadopago.com.ar/developers/es/reference/in-person-payments/qr-code/orders/refund-order/post) | `qr().refund` sent one POST with `Refund::Full`, a new idempotency key and no body. HTTP 201 returned one refund in `processing` for the full amount, with its own ID and the original payment ID as `transaction_id`. |
| Check progress | Three GETs returned HTTP 200. The same refund was still `processing`. The payment omitted `refunded_amount`. We kept the request pending and did not repeat the POST. |
| Reconcile later | A fresh GET returned HTTP 200. Both order and payment showed `refunded/refunded`. The single refund was `processed`, with the same refund ID and payment link as the acknowledgement. Its amount and the payment's `refunded_amount` each matched ARS 5,500.00. |

A separate [read-only refund test](verification.md#qr-full-refund-readback) passed on the same order. It checked the seller and register, then retrieved the order through the general Orders client. The refund ID matched the original acknowledgement. This test cannot issue another refund.

This verifies a full refund through the QR Orders API. We did not measure the transition time or verify a webhook, buyer statement or bank settlement. The [local regression](../tests/qr_lifecycle.rs) uses synthetic intermediate states and a different amount. Buyer payment with `mode=static`, QR declines, notification delivery and partial QR refunds remain open.

## QR pricing and item categories

On December 13, 2026, we used the same dedicated Argentine test register in `pdv` mode. The [QR order reference](https://www.mercadopago.com.ar/developers/es/reference/in-person-payments/qr-code/orders/create-order/post) excludes combining item categories with explicit payment method discounts. We kept the two cases separate. Each requested two units at ARS 1,250.50 each, one payment of ARS 2,501.00 and a 30-second duration. We used distinct references and idempotency keys. We did not display the codes or initiate payment.

**Static QR with one external item category.** The POST returned 201 and the first GET returned 200. Both matched the category, quantity, unit price, original amount and duration, with the order and payment in `created`. A GET after a 39-second wait returned 200 but failed the combined expiry check. That response did not isolate which state or detail differed.

A later, bounded search matched the original reference, order and payment by their stored fingerprints. Another GET by ID returned 200. It confirmed `expired/expired` on both the order and payment and retained the category. We never repeated creation. The later result cannot establish the exact transition time.

**Hybrid QR with an offer for account money.** The order total and the only payment amount remained ARS 2,501.00. The offer for `account_money` specified a new total of ARS 2,250.90. All four responses retained both prices and the requested duration.

| Request | Order status and detail | Payment status and detail |
|---|---|---|
| POST 201 and first GET 200 | `created/created` | `created/ready_to_process` |
| GET 200 after a 39-second wait | `created/created` | `created/ready_to_process` |
| GET 200 after another 40-second wait | `expired/expired` | `expired/expired` |

The waits between reads do not measure the exact transition time. The reads matched the original application, seller, register, reference, order and payment IDs, line and amounts. They confirm an **offered price**. They cannot establish that a buyer saw it or received the discount. The [local regression](../tests/qr_lifecycle.rs) reproduces the delayed transition without a timer or a second write.

## Point with a virtual terminal

On December 13, 2026, a dedicated **Point** application used the [standard virtual terminal](https://www.mercadopago.com.ar/developers/es/docs/mp-point/integration-test) in **Prueba**. The seller from `GET /users/me` matched the panel, site `MLA` and tag `test_user`. The first four orders covered five simulated events. A [fifth order](#point-api-cancellation) tested cancellation through the API. [Two more orders](#point-qr-decline-and-terminal-check) covered a decline requested with `payment_method_type=qr` and the remaining simulation status, `action_required`. An [eighth virtual order](#point-qr-method-and-refund-receipt) checked how a successful QR simulation represents the payment and refund.

### Simulated processing and refund

The first order requested `no_ticket`, a ten-minute lifetime (`PT10M`) and one payment of ARS 2,501.00.

Each [GET by ID](https://www.mercadopago.com.ar/developers/es/reference/in-person-payments/point/orders/get-order/get) matched the order, payment ID, application, seller, reference, country and currency. The SDK reported the amount on the payment and no order `total_amount` in any of the three states.

| Request | Follow-up GET |
|---|---|
| `POST /v1/orders` returned 201 | HTTP 200. The order showed `created` with detail `created`. The payment showed `created` without a detail or method. Neither reported a paid amount. |
| [`POST /v1/orders/{order_id}/events`](https://www.mercadopago.com.ar/developers/es/reference/in-person-payments/point/orders/simulate-order/post) for `processed` returned 204 | HTTP 200. Order and payment showed `processed` with detail `accredited`. The method was Visa credit in one installment. Payment `paid_amount` and order `total_paid_amount` each showed ARS 2,501.00. |
| A second event POST for `refunded` returned 204 | HTTP 200. Order and payment showed `refunded` with detail `refunded`. Both paid amounts persisted. The payment reported `refunded_amount` of ARS 2,501.00. One refund matched that amount and linked to the payment ID through `transaction_id`. |

The refund check accepted either `processed` or `refunded` for the refund entry itself. It did not distinguish the two or check the entry's own ID. The [local flow](../tests/platform_flows.rs) uses a synthetic `processed` entry with no ID. [Response tests](../tests/point_response.rs) cover missing entries and conflicting payment links or amounts.

### Decline, cancellation and expiry

Three more virtual orders used **one payment of ARS 2,782.75 each**. Each had its own reference, a ten-minute lifetime and `no_ticket`. The test checked the seller before every operation. For each order, creation returned 201 and GET returned 200 with `created` on the order and payment. The order detail was `created` and the payment had no detail. Each event was submitted once and returned 204. Follow-up reads matched the original order, application, seller, terminal, reference, payment ID, currency and payment amount.

| Event requested | GET observations after the event | Final payment on that order |
|---|---|---|
| `failed` with `insufficient_amount`, Visa credit, one installment | The order and payment first showed `at_terminal`. Only the order reported that detail. The order then showed `failed` with detail `failed`. | `failed` with detail `insufficient_amount`. The method and installment count matched. |
| `canceled` | Repeated reads showed `canceled` with order detail `canceled`. | `canceled` with detail `cancel_by_terminal`, without a payment method. |
| `expired` | Several reads still showed `created`. The order then showed `expired` with detail `expired`. | `expired` with detail `expired`, without a payment method. |

The [Point status table](https://www.mercadopago.com.ar/developers/es/docs/mp-point/resources/status-order-transaction) lists `canceled_on_terminal`. The virtual terminal returned **`cancel_by_terminal`** on repeated reads. Cobrizo [preserves both strings](../tests/node_variants.rs). These three orders omitted `total_amount` and `total_paid_amount`. The payments omitted `paid_amount` and no refund entries appeared. Missing fields do not establish a zero balance.

**These first five events were simulations.** The expiry case exercised an event, without waiting for the ten-minute deadline. Cobrizo sent a distinct key for each operation. The event endpoint gives no documented guarantee of deduplication. A 204 alone cannot establish a transition. Reconcile by ID before taking another action. Only request a simulated refund after confirming processing. See [Point timing and limits](compatibility.md#point-status-simulation).

### Point API cancellation

In the same **Prueba** application, `GET /users/me` returned HTTP 200 for the expected seller with site `MLA` and tag `test_user`. The SDK decoded the HTTP 200 response from [`GET /terminals/v1/list?limit=1&offset=0`](https://www.mercadopago.com.ar/developers/es/reference/in-person-payments/point/terminals/get-terminals/get). We recorded no device count or IDs and did not select a terminal from the list.

After checking the seller again, we created a fifth order on the standard virtual terminal with `PT10M`, `no_ticket` and one payment of ARS 2,782.75. The [cancellation request](https://www.mercadopago.com.ar/developers/es/reference/in-person-payments/point/orders/cancel-order/post) used its own idempotency key and omitted `x-allow-cancelable-status`. We sent no `/events` request for this order.

| Request | HTTP | Order status and detail | Same payment |
|---|---|---|---|
| `POST /v1/orders` | 201 | `created` / `created` | `created` |
| `GET /v1/orders/{id}` | 200 | `created` / `created` | `created` |
| `POST /v1/orders/{id}/cancel` | 200 | `canceled` / `canceled` | `canceled` / `canceled_by_api` |
| `GET /v1/orders/{id}` | 200 | `canceled` / `canceled` | `canceled` / `canceled_by_api` |

All four responses matched the expected application, seller, reference, terminal, order type, currency and payment amount. None reported a positive amount paid or refunded. We saw no `live_mode` flag set to `true`.

This verifies [synchronous cancellation](https://www.mercadopago.com.ar/developers/es/docs/mp-point/payment-processing) from `created`. This cancellation test did not exercise `cancel_at_terminal`, use hardware, process a buyer payment or verify webhook delivery.

### Point QR decline and terminal check

Two new orders on the same standard virtual terminal each requested one payment of ARS 2,782.75 and `no_ticket`. Both creations returned HTTP 201. The first GET of each order returned HTTP 200 with `created` on the order and payment. We sent each event once with a separate key. Both returned HTTP 204. Direct GETs by the original order IDs matched the application, test seller, terminal, reference, currency, amount and original payment IDs.

| Event | GET after the event | What the result establishes |
|---|---|---|
| `failed`, method type `qr`, detail `high_risk` | After a 15-second wait, the order and payment showed `failed`. The payment detail was `high_risk`. | The decline matched. The returned payment method type was present and differed from `qr`. The check did not retain its exact value or inspect `provider`. |
| `action_required` | After a 45-second wait, both statuses were `at_terminal`. The order detail was `at_terminal` and the payment had no detail. A later GET showed `action_required` with detail `check_on_terminal` on both. | The requested status appeared without resending the event. It establishes neither approval nor rejection. |

For the decline, we requested `PT10M` and omitted the brand and installments. A [Point event](https://www.mercadopago.com.ar/developers/es/reference/in-person-payments/point/orders/simulate-order/post) with method type `qr` does not exercise [mobile QR checkout](#mobile-qr-purchase). Read the payment's method and optional provider independently. A [local regression](../tests/platform_flows.rs) supplies synthetic values for both fields.

For the terminal check, we omitted `expiration_time` and `screen_time`. The responses did not report either field. The [testing guide](https://www.mercadopago.com.ar/developers/es/docs/mp-point/integration-test) describes up to 40 seconds for this PDV scenario. We did not independently verify the simulator's mode or measure the exact transition time. To resume the check, we matched a narrow order search against saved digests of the reference, order ID and payment ID, then read the original order by ID. The search omitted the country. The direct GET confirmed Argentina. Neither case reported a positive paid or refunded amount.

### Point QR method and refund receipt

We created a separate Point test order with one payment of ARS 2,794.25, `PT10M` and `no_ticket`. We left the default payment method unset. The POST returned 201 and a GET by ID returned 200 with `created` on the order and payment. We rechecked the Argentine test seller before each GET. Each write used a distinct key and ran once.

| Request to the Point simulator | Direct GET of the same order after a 16-second wait |
|---|---|
| `processed`, detail `accredited`, method type `qr`, without brand or installments. HTTP 204. | HTTP 200. Both the order and payment reported `processed/accredited`. The payment's `paid_amount` and order's `total_paid_amount` matched the full amount. |
| `refunded` only, after confirming processing. HTTP 204. | HTTP 200. Both reported `refunded/refunded`. Both paid amounts persisted. The payment's `refunded_amount` and the only refund entry matched the full amount. |

**The requested method and reported method differed.** Both post-event GETs returned `account_money` as the payment method's `type` and `id` and omitted the payment's `provider`. The refund entry had status `processed` and its own ID, distinct from the order and payment IDs. Its `transaction_id` matched the original payment. The [receipt regression](../tests/point_response.rs) uses synthetic identifiers.

The test compared selected JSON fields in memory with the Rust model, including IDs, statuses, method, provider and amounts in centavos. These observations apply to this order only. They do not identify the method on the earlier decline or establish a general mapping. Both simulations used `/events`. We did not call `/refund`, use a buyer app or move real funds.

### Point refund after simulated accreditation

On December 14, 2026, a ninth Point test order used the standard virtual terminal, a ten-minute lifetime, `no_ticket` and one payment of ARS 2,501.00. We checked the dedicated Point **Prueba** panel, the seller, country, site and `test_user` tag. All three POSTs used different idempotency keys and ran once each.

| Step | Observation |
|---|---|
| Create and retrieve | HTTP 201 then 200. The order and payment showed `created`. The seller, application, terminal, external reference, currency and amount matched. |
| Simulate accreditation | The `processed` event returned 204. After 16 seconds, a GET returned 200 with `processed/accredited` for the order and payment, Visa credit in one installment and the full paid amount on both. |
| [Request a full refund](https://www.mercadopago.com.ar/developers/es/docs/mp-point/payment-processing) | `order().refund_total` sent a bodyless POST to `/v1/orders/{id}/refund`. The service returned **HTTP 412**. We stopped writes. |
| Read back independently | After rechecking the seller, a two-minute window around creation, `type=point`, the exact external reference and a page size of one returned one matching order. Search and [GET by ID](https://www.mercadopago.com.ar/developers/es/reference/in-person-payments/point/orders/get-order/get) both returned 200. The order and its payment still showed `processed/accredited`. The GET reported no refund entry or positive refunded amount. |

**No refund was confirmed.** The [Point refund reference](https://www.mercadopago.com.ar/developers/es/reference/in-person-payments/point/orders/refund-order/post) does not identify a cause for 412. The SDK retained the status as `Failure::UnexpectedStatus` and discarded the error body. This case cannot establish a product-wide restriction. The earlier simulation of `refunded` used the [events endpoint](https://www.mercadopago.com.ar/developers/es/docs/mp-point/integration-test). We did not send that event on this order. The [local regression](../tests/platform_flows.rs) checks that a configured read retry never replays the refund POST.

### Point debit decline

On December 14, 2026, the Argentine Point test seller created a **new virtual order for ARS 2,501.00** with `no_ticket` and a ten-minute lifetime. The order and payment were in `created` at creation (201) and on the first GET (200). We sent a single [decline event](https://www.mercadopago.com.ar/developers/es/docs/mp-point/integration-test) with `failed`, `bad_filled_card_data`, `debit_card` and `debvisa`. The request omitted `installments`. It contained no card data.

The event returned 204. After a 16-second wait, GET returned 200 and the order and payment identities matched, but the state check failed. We did not record the intermediate state or repeat the event.

A later read verified the seller again. A two-minute creation window with the exact reference, `type=point`, page one and size two found one order. The search and direct GET each returned HTTP 200. The GET matched the seller, test application, virtual terminal, reference, currency and amount.

| GET field | Observed value |
|---|---|
| Order status and detail | `failed` / `failed` |
| Payment status and detail | `failed` / `bad_filled_card_data` |
| Payment method | Visa Debit (`debvisa`), `installments=1` |

The response showed no positive paid, confirmed or refunded amount, authorization code or refund entry. The [local regression](../tests/node_variants.rs) checks that the event omits installments while the receipt retains the reported count. This verifies the simulator and GET response. It does not measure webhook delivery, a real issuer decision or physical hardware.

### Point installment preset

On December 14, 2026, we verified a dedicated Point application in **Prueba**. The seller lookup returned HTTP 200 with the expected identity, country AR, site MLA and test-user tag. We requested one new Point order for ARS 2,501.00 on the standard virtual terminal with a ten-minute lifetime, `no_ticket`, credit card, three installments and `installments_cost=buyer`.

The creation request returned **HTTP 400**. The check retained no provider error body or confirmed order ID. We stopped before cancellation, events or search and did not repeat the POST. The [Point guide](https://www.mercadopago.com.ar/developers/es/docs/mp-point/payment-processing) lists prior commercial enablement for preset installments. The response status alone cannot establish whether enablement caused this rejection. The [local Point example](../examples/point.rs) verifies the preset request and a synthetic 400, plus a separate simulated terminal cancellation. External acceptance and asynchronous cancellation remain open.

### Point catalog check

In a separate read-only check on December 14, 2026, the same application's test seller matched and the identification catalog included DNI. The payment-method list contained a Visa record, but the combined check for a unique, active credit entry failed. That run did not distinguish a duplicate ID, a status mismatch or a payment type mismatch. It stopped before the quote. A second run checked for duplicates separately and found multiple records with ID `visa`. It stopped before evaluating their status or type. The [payment method reference](https://www.mercadopago.com.ar/developers/es/reference/online-payments/checkout-api-payments/payment-methods/get) describes the ID and type separately. Neither the reader nor the [local example](../examples/catalog.rs) selects an arbitrary first record.

A third run used the [revised credit check](../examples/support/catalog.rs). Every matching Visa record was active. At least one omitted `payment_type_id` or reported a value other than `credit_card`. This check cannot say which. The reader stopped before the credit quote. The earlier [successful quote](#observed-results) used a different application. These catalog requests did not submit a payment, card data or an order.

**We verified an explicit Visa credit offer for ARS 1,000.00 in the Point test application.** A [separate read-only test](verification.md#catalog-and-installments) checks whether one qualifying offer exists. It leaves the uniform catalog check in place. Each run independently checked the test seller, DNI and an active Visa credit record whose stated limits permit that price. The [MLA quote request](extensions.md#installment-quotes) used only `payment_method_id=visa` and `amount=1000.00`.

| Read | Evidence |
|---|---|
| Initial offer check | The SDK decoded the response. The original check rejected it without identifying the failed condition. |
| Diagnostic read | At least one Visa quote explicitly reported a type other than `credit_card`. The check stopped at that row. The other type was not recorded. |
| [Offer check at 245aecd](https://github.com/yhibo/cobrizo/commit/245aecdfe70f4653cad5e6015f7f4986885644cf) | Passed. One explicit Visa credit quote contained a single installment for the exact price and an eligible option with at least two installments. Rows of other types could not supply either plan. |

The last result establishes a catalog offer. It does not show that a Point device accepts a specific installment preset, that financing is interest-free or that any payment was approved. The [three-installment order](#point-installment-preset) remains unverified.

## Checkout Pro via Orders

On December 12–13, 2026 (Argentina), a separate **Checkout Pro** application configured for **Orders** was checked in **Prueba**. The Rust client verified the expected seller, `MLA` and `test_user` before the requests. We used three separate carts with distinct references and idempotency keys. Orders reported accreditation for a [guest Visa purchase](#guest-card-approval). A later [Payments search](#payments-search-environment-conflict) raised an unresolved environment conflict. The other two carts tested a form without payment and cancellation before payment, each for ARS 2,501.00. The first contained two fictional notebooks at ARS 1,250.50 each.

### Guest card form

| Step | Observed result |
|---|---|
| [Create](https://www.mercadopago.com.ar/developers/es/docs/checkout-pro-orders/create-order) | One `POST /v1/orders` returned HTTP 201. The test order ID, seller, application, reference, online type, Argentine country code, ARS currency and total of ARS 2,501.00 matched. A combined check of status, processing mode, link and explicit zero paid failed. The failing field was not isolated on that response. The original ID was retained and creation was never repeated. |
| Retrieve by ID | Repeated GETs returned HTTP 200. The same order was `online`, `manual` and `created`. The title, quantity and unit price matched. The HTTPS checkout link included the order ID and another parameter. No payments were listed. The SDK reported neither `total_paid_amount` nor `status_detail`. The [opt-in checkout readback](verification.md#optional-checkout-readback) passed on repeated runs. |
| Search and reconcile | A bounded search by reference returned HTTP 200 and one match. The summary identified the same order, seller, application, reference, mode, type, currency, total and status. It did not report the country or checkout link. The subsequent GET returned both. |
| [Hosted guest checkout](https://www.mercadopago.com.ar/developers/es/docs/checkout-pro-orders/integration-test/test-purchase-with-card) | The provider's link opened in a private browser separate from the seller session. The form showed the expected total and recognized the published fictional Visa. We left this first cart unsubmitted. Subsequent authenticated reads of the original order still showed `created` with no payments listed. No approval, rejection, delivery or refund was verified. |

On December 13, 2026, we recovered the original order by matching its saved fingerprint against a bounded search. The [`pro_created` readback](verification.md#optional-checkout-readback) passed against that order. It confirmed manual processing, the ARS 2,501.00 subtotal and no reported payment activity. A separate GET matched the title, quantity and unit price. Neither the paid total nor the status detail was reported. The check issued no new order or payment request.

**Negative control for accreditation.** On December 13, 2026, the test payments panel showed no rows. A bounded search and a direct GET independently matched the original two-notebook order by its saved fingerprint and sale details. The order still showed `created` with no payments listed. At [`a0b0698`](https://github.com/yhibo/cobrizo/commit/a0b069878886939ceba272361aaf75a24ecc5f70) and again after [the environment checks](https://github.com/yhibo/cobrizo/commit/85cab09202611ee1beb09cd3bfa0a748433c3b68), separate authenticated reads of that same order passed `pro_created` and failed `pro_accredited` with a receipt mismatch, as expected. The order did not report a paid total. The local check refused to treat this response as proof of accreditation. This negative control required only reads of the original order.

**A late GET still reported `created` and a checkout URL.** The original request omitted `expiration_time`. More than four hours after creation, another GET matched the original creation window, showed no payments and reported no order duration or scheduled start. The [Checkout Pro Orders reference](https://www.mercadopago.com.ar/developers/es/reference/online-payments/checkout-pro/get-order/get) gives a one-hour default for `created` orders in sandbox. We stopped using the link. The read does not establish whether the checkout would still accept payment. The API did not report `expired` on that read.

The [local example](../examples/checkout_pro_orders.rs) sets an explicit one-hour duration and keeps the original cutoff through later reads. Its tests also cover a retained link and a missing duration. The [search regression](../tests/hosted_checkout.rs) covers a direct GET with a link. Use the provider's full URL only within the verified window and reconcile against a saved order ID. Keep checkout links, tokens and buyer details out of logs.

### Cancellation before payment

On December 13, the seller and application were matched again. The notebook order was retrieved by its original ID and reference before a separate [cancellation test](https://www.mercadopago.com.ar/developers/es/reference/online-payments/checkout-pro/cancel-order/post). This second cart contained one pencil case at ARS 2,000.00 and two pencils at ARS 250.50 each.

| Step | Observed result |
|---|---|
| Catalogs and installments | Three GETs returned 200. The identification type catalog included DNI, the payment method catalog included active Visa and a quote for ARS 1,000.00 returned matching plans. No card number, BIN or issuer was supplied. A quote does not demonstrate payment approval. |
| Create and retrieve | POST returned 201 and GET returned 200. Both matched the seller, application, `online` type, `manual` mode, `created` status, Argentine country code, ARS total, reference and both lines. Each returned a hosted HTTPS URL bound to the order. Neither reported a paid total or status detail. Neither listed payments. |
| Recover before cancellation | A search restricted to the time window and reference returned the same order ID. The result omitted country and checkout link from the SDK view. A direct GET confirmed both. |
| Cancel | A fresh GET confirmed the expected cart with no payment activity reported. A single cancellation request with a separate key returned HTTP 200 with the same ID and `canceled`. A GET confirmed cancellation and both lines. A later search and direct reads agreed. |
| Recheck the original | The notebook order still reported `created`, with the original line and no payments listed. Only the second cart was canceled. |

**The canceled order still returned a checkout URL.** A later GET confirmed an HTTPS link bound to that order. We did not open it or compare the complete URLs between responses. The [local regression](../tests/hosted_cancel.rs) deliberately varies a secondary parameter and withholds the link once the order is canceled. Use the current order state to decide whether to offer checkout.

### Guest card approval

**On December 13, 2026, Checkout Pro via Orders showed one Visa credit payment for ARS 3,153.75 in the Argentine test panel.** See the [conflicting environment signal in Payments](#payments-search-environment-conflict) before interpreting this result. Both the order and its only payment reported `processed` with detail `accredited`. This third cart contained one fictional backpack. We used the same order throughout checkout.

| Step | Observed result |
|---|---|
| Create once | A single `POST /v1/orders` returned 201. We requested an online order with manual processing, a one-day duration (`P1D`) and no retry setting. A GET by ID matched the test seller, application, reference, item, price, currency, country and duration. |
| Open as a guest | In a private window signed out of Mercado Pago, we selected the [fictional Visa approval scenario](https://www.mercadopago.com.ar/developers/es/docs/checkout-pro-orders/integration-test/test-purchase-with-card) in one interest-free installment. The first form submission produced an explicit message asking for a test user email. |
| Check before correcting | A bounded order search returned one match. Its ID and a fresh GET matched the saved order, still `created`. The GET omitted the paid total, status detail and transactions. The test payments panel was empty and a separate payment search by reference reported zero results. These observations do not establish an explicit zero paid total or a card decline. |
| Correct the email | The checkout offered another payment method. We returned to the same guest card form and changed only the email to the [published test example](https://www.mercadopago.com.ar/developers/es/reference/test_user/_users_test/post). After checking the original order again, we submitted the corrected form once. Checkout displayed “Pagaste” and “Una cuota”. The seller’s test panel showed one processed credit card payment for the expected amount. |
| Reconcile by ID | Repeated authenticated GETs matched the original sale and one Visa credit payment in one installment. The order’s paid total, payment amount and paid amount each equaled **315,375 centavos**. The [public `pro_accredited` test](verification.md#optional-checkout-readback) passed twice against this same order with fresh seller and order reads. |

**Email validation.** The guest guide permits any valid email. The hosted form rejected an address under `example.org`. The [create-order reference](https://www.mercadopago.com.ar/developers/es/reference/online-payments/checkout-pro/create-order/post) describes `invalid_email_for_sandbox` and the `@testuser.com` domain. The UI did not expose that API error code. This run establishes which example worked here. If submission has an uncertain outcome, reconcile before taking any further action.

**Retry permission and payment attempts.** The [order response](https://www.mercadopago.com.ar/developers/es/reference/online-payments/checkout-pro/get-order/get) reported `config.online.retries.allowed = true` after approval. An initial check flagged the changed configuration. The final read showed `attempt_number = 1` on the only payment and omitted the attempt history. The [regression test](../tests/sandbox/checkout.rs) accepts this combination and rejects conflicting attempt data. The two form submissions yielded one reported payment. A creation key alone cannot protect repeated clicks in hosted checkout.

The order and payment omitted `live_mode`. Test context came from the dedicated application, authenticated Argentine test seller, matching test order and **Pagos de prueba** panel. The Orders check covers the reported state of this sale. It cannot certify the environment across APIs, signed webhook delivery, refund calls or production eligibility.

### Payments search environment conflict

**Unresolved.** In a separate read-only check, [Payments search](https://www.mercadopago.com.ar/developers/es/reference/online-payments/checkout-pro-preferences/search-payments/get) returned one candidate with `live_mode: true`. We stopped before requesting the payment by ID or listing refunds. This check made no writes.

1. The order ID in the **Pagos de prueba** panel matched the saved fingerprint from the original cart. The seller lookup returned HTTP 200, `MLA` and `test_user`. A fresh GET by that order ID again matched the guest cart and its accredited payment. This follow-up relied on the previously verified sale for application identity.
2. A single `GET /v1/payments/search` used the original external reference and a 40-minute creation window, offset zero and limit two. It returned HTTP 200, one result and a total of one. The seller, reference and numeric amount matched. The result showed `approved` and an explicit `live_mode: true`.
3. The environment check stopped there. We did not establish that the numeric Payments ID corresponded to the Orders transaction. Creation date, currency, payment method, approval detail and refund state of that search result remain unconfirmed. The flag alone cannot establish that real funds moved.

Keep the two observations separate. The [Orders reference](https://www.mercadopago.com.ar/developers/es/reference/online-payments/checkout-pro/get-order/get) describes a transaction reference without guaranteeing that it is a Payments ID. Avoid another checkout, capture or refund while the conflict is unresolved. The [local regression](../tests/checkout_flows.rs) preserves the flag for an approved search result and distinguishes it from a missing value.

## Checkout API Orders search

On December 13, 2026, the Argentine **Checkout API** application in **Prueba** returned HTTP 200 for two reads. First, `GET /users/me` matched the expected test seller, country `AR`, site `MLA` and tag `test_user`. Then we [searched Orders](https://www.mercadopago.com.ar/developers/es/reference/online-payments/checkout-api/search-order/get) once with a fresh synthetic reference, `type=online`, a one-minute UTC window in the past, `page=2` and `page_size=1`.

| Decoded field | Value |
|---|---|
| `data` | `[]` |
| `paging.total`, `paging.total_pages` | `"0"` for both |
| `paging.limit`, `paging.offset` | `"1"` for both |

The [local regression](../tests/node_variants.rs) checks the exact query without `offset` or `limit`, preserves all four strings and distinguishes an empty list from omitted or null data. Run `cargo test --locked --test node_variants checkout_api_empty_second_page`.

The external check used a private copy of [`b71f8a2`](https://github.com/yhibo/cobrizo/commit/b71f8a213116b9bb5bb765004de922c3ce7b097f). It added a guard before decoding each successful response. Only an absent or explicitly false top-level `live_mode` could pass. The check did not record which occurred. This extra guard is specific to the test.

The metadata matches this page request. An empty page cannot verify filtering or traversal across populated pages. It cannot resolve a lost write or the [card token environment question](#checkout-environment-diagnostics). We sent no writes, retries or broader queries.

## Checkout API via Orders with Rapipago

On December 13, 2026, a dedicated **Checkout API** application configured for **Orders** used a fictional payer and ARS 2,501.00 in **Prueba**. The SDK checked the expected seller, `MLA` and `test_user` through `GET /users/me`. One [automatic Rapipago order](https://www.mercadopago.com.ar/developers/es/docs/checkout-api-orders/payment-integration/websites/rapipago-pagofacil) requested a three-day voucher.

| Step | Observed result |
|---|---|
| Create | One POST returned 201 and `processing`. The order matched the reference, test application, seller, country, currency and total. |
| Early reads | HTTP 200. The payment already specified `ticket` and `rapipago`. The order still reported `processing`, with neither a ticket link nor a barcode in the payment method. The readback expecting `action_required` correctly failed at this stage. |
| Recovery | A search within the creation window by reference returned the original ID. The search result omitted the country. A direct GET confirmed it. Searches and direct reads agreed on status before and after the transition. |
| Voucher ready | A later GET returned 200. The order and its single payment both showed `action_required` and `waiting_payment`. The payment matched the full amount. The method provided an HTTPS ticket link and a nonempty barcode. Total paid was zero. |
| Independent check | The [read-only test](verification.md#optional-checkout-readback) passed with both `order` and `rapipago` on this same resource. The latter also checked the method and instructions. Neither check opened the link. |

**The voucher was issued and remained unpaid.** An initial 201 can precede the instructions. Save the ID, use bounded reads and stop on a mismatch. Never create another order to wait for a barcode. The [local regression](../tests/checkout_flows.rs) exercises a POST and two GETs without a second write. This result covers neither a cash payment nor a card authorization.

## Checkout API via Orders with Pago Fácil

On December 13, 2026, the **Checkout API** application in **Prueba** used an independent automatic order for ARS 2,632.50 with a three-day (`P3D`) Pago Fácil voucher. The panel and `GET /users/me` identified the expected `MLA` seller with tag `test_user`. Direct reads matched the order ID, test application, seller, reference, country, currency and total.

| Step | Observed result |
|---|---|
| Create and retrieve | POST returned 201 and GET returned 200. Both already included an HTTPS ticket URL and a barcode. The order and sole payment showed `action_required` with detail `waiting_payment`. The order reported zero `total_paid_amount` and no `checkout_url`. The payment did not report `paid_amount`. |
| Check before cancellation | The [read-only test](verification.md#optional-checkout-readback) passed with `pagofacil`. A fresh GET returned 200 and confirmed the unpaid voucher before the write. |
| [Cancel once](https://www.mercadopago.com.ar/developers/es/reference/online-payments/checkout-api/cancel-order/post) | The cancellation returned 200. A subsequent GET returned 200. The order showed `canceled` with detail `canceled`. The **same payment ID** showed `canceled` with detail `canceled_transaction`. The order still reported zero paid. |

**The canceled payment still included a ticket URL and barcode.** Neither was used or compared across responses. Withhold both after cancellation. The [official test procedure](https://www.mercadopago.com.ar/developers/es/docs/checkout-api-orders/integration-test/rapipago-pagofacil) checks for an order waiting for payment. Cash collection was never tested. The [local test](../tests/checkout_flows.rs) varies the instructions across responses and withholds the link after cancellation.

## Manual order in the Checkout API application

On December 13, 2026, the dedicated **Checkout API** application in **Prueba** submitted a separate [manual order](https://www.mercadopago.com.ar/developers/es/reference/online-payments/checkout-api/create-order/post) for ARS 2,501.00 with a fictional payer and `config.location.state_id` set to `AR-B`. The request supplied no items or payments. The test seller matched `GET /users/me`, site `MLA` and tag `test_user`.

One POST returned 201 and three [GETs by ID](https://www.mercadopago.com.ar/developers/es/reference/online-payments/checkout-api/get-order/get) returned 200. They showed a `manual` order in `created` with a `checkout_url`. The reads matched the order ID, application, seller, reference, country, currency and total. The SDK did not report `total_paid_amount`, `status_detail`, the payer or the state ID on retrieval. The last read showed one line with quantity one at the full order price, no payments and an HTTPS Mercado Pago checkout link containing the correct order ID.

The checkout variant remained uncertain. The run stopped without opening the link or writing again. This observation does not identify the order as Checkout Pro or establish how other manual orders behave. The [local test](../tests/checkout_flows.rs) keeps this case separate from adding and processing a manual transaction.

## Checkout API card catalog

On December 14, 2026, we initialized [MercadoPago.js v2](https://www.mercadopago.com.ar/developers/es/docs/checkout-api-orders/payment-integration/websites/cards) with the public key from the dedicated Argentine Checkout API Orders **Prueba** panel. For these [Core Methods](https://github.com/mercadopago/sdk-js/blob/44aebd0f2f118902cd278d463eb0cbe94f3e34f6/docs/core-methods.md) we used only the first eight digits of the [fictional Visa](https://www.mercadopago.com.ar/developers/es/docs/checkout-api-orders/integration-test/cards).

- `getPaymentMethods` returned an active Visa credit method with an issuer. It did not require a separate issuer lookup.
- `getInstallments` returned the same issuer, a single installment for exactly ARS 3,153.75 and multiple-installment options.

This browser check used no card token and created no order. It covers a different interface from the [Rust quote request](#observed-results), which used no BIN. It cannot resolve the Fields environment signal.

## Checkout API card tokenization

On December 13, 2026, we used the public key from the same **Prueba** panel as the Checkout API Orders voucher checks. The seller had matched the expected Argentine test user. A temporary local page loaded [MercadoPago.js](https://www.mercadopago.com.ar/developers/es/docs/checkout-api-orders/payment-integration/websites/cards) and mounted its three secure fields. It used only the fictional Visa credit card and approval scenario from the [Argentine test guide](https://www.mercadopago.com.ar/developers/es/docs/checkout-api-orders/integration-test/cards). The method lookup recognized Visa credit.

**The browser tokenization result reported `live_mode: true`.** Our test required an explicit `false`. We discarded the result in the browser before sending a token to the backend. No card order was submitted. The cause remains unresolved. This test establishes neither a charge nor a card rejection.

Keep the [Fields response](https://github.com/mercadopago/sdk-js/blob/main/docs/fields.md) separate from the [server token API](../src/card_token.rs). The browser check never called Cobrizo's token endpoints. A [local regression](../tests/checkout_flows.rs) verifies that the Rust server model preserves an explicit boolean and treats missing or null mode as unknown. Never infer test mode from an active token, a prefix or the seller tag alone.

### Automatic Visa approval

On December 15, 2026, a separate run in the Argentine **Checkout API Orders** application used the **Prueba** credential pair and the [official Visa credit approval scenario](https://www.mercadopago.com.ar/developers/es/docs/checkout-api-orders/integration-test/cards). Before dispatch, the seller matched the test panel, `AR`, `MLA` and `test_user`. We used the fictional card in MercadoPago.js Fields, a test payer and a fresh reference. The active token matched the test public key and the fictional card. Fields returned `live_mode: true` again. We recorded it separately from the order and payment flags. This controlled test used an independently verified test application and synthetic inputs. The [conservative example](../examples/checkout_mode.rs) still stops on a conflicting browser signal. Do not use this result to authorize a payment in an unknown environment.

| Check | Observation |
|---|---|
| One `POST /v1/orders` | Automatic processing and capture requested for ARS 2,501.00 in one installment. The response supplied a test order ID and one payment ID. We retained both for the checks below. |
| GET of that order | Order and payment both reported `processed/accredited`. The seller, application, reference, country, currency, Visa credit method, installment count and full paid amounts matched. |
| [Independent readback](verification.md#optional-checkout-readback) | `api_card_accredited` passed against both original IDs. Neither the order nor its payment reported an explicit live signal. This reader rejects a conflicting mode on either resource. |
| **Pagos de prueba** | A processed credit card row matched the time and numeric amount. The panel rendered `R$` while the API returned `ARG` and `ARS`. We checked the currency against the order. We did not match this row by ID. |

This confirms one test approval through Orders. It cannot establish settlement, explain the browser flag or verify a separate Payments API resource. The [offline example](../examples/checkout_api.rs) demonstrates the order and payment checks with synthetic data. Its fixture supplies an explicit capture mode and no line items. The example never loads Fields or contacts Mercado Pago. The external reader also verifies the seller with a separate API call.

### Visa issuer decline after HTTP 402

A new Argentine Checkout API Orders test on December 15, 2026 used the [fictional Visa credit card](https://www.mercadopago.com.ar/developers/es/docs/checkout-api-orders/integration-test/cards) with the general decline scenario (`OTHE`), a different reference and a fresh idempotency key. The payer, application, amount and card checks followed the [approval procedure](#automatic-visa-approval). Fields again reported `live_mode: true` for the token.

1. The only `POST /v1/orders` returned HTTP 402. Cobrizo reported `Failure::Payment`. [An order can exist after HTTP 402](https://www.mercadopago.com.ar/developers/es/reference/online-payments/checkout-api/create-order/post). The SDK error did not expose an order ID.
2. The first search could not establish a unique match. After a five-second wait, a second search with the same reference and an updated time window returned one matching order. This does not establish why the first check failed or how long indexing normally takes.
3. Two GETs matched the same order and payment IDs, reference, application, seller and ARS 2,501.00 amount. The order reported `failed/failed` with an explicit zero paid total. The sole Visa payment reported `failed/rejected_by_issuer` in one installment. Neither read showed a positive paid or confirmed amount.

A private test program performed both GETs. The IDs came from reconciliation after the failed request. No second POST was made. Other `OTHE` runs could yield a different reason. The [offline example](../examples/checkout_api.rs) uses an empty first result to demonstrate how to recover. The [optional reader](verification.md#optional-checkout-readback) checks an already identified pair by GET. We tested its `api_card_declined` branch with synthetic receipts only.

### Manual Visa capture and a failed partial refund

On December 16, 2026, we compared the **Prueba** application number with the dedicated test credentials and matched the seller to the Argentine test account. `GET /users/me` confirmed `test_user`, `AR` and `MLA`. [Fields](https://www.mercadopago.com.ar/developers/es/docs/checkout-api-orders/integration-test/cards) returned `live_mode: true` for the fictional Visa credit token in the approval scenario. We used one installment, a fresh sale reference and distinct persisted keys for creation, capture and refund. Each POST ran once.

| Operation | Provider evidence |
| --- | --- |
| [Reserve](https://www.mercadopago.com.ar/developers/es/docs/checkout-api-orders/payment-management/reserve-capture-cancel) ARS 2,501.00 | Creation returned HTTP 201. The order used automatic processing with manual capture. Two GETs showed `action_required/waiting_capture` for both the order and payment. The order reported zero paid. The payment omitted paid, confirmed and refunded amounts. |
| Capture the full amount | HTTP 200. The short response in the test log included the original payment ID and accreditation but omitted the seller, order type and paid total. Two GETs confirmed `processed/accredited` and ARS 2,501.00 paid on both records. The payment omitted `confirmed_amount` and `refunded_amount`. |
| [Request a partial refund](https://www.mercadopago.com.ar/developers/es/reference/online-payments/checkout-api/refund-order/post) of ARS 501.00 | The test log confirmed one transaction with the captured payment ID and the requested amount. HTTP 422 returned `unprocessable_entity` without a specific cause. A GET found one `failed` refund linked to that transaction for the expected amount. The order and payment still reported `processed/accredited` with the gross paid amounts. |

The authenticated reads matched the order, payment, reference, seller, application, card terms and ARS currency. Neither resource reported an explicit live signal. This verifies a **manual capture** and a **rejected refund attempt**. We could not establish why the processor rejected the refund. Do not infer a refunded balance or permission to retry from the HTTP status or an omitted amount.

Reproduce the decision locally with the [Checkout API example](flows.md#manual-capture-and-partial-refunds). A later GET and the [independent reader](verification.md#optional-checkout-readback) in `api_card_refund_failed` mode confirmed one matching failed attempt and the same gross amounts. This reader sends no writes.

### Signed order webhook and automatic capture

On December 16, 2026, we checked two deliveries in the Argentine **Checkout API Orders** application. We selected **Order (Mercado Pago)** in **Prueba** and used an isolated HTTPS receiver. We verified the test application and seller independently, including `test_user`, `AR` and `MLA` from `GET /users/me`.

| Source | What we verified |
| --- | --- |
| Dashboard simulator | We supplied a synthetic resource ID. The receiver verified the [v1 signature](notifications.md#checkout-api-order-events) and matched the ID. The dashboard reported success. |
| A new Visa test order | The receiver verified a second delivery with action `order.processed` and product `online`. The test delivery history showed HTTP 200 at the expected destination. Its order ID matched the order in the test API log and our authenticated reads. |

For each delivery, Cobrizo verified the manifest with the test signing key and a five-minute tolerance. Changing the last character of the query ID locally produced `SignatureMismatch` with the same headers. The parsed body ID matched the signed ID. Both bodies reported `live_mode: false` and omitted a top-level notification ID. **Only the manifest is signed.** The receiver had the earlier manual order on file, so it left the new event unmatched. We correlated the records separately. Neither delivery triggered fulfillment.

#### Partial refund after automatic capture

We repeated the [approval scenario](#automatic-visa-approval) with a new reference, test payer, card token and separate keys for creation and refund. Fields again reported `live_mode: true`. We requested automatic processing and automatic capture, with one Visa installment of ARS 2,501.00.

1. Creation returned HTTP 201. Two authenticated reads confirmed the order and its payment as `processed/accredited` for the full amount. We checked the IDs, seller, application, reference, country, currency and card terms.
2. We sent one partial refund request for ARS 501.00 against that payment. The test log showed HTTP 422 and `unprocessable_entity` without a specific cause.
3. A new GET showed one `failed` refund for ARS 501.00 linked to that payment. Both records still showed `processed/accredited` and the original gross paid amounts. The payment omitted `confirmed_amount` and `refunded_amount`. We did not retry.

A later GET explicitly reported `capture_mode: automatic`. The [independent reader](verification.md#optional-checkout-readback) passed in `api_card_auto_refund_failed` mode against the original order and payment IDs. It confirmed the failed refund attempt and the gross paid amounts.

The failure occurred with both capture modes. These results establish neither the cause nor a successful partial refund. The signed event covered order processing. Delivery of a refund event, QR events and Point events remains unverified.

See the [HTTP 422 investigation](refund-422.md) for the local timing evidence, reports from other integrations, available balance requirements and a way to test the timing hypothesis.

## Checkout environment diagnostics

**Can `live_mode: true` appear during a test?** We observed it during several Argentine tests. The cause is unconfirmed. A flag alone cannot establish that money moved or that a credential is safe to use. Verify the application and test seller independently.

| Source | What we could establish in December 2026 | Where we stopped |
|---|---|---|
| [Preferences search](#checkout-pro-via-preferences) | One result for the exact preference reported `true` before checkout. We did not record the mode on the original direct GET. | No redirect or buyer payment in that December 13 run. |
| [Checkout API Fields](#checkout-api-card-tokenization) | Two browser results reported `true`. The first check stopped before comparing keys. The second verified exact key equality. | Both results discarded in the browser on December 13. No token sent to our backend or card order created in those attempts. |
| [Payments search after Checkout Pro via Orders](#payments-search-environment-conflict) | On December 13, one candidate reported `true` after a guest Visa approval in **Pagos de prueba**. Its identity remains unconfirmed. | No direct lookup of that candidate. |
| [Payments search after Checkout Pro via Preferences](#registered-buyer-approval) | On December 16, a captured payment reported `true`. Both IDs linked it to the paid Merchant Order with `is_test: true`. | No direct payment or Merchant Order GET by ID. |

**What the key check rules out.** In a new local page, we initialized MercadoPago.js v2 once with the public key from **Prueba** for the dedicated Checkout API Orders application. The local listener had already shut down when we used the official fictional Visa scenario. In the same [Fields response](https://github.com/mercadopago/sdk-js/blob/main/docs/fields.md), `public_key` exactly matched the selected key and `live_mode` was the boolean `true`. That rules out a different returned key in this attempt. Rust never handled the token. Discarding a result locally makes no claim about provider-side revocation.

**What the panel adds.** We checked the product and **Prueba** selector independently for Checkout Pro Orders and Checkout API Orders. One existing HTTP 201 creation log in each panel showed an Argentine ARS order with a test-format ID. Neither creation response displayed in those two test panels included `live_mode`. These logs do not identify the Payments candidate or establish the mode of a separate preference or token.

**Why the prefix cannot decide it.** Mercado Pago [changed test credentials in 2025](https://www.mercadopago.com.ar/developers/es/news/2025/11/19/Streamlined-integration-testing-with-automatic-credentials). The [Checkout Pro test seller guide](https://www.mercadopago.com.ar/developers/es/docs/checkout-pro-preferences/test-accounts) and [Checkout API Orders credential guide](https://www.mercadopago.com.ar/developers/es/docs/checkout-api-orders/resources/credentials) allow an `APP_USR` access token in **Prueba**. A possible explanation is that seller isolation and the mode flag describe different things. The [Preferences search reference](https://www.mercadopago.com.ar/developers/es/reference/online-payments/checkout-pro-preferences/search-preferences/get) describes the flag in terms of payments and chargebacks. It does not explain an unpaid preference. The Fields response type lists the flag without documenting a test-seller exception.

**What the credential type can explain.** [Creating a Checkout Pro Preferences application](https://www.mercadopago.com.ar/developers/es/docs/checkout-pro-preferences/create-application) explicitly says its test credentials cannot process real payments. The [Checkout API Orders reference](https://www.mercadopago.com.ar/developers/es/reference/online-payments/checkout-api/create-order/post) describes sandbox testing with production-style credentials belonging to a test user under HTTP 401 `invalid_credentials`. This is documentation for Orders. It helps explain how a test seller can use the same credential format as a live seller. It does not document the mode flag on either an unpaid preference or a Fields token. Use only the dedicated application's **Prueba** panel. Never substitute a real seller's production credentials.

**Where the descriptions differ.** The [Go search model](https://github.com/mercadopago/sdk-go/blob/a6faa108d825a51cbf18c7bfef6350cbc32d92fb/pkg/preference/search_response.go#L63-L64) describes the environment of the preference. The [Node search type](https://github.com/mercadopago/sdk-nodejs/blob/5215c03d77573ca6ae746ced6a3faab48ad299a3/src/clients/preference/search/types.ts#L68-L69) relates it to the access token used at creation. This could explain a signal before checkout. Neither establishes how the service classifies an automatic test seller. The [Go server token](https://github.com/mercadopago/sdk-go/blob/a6faa108d825a51cbf18c7bfef6350cbc32d92fb/pkg/cardtoken/response.go#L37-L38) is a different response from browser Fields. The [offline comparison](go-differential.md#checkout-mode-decoding) covers both server models.

**Independent reports.** A [Mexican Checkout Pro integrator](https://github.com/mercadopago/sdk-nodejs/issues/419) and a [Brazilian integration](https://github.com/Bunzina/bunzina-billing/issues/4) reported a payment marked `true` while testing. They concern payment and refund behavior. Neither proves how Argentina classifies a browser token or an unpaid preference.

**Test scope.** Check the exact product and **Prueba** selector before using the matching key pair. The [Checkout API Orders application guide](https://www.mercadopago.com.ar/developers/es/docs/checkout-api-orders/create-application) and [Preferences application guide](https://www.mercadopago.com.ar/developers/es/docs/checkout-pro-preferences/create-application) distinguish these test credentials from the merchant's production credentials. Use a separate test buyer or the product's documented fictional payer and test cards only. An application mismatch, missing test seller, unknown instrument or unverified key provenance must stop the run. Check receipts in the test panel. Keep Fields, preference, order and payment observations separate. The [identity reader](verification.md#preference-identity-only) and [card order reader](verification.md#optional-checkout-readback) can check different assertions without converting a flag or treating a token as a payment. Keep the original reference private. Avoid retries, production credentials, alternate URLs or custom headers to force a different result. The [direct redirect contract](https://www.mercadopago.com.ar/developers/es/reference/online-payments/checkout-pro-preferences/get-preference/get) still specifies `init_point` for testing.

Run the [offline replay](../examples/checkout_mode.rs) with `cargo run --locked --example checkout_mode`. It uses synthetic data and keeps the first conflict for each sale even after a later response omits the flag. Payments search in this example applies only after a reported payment. Identity checks, durable storage and the decision to fulfill a sale remain the caller's responsibility.

## Checkout Pro via Preferences

On December 13, 2026, a separate **Checkout Pro** application used the **Preferences** API with credentials from the test panel. The seller ID matched the panel, site `MLA` and tag `test_user`. The [test account guide](https://www.mercadopago.com.ar/developers/es/docs/checkout-pro-preferences/test-accounts) describes the seller associated with the application.

- One [creation](https://www.mercadopago.com.ar/developers/es/reference/online-payments/checkout-pro-preferences/create-preference/post) returned HTTP 201. Direct GETs returned 200. The test application, seller, reference, item ID, quantity of two and ARS 1,250.50 unit price matched. Each checked `init_point` was an HTTPS Mercado Pago URL with a single `pref_id` matching the returned preference.
- [Search by reference](https://www.mercadopago.com.ar/developers/es/reference/online-payments/checkout-pro-preferences/search-preferences/get) returned HTTP 200 with one matching preference. Its ID, application, seller, reference and site matched, **but the result reported `live_mode: true`**.
- The [sandbox readback](../tests/sandbox/checkout.rs) rejected the result. We kept the checkout link closed and did not submit a payment or repeat the POST. The reason for the conflicting environment signals is unresolved. A successful read of the cart cannot certify test mode or buyer approval.

**Follow-up on December 13.** This application's test credential panel identified the same seller as two read-only `GET /users/me` checks. Both returned HTTP 200 with `test_user`, country `AR` and site `MLA`. The first check assumed registration during the original checkout window. The second established that the registration predated this SDK project. Registration dates describe users. They cannot date a preference. The **Vendedor** filter showed the same ID as the only visible Argentine seller in the test account lists reached from both QR and Preferences. This does not establish that the applications use the same credentials.

The [Orders logs](https://www.mercadopago.com.ar/developers/es/docs/your-integrations/application-details) were unavailable in this Preferences view. We had discarded the exact ID and reference after the original check. A site filter and a limit of one could select an unrelated preference. We stopped after identity verification. No new preference search, direct preference lookup or write was made, and the original raw response cannot be replayed. For an integration, retain the original ID and exact reference privately with the sale.

**New preference on December 15, 2026.** We verified the application in **Prueba** and checked the Argentine test seller before one POST (HTTP 201). A direct GET (HTTP 200) matched the returned ID, application, seller, reference, two units at ARS 1,250.50 and the checkout URL's preference ID. The [independent identity check](verification.md#preference-identity-only) passed for the same ARS 2,501.00 cart. It recorded `GET live_mode=None` and `search live_mode=Some(true)` for the unique match. The GET omitted the field. The [decoder test](../tests/sandbox/checkout.rs) rejects explicit null on that receipt. Omission does not mean `false`. We did not open checkout or submit a payment.

When reproducing the check, verify the product and credentials independently. Use [`single_result()`](migration.md#preference-response-fields) and compare the returned ID, application, seller, site and reference. The strict mode test requires `live_mode: false` in search. The identity-only test records both observations independently. Do not switch to a different URL, credential or buyer to work around conflicting evidence.

### Hosted checkout from a preference

In a separate run on December 15, 2026, we checked **Prueba** for Checkout Pro via Preferences and matched the Argentine test seller with the account listed for that credential. The test account panel showed a distinct Argentine buyer. We saved a fresh reference before sending one POST for two notebooks at ARS 1,250.50 each.

1. The API returned HTTP 201. A direct GET matched the application, seller, preference ID, item, quantity, amount and reference. The first independent check did not confirm identity. We did not capture the reason. We resumed by reading the saved ID and reference, without a second POST.
2. The [identity reader](verification.md#preference-identity-only) then confirmed one exact match. GET omitted `live_mode` and search returned `true`. A [Merchant Orders search](#merchant-orders-search) scoped to that preference, application, site and reference reported a total of zero **before opening checkout**.
3. We verified the same preference and HTTPS destination again, then opened the returned [`init_point`](https://www.mercadopago.com.ar/developers/es/reference/online-payments/checkout-pro-preferences/get-preference/get) in a private browser window. Mercado Pago offered account login, card and cash options. The login form reported an empty field after entry. We could not confirm the buyer session and did not submit a payment.
4. The selector displayed **Productos** and ARS 2,501. It did not list the notebook title on that screen. The cash option showed Rapipago and Pago Fácil. We did not issue a voucher. The card form recognized the test Visa and retained the `APRO` test data. We stopped before submitting the card.
5. We repeated the seller lookup, preference GET, preference search and Merchant Orders search after opening checkout and again after inspecting the payment forms. All four returned HTTP 200 in both rounds. The cart still matched. The scoped Merchant Orders total remained zero.

**December 16, 2026.** In the same test application, GET and search by reference again matched the December 15 cart. GET still supplied no boolean for `live_mode`, while search reported `true`. The scoped Merchant Orders search again reported zero matches.

We inspected the hosted form in an isolated test account after independently checking the seller, buyer, application and cart. This browser observation does not resolve the mode discrepancy. For integrations, follow the [environment check](troubleshooting.md) before opening a checkout link.

In Chrome Incognito, the sign-in form rejected the Argentine test buyer's numeric user ID and accepted the full username. Entering the password opened the buyer's home page. We checked the original preference and redirect again and opened the same cart in the signed-in window. Checkout recognized the test buyer and initially selected wallet funds. We chose **Nueva tarjeta** instead. The form recognized the test Visa and the `APRO` cardholder name. A subsequent lookup still reported zero Merchant Orders.

**Buyer verification after submission.** The review screen showed the newly entered test Visa and one interest-free installment of ARS 2,501.00. Both the product subtotal and the total due matched the original cart. We submitted the simulation once. Mercado Pago requested email verification of the test buyer. With verification still pending, we verified the seller, retrieved the preference by ID and repeated the preference and Merchant Orders searches. All four requests returned HTTP 200. The cart matched and the Merchant Orders search still reported zero results. We stopped at that prompt. These initial reads established neither approval nor rejection.

The [test accounts guide](https://www.mercadopago.com.ar/developers/es/docs/checkout-pro-preferences/test-accounts) describes email verification at sign-in. We have not confirmed whether the same method works after submission. Keep verification codes in the provider interface. Reconcile the existing reference before any retry. The [registered buyer example](../examples/merchant_orders.rs) checks buyer identity on synthetic receipts.

### Registered buyer approval

On December 16, 2026, we resumed the same Argentine test cart. Immediately beforehand, seven read-only requests returned HTTP 200. The original cart still matched and the order and payment searches were empty. This time the signed-in buyer saw accreditation for one interest-free test Visa installment of ARS 2,501.00 without another email prompt. We kept the original preference and stopped all payment attempts.

The first Merchant Orders search after accreditation still returned zero matches with the application, site, reference and preference filters combined. A follow-up using the preference ID alone prompted a separate read-only check. We do not know why the first search missed the order.

| Check | Result of the five subsequent HTTP 200 responses |
|---|---|
| Seller lookup and preference GET and search | The Argentine test seller, original application, preference, cart and sale reference matched. GET omitted `live_mode`. Search reported `true`. |
| Merchant Orders by `preference_id` | One `closed` order with `order_status: paid` and `is_test: true`. The expected buyer, seller, items, reference and amounts matched. The decoded row had no application ID. |
| Payments by `external_reference` | One captured Visa payment in one installment, `approved/accredited` with `live_mode: true`. The buyer, seller, totals and ARS currency matched. Both searches reported zero refunded and linked the same order and payment IDs in both directions. |

The buyer receipt and searches corroborate the test purchase. The private check stopped because the order search did not confirm the application ID. The developer panel required identity verification again before a follow-up could run. We did not compare the operation number on the buyer receipt with the payment ID in the API. Direct GETs of the Merchant Order and payment and webhook delivery remain unverified.

Separately, the [optional reader](verification.md#optional-checkout-readback) in `payment` mode requires an explicit test-mode payment. The [offline regression](../tests/hosted_checkout.rs) preserves both flags, checks the links and holds fulfillment when the application is missing. An empty filtered search is never a reason to repeat a charge.

### Catalog and empty searches in the Preferences application

On December 16, 2026, we ran [two catalog checks](../tests/sandbox/catalog.rs) in the same Argentine test application. These read-only checks used no card data and did not create a preference or a payment.

- `isolated_credit_offer_readback` passed. It matched the test seller, found DNI and an active Visa credit entry, and verified one credit quote with both a single payment of ARS 1,000.00 and an eligible multi-installment plan.
- `isolated_catalog_readback` reported `payment type absent or different from credit card` before requesting a quote. This check requires **every** Visa entry to report `credit_card`. The result does not distinguish an absent type from another type.

For both searches we used one new synthetic reference unrelated to the December 15 cart, with `limit=2` and `offset=0`. Both returned HTTP 200.

| Search | Additional filter | Empty result |
|---|---|---|
| Preferences | Site `MLA` | `elements: []`, top-level `total: 0`, no decoded `paging` object |
| Payments | Five-minute `date_created` window | `results: []`, `paging.total: 0` |

## Merchant Orders search

On December 14, 2026, the **Checkout Pro via Preferences** test application ran a separate [Merchant Orders search](https://www.mercadopago.com.ar/developers/es/reference/online-payments/checkout-pro-preferences/merchant-orders/search-merchant-order/get). We checked the application in **Prueba** and matched the Argentine seller, site `MLA` and tag `test_user` through `GET /users/me`. We used a new random reference, the test application ID, site, a one-minute creation window, `limit=1` and `offset=0`.

The first HTTP 200 response contained `elements: null`. The initial check expected an array and stopped at that field. It recorded neither the total nor the next offset. Cobrizo now [preserves the distinction](migration.md#merchant-order-search-results) between a null value, an empty array and a missing key.

A second, independent lookup used a different random reference after the [decoder fix](../tests/checkout_compat.rs). The seller check and search both returned HTTP 200. The service supplied `elements: null`, `total: 0` and `next_offset: 0` together. Cobrizo decoded them as `None`, `Some(0)` and `Some(0)`, respectively. The total explicitly reported zero matches for this query. A null list alone cannot establish the match count.

Neither lookup used the earlier preference, opened a checkout or initiated a payment. This evidence cannot establish that each filter worked individually or resolve the earlier environment discrepancy.

## Customers search by email

On December 14, 2026, the Argentine **Checkout API via Orders** test application ran one [customer search](https://www.mercadopago.com.ar/developers/es/reference/online-payments/checkout-api/customers/search-customer/get). We checked the **Prueba** panel first. `GET /users/me` returned HTTP 200 with the expected seller, site `MLA`, country `AR` and tag `test_user`.

We looked up a new, randomly generated address under `example.invalid` with `limit=1` and `offset=0`. The SDK decoded HTTP 200, an explicit empty `results` array and `paging` with total 0, limit 1 and offset 0. This confirms the empty page shape. It cannot establish how the service filters existing records or handles subsequent pages. The [local tests](../tests/recurring_flows.rs) also cover encoding and the default page size.

### Customer creation in test mode

For a separate [create request](https://www.mercadopago.com.ar/developers/es/reference/online-payments/checkout-api/customers/create-customer/post), we used the [documented test payer format](https://www.mercadopago.com.ar/developers/es/docs/checkout-api-orders/payment-management/improve-payment-approval/saved-cards) and a unique description. We rechecked the seller and searched for the exact address first. Both reads returned HTTP 200. The search found zero records.

A single `POST /v1/customers` returned HTTP 201. Cobrizo decoded a customer ID, the expected email and description, and explicit `live_mode: false`. A separate check of optional profile data failed. The diagnostic did not isolate the field. For example, the guide shows an address object with null fields, which that check would have rejected. We cannot infer the cause from the status alone.

We left this synthetic record untouched. The first run retained neither the address nor the customer ID, so cleanup could not safely target this record. We did not repeat its create request or search other profiles.

### Matching a customer by email and ID

A second scenario used a distinct synthetic email, a test name and a unique description to check a profile with no saved cards. We revalidated the seller. The exact email search returned HTTP 200 with no results. A single create request returned HTTP 201 with the expected fields, an ID and `live_mode: false`. The response also included a positive `user_id`. Subsequent checks were read-only.

| Check | Result |
|---|---|
| Exact email, offset 0 and limit 1 | HTTP 200. One result, total 1. Its ID matched the private digest computed at creation. An initial check stopped on optional metadata. A second exact lookup verified the profile independently of the metadata value. |
| [GET by customer ID](https://www.mercadopago.com.ar/developers/es/reference/online-payments/checkout-api/customers/get-customer/get) | HTTP 200. The ID, name, email, description and explicit `live_mode: false` matched the second creation and the search result. |
| Both read responses | The profile contained `cards: []`, an address object without populated fields and a metadata object with a single `source_sync` string. Neither response supplied a top-level `user_id`, `merchant_id` or `client_id`. |

The [Go model](https://github.com/mercadopago/sdk-go/blob/a6faa108d825a51cbf18c7bfef6350cbc32d92fb/pkg/customer/response.go#L39-L46) distinguishes the linked user, the merchant and the application. A positive linked ID also appears in a [synthetic test-mode response](https://github.com/mercadopago/sdk-go/blob/a6faa108d825a51cbf18c7bfef6350cbc32d92fb/resources/mocks/customer/create_response.json). We could verify the customer record but could not independently verify the linked user. Neither profile was updated or deleted. We did not query the linked account, call the saved cards endpoint or make a payment. The [local profile sequence](../tests/recurring_flows.rs) covers those customer updates, card listing and removal of the synthetic profile.

## Products without external results

The [workflow matrix](flows.md) and [operation inventory](coverage.md) describe local evidence for methods outside the checks above. Beyond the [Payments search](#payments-search-environment-conflict), direct payment operations, subscriptions, physical Point terminals, OAuth, updates to customer records, saved cards, disputes and partner flows require their own test prerequisites. Never substitute a live credential, a personal payment instrument or a production notification setting.
