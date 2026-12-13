# Mercado Pago Argentina · QR, Checkout Pro and Checkout API results

[QR](#observed-results) · [Checkout Pro via Orders](#checkout-pro-via-orders) · [Preferences](#checkout-pro-via-preferences) · [Rapipago](#checkout-api-via-orders-with-rapipago) · [Private readback](verification.md#optional-sandbox-readback) · [API coverage](coverage.md)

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

The temporary setup used to check updates and removal was separate from the register used for QR orders. The register supplied the reusable QR. Dynamic and hybrid creation also returned an order-specific payload. Static creation omitted that payload. Only the server-side lifecycle was confirmed. Buyer approval, rejection, notification delivery and refunds require separate evidence.

## Observed exceptions

- The branch API rejected two location variants with HTTP 400. The accepted test case used the accented locality name and the corresponding jurisdiction. Preserve accents and use the correct locality and coordinates. The test does not establish a general rule for address normalization.
- An immediate store update returned HTTP 423. The SDK reported a lock and made no automatic retry. A later read confirmed the original name. A replacement request containing name, location and the unchanged external ID returned HTTP 400. A name-only update succeeded. The rejection did not isolate a single field. Use a minimal update and reconcile before another write.
- A successful update was followed by a search that did not yet match the expected state. A later search and direct read agreed. Do not retry a mutation solely because the first search result differs.
- The [store search reference](https://www.mercadopago.com.ar/developers/es/reference/in-person-payments/qr-code/stores/search-store/get) documents `store_not_found`. The SDK preserves HTTP 404 as an error. Never convert every 404 to an empty result or assume a previous create failed.

## Reproduce safely

Run the six-request [loopback regression](../tests/qr_lifecycle.rs), conflict case and expired cart recovery without credentials.

```sh
cargo test --locked --test qr_lifecycle
cargo test --locked --features sandbox --test sandbox
```

External writes were performed in a separately controlled test run. The repository contains no automatic external writer. For an authorized repetition follow the [official setup](https://www.mercadopago.com.ar/developers/es/docs/qr-code/create-store-and-pos) and [test procedure](https://www.mercadopago.com.ar/developers/es/docs/qr-code/test-integration/test-purchase).

1. Obtain the application and seller identifiers independently from the **Prueba** credential details for the dedicated Argentine QR application. Keep credentials out of Cargo, command arguments, logs and CI. Check the seller identity, site and test tag before creating anything. Stop on any ambiguity.
2. Use an exclusive test store and register. Compare owner, provider ID, external ID and store. Choose a fresh nonpersonal reference, one test item, an explicit short expiry and distinct create and cancellation keys. Keep the exact intent and keys in protected application state.
3. Create the dynamic order. Retrieve it by its returned ID and verify seller, test application, QR type, reference, register, mode, `ARG`, `ARS`, exact total and a single matching payment. Check for the dynamic payload without logging it.
4. For the replay check only, repeat the same successful create with identical bytes and key. Compare both IDs. Read the original order again. Do not perform this experiment after a timeout or unknown result.
5. Cancel only an independently matched test order still in `created` with its payment open. Use the cancellation key and retrieve the order again to check both states. If an assertion fails, reconcile the known order first. Never cancel an unrelated order. Use separate intents for static and hybrid runs.
6. Check recovery by searching only the expected reference within a narrow [RFC 3339 date range](https://www.mercadopago.com.ar/developers/es/reference/online-payments/checkout-api/search-order/get). Verify the full identity again before acting. Run the [private readback](verification.md#optional-sandbox-readback) while the register still exists. Remove only temporary fixtures whose ownership and lack of outstanding orders are established.

For an [expiry check](https://www.mercadopago.com.ar/developers/es/reference/in-person-payments/qr-code/orders/get-order/get), use a separate unpaid dynamic order with a short lifetime. After the deadline, search within the creation window and read the order again. Match the original cart and identifiers. Check the order and its payment independently. Elapsed time alone cannot prove either state.

Use a separate order and a different Argentine test buyer for a mobile purchase. A successful scan alone cannot establish a payment. Verify the payment, any refunds and [notifications](notifications.md) independently. Point event simulation only applies to Point orders.

## Checkout Pro via Orders

On December 12–13, 2026 (Argentina), a separate **Checkout Pro** application configured for **Orders** was checked in **Prueba**. The Rust client verified the expected seller, `MLA` and `test_user` before the requests. Two independent test carts used different references and keys. Both totaled ARS 2,501.00. The first contained two fictional notebooks at ARS 1,250.50 each.

### Guest card form

| Step | Observed result |
|---|---|
| [Create](https://www.mercadopago.com.ar/developers/es/docs/checkout-pro-orders/create-order) | One `POST /v1/orders` returned HTTP 201. The test order ID, seller, application, reference, online type, Argentine country code, ARS currency and total of ARS 2,501.00 matched. A combined check of status, processing mode, link and explicit zero paid failed. The failing field was not isolated on that response. The original ID was retained and creation was never repeated. |
| Retrieve by ID | Repeated GETs returned HTTP 200. The same order was `online`, `manual` and `created`. The title, quantity and unit price matched. The HTTPS checkout link included the order ID and another parameter. No payments were listed. The SDK reported neither `total_paid_amount` nor `status_detail`. The [opt-in checkout readback](verification.md#optional-checkout-readback) passed twice in separate runs. |
| Search and reconcile | A bounded search by reference returned HTTP 200 and one match. The summary identified the same order, seller, application, reference, mode, type, currency, total and status. It did not report the country or checkout link. The subsequent GET returned both. |
| [Hosted guest checkout](https://www.mercadopago.com.ar/developers/es/docs/checkout-pro-orders/integration-test/test-purchase-with-card) | The provider's link opened in a private browser separate from the seller session. It showed the payment options and then the guest card form. The form was not submitted. The last server read still showed `created` with no payments listed. No approval, rejection, delivery or refund was verified. |

The [local example](../examples/checkout_pro_orders.rs) distinguishes an unreported paid total from an explicit zero. It exercises a GET without a link. The [search regression](../tests/hosted_checkout.rs) also covers a direct GET with a link. Use the provider's full URL and reconcile against a saved order ID. Keep checkout links, tokens and buyer details out of logs.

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

## Checkout Pro via Preferences

On December 13, 2026, a separate **Checkout Pro** application used the **Preferences** API with credentials from the test panel. The seller ID matched the panel, site `MLA` and tag `test_user`. The [test account guide](https://www.mercadopago.com.ar/developers/es/docs/checkout-pro-preferences/test-accounts) describes the seller associated with the application.

- One [creation](https://www.mercadopago.com.ar/developers/es/reference/online-payments/checkout-pro-preferences/create-preference/post) returned HTTP 201. Direct GETs returned 200. The test application, seller, reference, item ID, quantity of two and ARS 1,250.50 unit price matched. Each checked `init_point` was an HTTPS Mercado Pago URL with a single `pref_id` matching the returned preference.
- [Search by reference](https://www.mercadopago.com.ar/developers/es/reference/online-payments/checkout-pro-preferences/search-preferences/get) returned HTTP 200 with one matching preference. Its ID, application, seller, reference and site matched, **but the result reported `live_mode: true`**.
- The [sandbox readback](../tests/sandbox/checkout.rs) rejected the result. We kept the checkout link closed and did not submit a payment or repeat the POST. The reason for the conflicting environment signals is unresolved. A successful read of the cart cannot certify test mode or buyer approval.

When reproducing the check, verify the product and credentials independently. Stop if search fails to confirm `live_mode: false`. Do not switch to a different URL, credential or buyer to work around conflicting evidence.

## Products without external results

The [workflow matrix](flows.md) and [operation inventory](coverage.md) describe local evidence for methods outside the checks above. Direct Payments, subscriptions, Point, OAuth, customer records, disputes and partner flows require their own test prerequisites. Never substitute a live credential, a personal payment instrument or a production notification setting.
