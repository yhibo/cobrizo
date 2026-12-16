**English** · [Español](checkout-pro.es.md) · [README](../README.md) · [README en español](../README.es.md)

# Mercado Pago Checkout Pro in Rust with Preferences and Orders

Check which API is selected in the [integration details](https://www.mercadopago.com.ar/developers/es/docs/your-integrations/application-details) of your Argentine application. Choose one flow per sale and save the ID Mercado Pago returns. **Opening checkout and confirming payment are separate steps.**

| Selected API | Server call | How to open checkout |
|---|---|---|
| [Preferences](https://www.mercadopago.com.ar/developers/en/reference/online-payments/checkout-pro-preferences/create-preference/post) | `client.preference().create(&request, &key).await?` | Pass the preference ID to Wallet or redirect using `init_point`. |
| [Orders](https://www.mercadopago.com.ar/developers/es/docs/checkout-pro-orders/create-order) | `client.order().create(&request, &key).await?` | Use the `checkout_url` returned at creation. |

For direct redirects with Preferences, [Mercado Pago specifies `init_point` even for tests](https://www.mercadopago.com.ar/developers/es/reference/online-payments/checkout-pro-preferences/get-preference/get). Cobrizo preserves `sandbox_init_point` for compatibility. If the expected link is missing, keep the ID, stop the redirect and reconcile the operation. Avoid reconstructing a link, logging it or repeating the create request.

The [identity check](verification.md#preference-identity-only) compares the preference with its search result even when `live_mode` is `true`. It records the flags separately. A match only identifies the cart. Verify the application, test credential source and seller independently before proceeding.

Run `cargo run --locked --example checkout_mode` to [replay three observations locally](argentina-tests.md#checkout-environment-diagnostics). A test access token can start with `APP_USR`. Keep the original sale on hold even if a later response omits the flag. Save the preference ID and reference privately with the sale. The seller registration date cannot identify the application or date the preference.

## Try Preferences locally

From the repository root, with the [build requirements](../README.md) installed, run the [complete Rust example](../examples/checkout_pro.rs).

```sh
cargo run --locked --example checkout_pro
```

Expected output is `Verified a local Checkout Pro preference in ARS.`

The example checks the JSON for two notebooks at ARS 1,250.50 each. It sends a POST and a GET to a [local HTTP simulator](../examples/support/server.rs) and compares the ID, sale reference and items. It needs no account or credentials. It never contacts Mercado Pago or tests a buyer payment.

### Reconcile a registered buyer

Run `cargo run --locked --example merchant_orders` for a separate [local sale](../examples/merchant_orders.rs). The merchant already knows the registered buyer's Mercado Pago ID.

1. Before payment, search by preference ID, application, site and sale reference. To report zero matches, require `total: 0`, no rows and no indication of another page. This describes only that lookup. Never repeat creation or release goods on that basis.
2. On a verified notification or scheduled reconciliation, search again with the same filters. Reject ambiguous or conflicting results before looking up an order by ID.
3. Check `payer.id` on both the Merchant Order and the payment against the saved ID. Two receipts can agree with one another and still belong to someone else. The [fulfillment test](../tests/hosted_checkout.rs) covers this case as well as missing buyer data and conflicting refunds.

**An empty search after approval.** In an [Argentine test](argentina-tests.md#registered-buyer-approval), all four filters together returned zero matches after the buyer saw accreditation. Under the same test seller, search Merchant Orders by `preference_id` alone and Payments by `external_reference`. Check both links, identities, amounts and refunds before following any IDs. If application or environment checks remain unresolved, hold fulfillment. Run `cargo test --locked --test hosted_checkout conflicting_modes` to reproduce the three GETs locally.

Require a matching buyer ID only when the sale is tied to a known account. A guest payment may lack a buyer ID. Keep the [hosted checkout result](argentina-tests.md#hosted-checkout-from-a-preference) separate from the local simulation.

## Build the request on your server

Use prices from your catalog. Verify the item ID, title, positive quantity, currency and price before sending. The [Rust models](../src/preference/models.rs) allow omitted fields, so serialization alone cannot enforce the product rules.

```rust
let unit_price: NumberAmount = "1250.50".parse()?;
let item = Items {
    id: Some("NOTE-A5".parse()?),
    title: Some("A5 notebook".into()),
    quantity: Some(2),
    currency_id: Some("ARS".parse()?),
    unit_price: Some(unit_price),
    ..Items::default()
};
let request = Create {
    external_reference: Some("demo-42".into()),
    items: Some(vec![item]),
    ..Create::default()
};
```

This excerpt uses `cobrizo::NumberAmount` and `cobrizo::preference::{Create, Items}`. Parsing a decimal string preserves the cents and produces the JSON number `1250.50`. Give each sale a unique `external_reference` without personal data.

## Create, retrieve and reconcile

The example uses `Client::loopback`. **`Client::new` targets the shared API.** Before any external test, verify the application, test seller and environment independently. Keep the access token on the server.

1. **Before the POST**, save the request and a unique `IdempotencyKey` for this operation. The fixed example key belongs only in the simulator. Cobrizo sends the key but cannot guarantee that Preferences deduplicates requests.
2. **After creation**, confirm the sale and, when testing, verify the environment before passing the saved preference ID to the [frontend SDK](https://www.mercadopago.com.ar/developers/en/docs/checkout-pro-preferences/web-integration/add-frontend-sdk). To read the preference again, use `client.preference().get(&created.id).await?`.
3. **If the reply is lost**, use [`search`](../src/preference.rs) with [`external_reference`](https://www.mercadopago.com.ar/developers/en/reference/online-payments/checkout-pro-preferences/search-preferences/get) under the same seller. Search covers the last 90 days. [`page.single_result()`](migration.md#preference-response-fields) checks the row count and pagination. Check the application, seller, site, exact reference, mode and any saved ID. If the ID was lost, retrieve the unique candidate by its returned ID and compare the full receipt to the saved sale before adopting that ID. Leave ambiguous results pending. Never repeat the POST blindly.
4. **Before fulfillment**, treat [return URLs](https://www.mercadopago.com.ar/developers/en/docs/checkout-pro-preferences/configure-back-urls) as navigation only. Verify [payment notifications](https://www.mercadopago.com.ar/developers/en/docs/checkout-pro-preferences/payment-notifications) and [retrieve the payment](https://www.mercadopago.com.ar/developers/en/reference/online-payments/checkout-pro-preferences/get-payment/get) with `client.payment().get(&payment_id).await?`. Use the **payment ID** here. Match the seller, sale reference, currency and amount, then check approval and refunds. Keep unresolved cases pending and [deduplicate deliveries](notifications.md).

## Open Checkout Pro with Orders

If the application uses [Checkout Pro via Orders](https://www.mercadopago.com.ar/developers/es/docs/checkout-pro-orders/create-order), create an `order::Create` with `kind` set to `online`, `processing_mode` set to `manual`, a unique sale reference and an exact `Amount` total. Check that each item has a title, quantity and price. Sum the line totals using checked arithmetic in the correct currency. The [hosted flow](../tests/hosted_checkout.rs) sends two items at ARS 1,250.50 and checks a total of ARS 2,501.00.

Run the [Orders example](../examples/checkout_pro_orders.rs) against the local simulator.

```sh
cargo run --locked --example checkout_pro_orders
```

Expect `Verified a local Checkout Pro order in ARS. Status created. Paid total not reported.` The example checks the total in minor units, the seller and the application. When including `payer`, supply the buyer’s email in `payer.email`. Set [return URLs](https://www.mercadopago.com.ar/developers/es/docs/checkout-pro-orders/web-integration/configure-back-urls) under `config.online`. Include `success_url` when using `auto_return`. The simulated GET omits the checkout link and token to verify that reconciliation works with the saved ID.

Save the returned order ID and associate it with the original sale. Use the provider's `checkout_url` for the buyer. Keep the URL and `client_token` out of logs. Preserve all query parameters in the returned link. In our [first Argentine cart](argentina-tests.md#guest-card-form), the order was `created` with no payment listed. The SDK read `total_paid_amount` as `None`. Keep that distinct from an explicit zero. A search result can omit both the country and the link. Check the full order by ID before proceeding. On an event, bind the verified resource ID to the sale and call `client.order().get(&id).await?`. Check the application, seller, currency, totals, payment and reversals against the stored sale.

**Check the time window as well as the state.** Our [test order](argentina-tests.md#guest-card-form) still returned `created` and a link after four hours. For a Checkout Pro order in `created` without an explicit duration, the [API reference](https://www.mercadopago.com.ar/developers/es/reference/online-payments/checkout-pro/create-order/post) gives one hour in sandbox and 24 hours in production. A GET does not restart that clock.

The local example sends `expiration_time: "PT1H"` at the order level. It keeps the first attempt time and idempotency key in memory. On your server, persist the original body, key and timestamp before the first POST. The example stops offering the link one hour after that attempt, even when GET omits the duration. This conservative shop cutoff can precede the provider's [deadline measured from creation](https://www.mercadopago.com.ar/developers/es/docs/checkout-pro-orders/additional-settings/define-order-validity). The example assumes immediate availability and stops on a scheduled start or a different duration. A payment's own expiry is separate.

In the [two-line cancellation test](argentina-tests.md#cancellation-before-payment), a GET returned `checkout_url` even after the order reached `canceled`. Stop offering the link on cancellation. If the current state, timing or identity is uncertain, keep the sale pending for reconciliation.

### Cancel an unpaid order

For a [cancellation](https://www.mercadopago.com.ar/developers/es/reference/online-payments/checkout-pro/cancel-order/post), check the current order, sale reference, seller, application, exact amounts and payment activity first. Only proceed for an eligible unpaid order in `created` or `action_required`. Store a distinct key and call `client.order().cancel(&id, &cancel_key).await?`. After a lost response, retrieve the original order and reconcile each payment. The [local cancellation tests](../tests/hosted_cancel.rs) cover a pending ticket, a 503 response and conflicting receipt data.

## Prepare an Argentine test purchase

First confirm the application and credentials in **Prueba**. Isolate the buyer's browser from the seller session. Use only the fictional data from the relevant product guide.

### Preferences with a test buyer

For [Preferences](https://www.mercadopago.com.ar/developers/es/docs/checkout-pro-preferences/integration-test/test-purchases), use the separate test buyer account in a private window.

In **Cuentas de prueba**, choose the buyer and use **Copiar nombre de usuario**. The [test account panel](https://www.mercadopago.com.ar/developers/es/docs/checkout-pro-preferences/test-accounts) may shorten the displayed name. In our [Argentine test](argentina-tests.md#hosted-checkout-from-a-preference), Chrome Incognito accepted the full username even though the sign-in prompt listed only a national ID, email or phone. The numeric **User ID** failed at sign-in. Keep it for reconciliation. Check the selected payment method before proceeding, as checkout can preselect wallet funds.

If checkout asks for email verification after submission, keep the original preference and reference. Reconcile the sale before considering another attempt. Our [test buyer](argentina-tests.md#registered-buyer-approval) later saw accreditation on that same cart without a second prompt.

### Orders as a guest

For [Orders with a card](https://www.mercadopago.com.ar/developers/es/docs/checkout-pro-orders/integration-test/test-purchase-with-card), start in a private window signed out and continue as a guest.

1. **Use the published test data.** Select the Visa credit approval scenario in the Orders guide and one installment. In the [Argentine test](argentina-tests.md#guest-card-approval), the form rejected an ordinary example email despite the guide accepting any valid address. The [official sandbox example](https://www.mercadopago.com.ar/developers/es/reference/test_user/_users_test/post) under `@testuser.com` worked.
2. **Check the original order before acting on an error.** Confirm the seller, application, reference, total, time window and payments. If the result is uncertain, space out reads of the same order and set a time limit. Leave the sale pending if it remains unresolved. Never repeat a purchase based on a missing paid total or a retained checkout URL.
3. **Reconcile on the server.** The [optional `pro_accredited` check](verification.md#optional-checkout-readback) requires `processed` with detail `accredited` on the order and its only payment. It compares the cart subtotal and paid amounts in centavos. It passed for this guest payment and rejected the [cart with no reported payments](argentina-tests.md#guest-card-form).

**Stop on conflicting environment signals.** A separate [Payments search](argentina-tests.md#payments-search-environment-conflict) returned a candidate with `live_mode: true` for the same reference. We stopped before looking up that payment by ID. The Orders result alone cannot establish the environment of another API.

The [Orders return URL](https://www.mercadopago.com.ar/developers/es/docs/checkout-pro-orders/web-integration/configure-back-urls) can carry `payment_id` and, when available, `order_id`. Treat them as untrusted hints. Reconcile against the saved order on the server. Never use the redirect to settle a sale, equate a Payments ID with an Orders transaction ID or override an environment conflict.

## Test the merchant side of both flows

```sh
cargo test --locked --test hosted_checkout --test hosted_cancel
```

The [tests](../tests/hosted_checkout.rs) use a local server and independently signed synthetic deliveries. The Preferences path waits for a full approved payment and checks the associated Merchant Order. The Orders path retrieves the original online order after receiving a signed event. These checks cover server code. Browser interaction, production eligibility and provider delivery require separate evidence. See the [verification matrix](flows.md).
