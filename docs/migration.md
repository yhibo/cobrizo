# Migrate to Cobrizo from a Rust, Go or Node.js Mercado Pago SDK

Start with [the local order](../examples/qr.rs) and [the in-memory payment](../examples/payment.rs). They need no provider access. Use the `cobrizo` crate from Git or a local path. See the [application setup](../README.md) and [complete operation index](coverage.md).

## Orders and recurring payments

**Choose the refund scope explicitly.** Use the original allocation to identify the participant. Persist a distinct idempotency key for each intent. If the response is lost, reconcile the original order before taking further action.

| Intent | Call on `client.order()` | Body |
|---|---|---|
| Whole order | `refund_total(&id, &key)` | No body |
| One online payment in part | `refund(&id, &request, &key)` | Build `request` with [`order::Refund::online_partial(payment_id, amount)?`](refund-422.md) for one transaction |
| One participant in full | `refund_split_total(&id, target, &key)` | Exactly one entry in `splits`, without an amount |
| Specified amounts | `refund(&id, &request, &key)` | Positive amounts in either `splits` or `transactions` |

For [Checkout API 1:N](https://www.mercadopago.com.ar/developers/es/docs/checkout-api-orders/resources/split-payments-1-n), use `order::SplitTarget::Receiver(receiver_id)` with the original string. For [Checkout Pro user IDs](https://www.mercadopago.com.ar/developers/es/reference/online-payments/checkout-pro/refund-order/post), use `order::SplitTarget::User(user_id)` with a positive integer. A batch must use a single identifier kind and distinct targets. Empty receiver IDs, whitespace or control characters in a receiver ID, and zero user IDs fail before dispatch. See the [local request tests](../tests/split_refund.rs).

**Pick one pagination scheme.** For [Checkout API](https://www.mercadopago.com.ar/developers/es/reference/online-payments/checkout-api/search-order/get), use `page` and `page_size` with RFC 3339 dates spanning at most 30 days. Either page field now suppresses automatic offset and limit. For [Checkout Pro](https://www.mercadopago.com.ar/developers/es/reference/online-payments/checkout-pro/search-orders/get), use the dedicated `offset` and `limit` fields. Explicit values still apply. A zero limit selects the Go default of 30. Product-specific date limits remain the caller's responsibility.

**Update Rust types and fixtures.**

- In `pre_approval::PreApprovalUpdateResponse` and `PreApprovalResults`, `external_reference`, `date_created`, `last_modified` and `next_payment_date` changed from `Option<Id>` to `Option<String>`. Use `.as_deref()` to read them. The [subscription tests](../tests/recurring_flows.rs) preserve leading zeros in text and convert unsigned integer references to decimal text. Dates require strings when present. Parse them before comparing instants.
- `payment::GatewayReference` adds `network_transaction_link_id`. Include it in exhaustive literals or use `..Default::default()`. Allow `..` in patterns. `Options::expand_response_nodes` now sends the documented `X-Expand-Response-Nodes` header. Update HTTP fixtures that used `Responde`.
- Send `gateway.reference` for the [first recurring charge](https://www.mercadopago.com.ar/developers/es/docs/automatic-payments/recurring-charges). For a subsequent authorized charge, map the approved response's `expanded.gateway.reference.network_transaction_id` to `point_of_interaction.transaction_data.network_data.transaction_id`. Map Mastercard's `network_transaction_link_id` to `transaction_link_id` in the same object. The [payment tests](../tests/expanded_payment.rs) preserve legacy nested data separately. Reconcile conflicting identifiers before use.
- Supply JSON objects with field names for [QR and discount records](../tests/qr_receipt_shape.rs), refund requests and expanded gateway references. Positional arrays now fail to decode. Collections of objects still use arrays.

## Moving from mercadopago-sdk-rust

The [mercadopago-sdk-rust 0.1.1 documentation](https://docs.rs/mercadopago-sdk-rust/0.1.1/mercadopago_sdk_rust/) describes a separate Rust crate. Cobrizo has its own types and request lifecycle. Keep both clients isolated while comparing synthetic fixtures. Never send duplicate requests to a provider during a migration.

| Existing application | Cobrizo |
|---|---|
| `mercadopago_sdk_rust` import | Use the [pinned Git revision](../README.md#install-with-cargo) and import `cobrizo`. |
| `MercadoPagoSDKBuilder` | Build one [`Client`](../src/client.rs) per seller. Start with `Client::loopback` for HTTP tests. |
| `CheckoutProPreferences` and `create_preferences_checkout_pro` | Build `preference::Create` with `preference::Items`, then use `client.preference().create(&request, &key)`. [Run the preference example](checkout-pro.md). |
| Payment DTOs | Map fields explicitly to [`payment::Create`](../src/payment/models.rs). Inspect the JSON types with the [amount example](../examples/payment.rs). |

## Moving from Go or Node.js

| Source habit | Cobrizo equivalent |
|---|---|
| Go configuration and `NewClient` per package | Construct one `Client` per seller. Call `client.payment()`, `client.order()` or another resource accessor on that same pool. |
| Go context or Node request overrides | Use an application deadline and `client.with_options(Options { .. })`. A derived view leaves its parent untouched. |
| Go `float64` or JavaScript number | Parse canonical decimal text at the boundary. Use `Amount` for Orders and `NumberAmount` for Payments. Never reconstruct cents from a rounded float. |
| Go zero values or JavaScript undefined/null | Use `None` for optional omissions. On patches choose `Field::Omitted`, `Field::Null` or `Field::Value(value)`. |
| Go `SearchRequest.Filters` | Prefer typed fields. Add supported scalar string filters in `Search.filters`. Keys are lowercased. Never put credentials in a filter. |
| Go `SearchAll` or Node async iterator | Use `let mut rows = client.payment().search_all(&query);` and poll `rows.next().await?` until `None`. Customers, subscriptions and plans use the same pattern. |
| Go `CaptureAmount` | Use `client.payment().capture_amount(&id, &amount, &key)`. For the full authorization use `capture(&id, None, &key)`. |
| Payment refund | `payment_refund().create` requires a positive numeric amount. `payment_refund().total` sends a bodyless request. |
| Orders, including Point | Use `order()` for generic orders and `qr()` for Argentina-specific validation. `order().events` is for eligible Point test orders only. |
| Go OAuth client or Node OAuth | `oauth::GrantClient::new()?.oauth()` supports initial exchange without a seller token. Keep the secret separate, validate authorization state and use the correct redirect URI. |
| SDK-generated key or automatic write retries | Create the key in the application and save it before sending. Reconcile the original attempt before any retry. |
| Go typed errors or Node exceptions | Match `Error::Request` and `Failure`. Check `is_indeterminate()`. An observer can receive sanitized response metadata. |

## Order response fields

The pre-release `order::OrderResponse` and `order::PaymentResponse` structs gained `live_mode: Option<bool>`. Add `live_mode: None` to exhaustive fixture literals that omit the flag. In a destructuring pattern, bind the new field or use `..`. The dedicated QR response structs already use `#[non_exhaustive]`. There is no new request field.

The [Go baseline](go.md) and [Orders reference](https://www.mercadopago.com.ar/developers/es/reference/online-payments/checkout-pro/get-order/get) do not require this flag. A missing key yields `None`. Cobrizo preserves either boolean and rejects a present null, wrong type or duplicate key in a wire response. If decoding fails after a write, reconcile the original sale before considering another attempt. The [opt-in test readers](verification.md#order-environment-checks) stop on a production signal in the order or any payment.

## Preference response fields

`preference::PreferenceResponse` also exposes an optional `live_mode` on direct responses. For exhaustive literals, add `live_mode: None` when the flag is absent. Use `..` in patterns to ignore extra fields. Both booleans are preserved. A supplied null, wrong type or duplicate key fails decoding. After a failed decode on a write, reconcile before retrying. The [direct GET reference](https://www.mercadopago.com.ar/developers/es/reference/online-payments/checkout-pro-preferences/get-preference/get) does not guarantee the field. The sandbox reader still requires an explicit false on the unique matching search result.

`preference::PreferenceSearchResponse` now includes `paging: Option<preference::Paging>`. Add `paging: None` to exhaustive literals or use `..Default::default()`. Use `..` in destructuring patterns. The [flat search response](https://www.mercadopago.com.ar/developers/es/reference/online-payments/checkout-pro-preferences/search-preferences/get) and [nested MLA pagination](https://github.com/mercadopago/openapi/blob/4bf7b8751434d29f5a1d9a2dfe498c69ce50d3cb/by-site/MLA/spec3.yaml#L1172-L1185) remain separate. The page, each row and `paging` must be JSON objects. Explicit nulls for `total`, `paging` or its counters now fail decoding. Omission is allowed.

Use `page.single_result()` to require one row and an explicit total of one. If `paging` appears, it must report its own total of one. The two totals must agree when both appear. A nonzero offset or a zero limit also disqualifies the page. `next_offset` alone cannot establish the count. Check identity and mode separately. The [Go comparison](go-differential.md#checkout-mode-decoding) explains why an absent search flag needs its own state.

## Named Checkout and QR records

Use JSON objects for individual records. For example, use `{"live_mode":false,"id":"pref-1"}` for a preference receipt. A boolean at some position in an array cannot identify the environment. The seller, preference, server card token, payment and order records used in [Checkout verification](verification.md#optional-checkout-readback) now reject positional arrays. This also covers the QR register, QR payloads, order and payment records, register assignment and refund records used in the [QR examples](../examples/qr_refund.rs).

[Customer search pages, paging metadata, customer profiles and saved card records](../tests/recurring_flows.rs) also require named fields. This applies to cards returned by both `customer()` and `customer_card()`. For an embedded `cards` list, the documented placeholder `[{}]` still means unavailable card details. An empty array remains a distinct value.

The [Argentine customer update response](https://www.mercadopago.com.ar/developers/es/reference/online-payments/checkout-api/customers/update-customer/put) shows numeric phone fields and an empty address ID. Customer profiles now read unsigned phone numbers and area codes as strings. Values supplied as text keep their leading zeros. An empty string in the optional address ID becomes `None`. Phone and address records in responses require named fields. The customer ID is still required. Create and update inputs still use strings for phone fields and require a valid address ID when supplied.

[Payment methods](../tests/payment_method.rs), their settings and financial institutions, and [installment quotes](../tests/catalog.rs) also require named fields. For `settings.card_number.length` the [Argentine reference](https://www.mercadopago.com.ar/developers/es/reference/online-payments/checkout-api/payment-methods/get) describes a string but shows a number. Both `"16"` and `16` decode to the same unsigned count and serialize as a number. The security code length still requires a number. Each installment plan now retains its optional minimum and maximum amounts as exact numbers.

Keep arrays for actual lists such as `items` and `payments`. The shared `order::Item` must be an object when importing `order::Create` as well. Valid JSON requests serialize as before. If you store these structs using a binary format that represents records as sequences, migrate those snapshots to named fields before updating. These decoders still accept unknown response fields. If a successful write returns an unreadable receipt, reconcile the original intent before any retry.

## Merchant order search results

`MerchantOrderResponse` now preserves an optional `live_mode` alongside `is_test`. Each `MerchantOrderPayment` can report its own `live_mode` and `is_test`. The new fields require booleans when present. If you construct these records with exhaustive literals, add the new fields or use a struct update where available. A missing flag is inconclusive. The [offline example](../examples/merchant_orders.rs) checks for conflicts on every reported payment. Synthetic tests cover these defensive fields. We have not confirmed that the provider returns them. Explicit null, a non-boolean or a duplicate key in these new fields fails decoding, including after a write. Reconcile that write before trying again.

The [Merchant Orders search](https://www.mercadopago.com.ar/developers/es/reference/online-payments/checkout-pro-preferences/merchant-orders/search-merchant-order/get) requires a JSON object with an explicit `elements` key. The Argentine test service returned `null` for that key. Cobrizo preserves `null` as `None` and an empty array as `Some(vec![])`. Serializing `None` now writes the key with a null value. Neither value proves a zero total or justifies retrying a write. A missing total remains unknown. If supplied, `total` and `next_offset` must be unsigned integers. Positional arrays for order records, payments and other nested records fail decoding. The [compatibility tests](../tests/checkout_compat.rs) cover exact references, creation windows and empty pages. Request fields are unchanged.

## Guard against accidental capture

When importing JSON, use snake_case API field names. Payment, advanced payment and order creation reject unknown top-level keys. Patch structs using `Field` also reject unknown top-level fields. Omitting `capture` leaves the provider default in effect. Send `false` explicitly when reserving funds without capture. Null capture flags are invalid.

For a partial payment capture, prefer `capture_amount`. An update with `capture: true` requires a positive transaction amount. For full capture call `payment().capture(&id, None, &key)` or `advanced_payment().capture(&id, &key)`. Advanced payment updates cannot initiate capture. Older Point payment intents express `amount` in integer minor units, so ARS 15.00 is 1500. Do not pass the Orders decimal string to that endpoint.

Transaction creation and updates return the complete Go models. A malformed success or empty receipt leaves the write unresolved. Review the [regressions](../tests/guardrails.rs) before adapting a serializer.

## Rehearse a migration

Run these commands from the checkout. The first two commands demonstrate the different JSON forms. The tests exercise the corresponding operations and recovery paths against a local HTTP server.

```sh
cargo run --locked --example payment
cargo run --locked --example qr
cargo test --locked --test go --test go_models --test wire --test safety --test guardrails
```

Before switching a consumer, compare saved synthetic request fixtures, including exact types, product eligibility and keys. Keep pending intents under a single writer during cutover. Reconcile them with the original seller and reference. Never send a second live payment for comparison.

## Updating an existing checkout

The GitHub repository moved from `yhibo/mercadopago-rs` to [`yhibo/cobrizo`](https://github.com/yhibo/cobrizo). The package and import name remain `cobrizo`. Existing HTTPS clones can update the remote in place.

```sh
git remote set-url origin https://github.com/yhibo/cobrizo.git
git fetch origin
```

For SSH, use `git@github.com:yhibo/cobrizo.git`. If you rename your local directory, update any Cargo path dependencies. For Git dependencies, update the URL in the manifest and keep the reviewed revision. Run `cargo check` to refresh the lockfile, then inspect its diff before committing. The optional readback still uses the `COBRIZO_TEST_` prefix.
