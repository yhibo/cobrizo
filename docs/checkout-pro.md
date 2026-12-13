**English** · [Español](checkout-pro.es.md) · [README](../README.md) · [README en español](../README.es.md)

# Mercado Pago Checkout Pro in Rust with Preferences and Orders

Use `client.preference().create(&request, &key).await?` to create a preference for one checkout. Save the returned `id` with your sale. The frontend uses it to open Checkout Pro. **Payment confirmation is a separate step.**

This guide covers the [Preferences API](https://www.mercadopago.com.ar/developers/en/reference/online-payments/checkout-pro-preferences/create-preference/post) in Argentina with Cobrizo, an unofficial server SDK.

## Run the local example

From the repository root, with the [build requirements](../README.md) installed, run the [complete Rust example](../examples/checkout_pro.rs).

```sh
cargo run --locked --example checkout_pro
```

Expected output is `Verified a local Checkout Pro preference in ARS.`

The example checks the JSON for two notebooks at ARS 1,250.50 each. It sends a POST and a GET to a [local HTTP simulator](../examples/support/server.rs) and compares the ID, sale reference and items. It needs no account or credentials. It never contacts Mercado Pago or tests a buyer payment.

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
2. **After creation**, pass the saved preference ID to the [frontend SDK](https://www.mercadopago.com.ar/developers/en/docs/checkout-pro-preferences/web-integration/add-frontend-sdk). To read the preference again, use `client.preference().get(&created.id).await?`.
3. **If the reply is lost**, use [`search`](../src/preference.rs) with [`external_reference`](https://www.mercadopago.com.ar/developers/en/reference/online-payments/checkout-pro-preferences/search-preferences/get) under the same seller. Check all pages and retrieve candidates by ID. Leave ambiguous results pending. Never repeat the POST blindly.
4. **Before fulfillment**, treat [return URLs](https://www.mercadopago.com.ar/developers/en/docs/checkout-pro-preferences/configure-back-urls) as navigation only. Verify [payment notifications](https://www.mercadopago.com.ar/developers/en/docs/checkout-pro-preferences/payment-notifications) and [retrieve the payment](https://www.mercadopago.com.ar/developers/en/reference/online-payments/checkout-pro-preferences/get-payment/get) with `client.payment().get(&payment_id).await?`. Use the **payment ID** here. Match the seller, sale reference, currency and amount, then check approval and refunds. Keep unresolved cases pending and [deduplicate deliveries](notifications.md).

## Open Checkout Pro with Orders

If the application uses [Checkout Pro via Orders](https://www.mercadopago.com.ar/developers/es/docs/checkout-pro-orders/create-order), create an `order::Create` with `kind` set to `online`, `processing_mode` set to `manual`, a unique sale reference and an exact `Amount` total. Check that each item has a title, quantity and price. Sum the line totals using checked arithmetic in the correct currency. The [hosted flow](../tests/hosted_checkout.rs) sends two items at ARS 1,250.50 and checks a total of ARS 2,501.00.

Save the returned order ID and associate it with the original sale. Use the provider's `checkout_url` for the buyer. Keep the URL and `client_token` out of logs. A created order still has zero paid in this scenario. On an event, bind the verified resource ID to the sale and call `client.order().get(&id).await?`. Check the application, seller, currency, totals, payment and reversals against the stored sale.

## Test the merchant side of both flows

```sh
cargo test --locked --test hosted_checkout
```

The [tests](../tests/hosted_checkout.rs) use a local server and independently signed synthetic deliveries. The Preferences path waits for a full approved payment and checks the associated Merchant Order. The Orders path retrieves the original online order after receiving a signed event. These checks cover server code. Browser interaction, production eligibility and provider delivery require separate evidence. See the [verification matrix](flows.md).
