[Quick start](../README.md) · [Español](faq.es.md) · [Português](pt-BR.md) · [API map](coverage.md)

# Integrating Mercado Pago with Rust · Cobrizo FAQ

## Is Cobrizo an official Mercado Pago SDK?

Cobrizo is an independent, unofficial Rust client for Mercado Pago's server APIs. It uses Tokio and a pooled HTTP client. The [provider's SDK directory](https://www.mercadopago.com.ar/developers/en/docs/sdks-library/overview) lists its own libraries. Cobrizo tracks the [Go SDK](go.md) as its primary reference and documents [Node.js differences](node-coverage.md) separately.

## How do I install Cobrizo with Cargo?

Use the [pinned Git dependency or a local path](../README.md#install-with-cargo). The Rust import is `cobrizo`. The crate is a source preview with publication disabled on crates.io. Check the [rights and notices](licenses.md) before redistribution. If your project imports `mercadopago_sdk_rust`, see the [migration notes](migration.md#moving-from-mercadopago-sdk-rust).

## How do Checkout Pro, Checkout API, Payments and QR differ?

- For **Checkout Pro**, use the API selected for the application. Create a preference with `client.preference()` or a manual online order with `client.order()`. Save its ID and [verify the payment after checkout](checkout-pro.md).
- For **Checkout API with Orders**, use `client.order()` and decimal strings with `Amount`. See [the Orders operations](coverage.md#order) and the [product guide](https://www.mercadopago.com.ar/developers/en/docs/checkout-api-orders/overview).
- For **Payments**, use `client.payment()` and the numeric `NumberAmount` type. The [payment example](../examples/payment.rs) checks serialization in memory.
- For **in-person QR in Argentina**, create a `qr::CreateOrder` with the register's external ID and priced items. Use `client.qr()` to submit and read the order. [Compare static, dynamic and hybrid QR](qr.md).

A successful creation response alone cannot establish that funds were credited.

## Can I put a receipt or individual items in the QR?

Include the line items in the order. You can add a [short summary](qr.md#show-the-cart) of products and quantities in `description` without personal data. Encode the dynamic string from `Order::qr_data()` unchanged. The [QR request model](../src/qr/orders.rs) computes the total using checked cents and accepts one to ten items.

In an [Argentine QR preview](argentina-tests.md#qr-preview-checks), a short summary appeared in full as a single heading. In another test, the API preserved a heading and three product lines separated by `\n` in a single `description` field. Before payment, the phone showed the heading with an ellipsis and the total. It omitted all three product lines. After payment, [Activity showed approval and the amount](argentina-tests.md#multiline-description-after-payment). The description and items remained in the order but were absent from that screen. When we [omitted the description](argentina-tests.md#products-without-an-order-description), the buyer saw “Producto” and the total. For a predictable layout, render the itemized ticket from your saved order next to the QR.

## How do I verify a Mercado Pago webhook in Rust?

Read the original `x-signature`, `x-request-id` and query `data.id` values. Verify the manifest with `webhook::Delivery`, bind it to the stored resource and retrieve that resource under the expected seller. The signature does not authenticate the JSON body or payment outcome. [Run the signed example](../examples/webhook.rs) and check the [product-specific limits](notifications.md).

## What if a payment request times out?

Keep the original intent, payload and idempotency key. Cobrizo never retries writes automatically. For QR orders, the [lost response example](../examples/qr_recovery.rs) uses a bounded reference search and direct read. If the search is incomplete or the two reads disagree, leave the case unresolved. For other products use their own lookup path in the [API map](coverage.md).

## How can I distinguish two refunds of the same amount?

Compare refund IDs, payment transaction IDs, amounts and the prior history against a fresh read. A stale response can contain the previous refund alone. [The partial QR refund example](../examples/qr_refund.rs) reproduces this with two equal amounts. A lost refund ID requires reconciliation before another write.

## Can I use subscriptions or connect multiple sellers?

Use [pre-approvals](../src/pre_approval.rs) and [subscription plans](../src/pre_approval_plan.rs) for recurring payments. For a marketplace, [OAuth](../src/oauth.rs) supplies the server operations for authorization and token refresh. Keep credentials separate per seller. Check [product availability](compatibility.md) before integration.

## What can I verify without a Mercado Pago account?

The [examples](../README.md#examples) and default tests use synthetic data. You can reproduce order creation and retrieval, recovery after an uncertain response and checks for withholding canceled vouchers locally.

## What did Mercado Pago confirm in Argentina?

- [QR](argentina-tests.md#observed-results) covered creation, lookup, cancellation and expiry. In [two mobile test purchases with dynamic QR](argentina-tests.md#mobile-qr-purchase), each order had one payment showing `processed/accredited` for the full amount. We later verified a [full refund of the second payment](argentina-tests.md#full-refund-of-a-dynamic-qr-order) by ID.
- [Point](argentina-tests.md#point-with-a-virtual-terminal) confirmed simulated accreditation and refund of the same payment on a virtual terminal through API reads. We also [canceled a separate order through the API](argentina-tests.md#point-api-cancellation) and verified its payment detail `canceled_by_api`. An [API refund request on another virtual order](argentina-tests.md#point-refund-after-simulated-accreditation) returned HTTP 412. The payment remained accredited at the next read.
- [Checkout Pro via Orders](argentina-tests.md#guest-card-approval) reported a guest Visa approval. A separate [Payments search](argentina-tests.md#payments-search-environment-conflict) returned a candidate with `live_mode: true`. Its link to the original payment remains unconfirmed.
- [Rapipago](argentina-tests.md#checkout-api-via-orders-with-rapipago) and [Pago Fácil](argentina-tests.md#checkout-api-via-orders-with-pago-fácil) issued unpaid vouchers. After cancellation, the Pago Fácil payment still included a link and barcode.

[Preferences search](argentina-tests.md#checkout-pro-via-preferences) and browser tokenization both reported `live_mode: true` in test applications. A later [automatic Visa payment](argentina-tests.md#automatic-visa-approval) passed the independent Orders readback. A [registered test buyer using Preferences](argentina-tests.md#registered-buyer-approval) saw accreditation. The order and payment searches agreed on the purchase. Direct lookups of that pair and webhook delivery for Preferences remain open. We verified [signed Checkout API order events](argentina-tests.md#signed-order-webhook-and-automatic-capture) separately. Signed QR notifications and partial QR refunds remain unverified.
