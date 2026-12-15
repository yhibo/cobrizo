# QR Orders in Argentina

Use `client.qr()` from `cobrizo`. This module targets Argentina (MLA, ARG, ARS). It uses the current [QR Orders guide](https://www.mercadopago.com.ar/developers/es/docs/qr-code/payment-processing) and [store and register guide](https://www.mercadopago.com.ar/developers/es/docs/qr-code/create-store-and-pos). The examples and ordinary HTTP tests use synthetic loopback data. See the [Argentine test report](argentina-tests.md) for separate provider observations and limitations.

```sh
cargo run --example qr
cargo test --test qr
```

The [example](../examples/qr.rs) creates a hybrid order, retrieves it and confirms that it still awaits payment. It never takes credentials or contacts Mercado Pago.

For a merchant-side itemized ticket run `cargo run --locked --example qr_cart`. The [cart](../examples/qr_cart.rs) checks three modes and four separate wallet prices before canceling the unpaid sale. The [wallet preview](argentina-tests.md#qr-preview-checks) can omit the rows even when the API returns them. See also [store and register setup](../examples/qr_stores.rs) and [a full refund](../examples/qr_full_refund.rs) with a pending first response.

## An open order after a scan

The [QR migration guide](https://www.mercadopago.com.ar/developers/es/docs/qr-code/resources/migrate-dynamic-qr-model-to-orders) explains that Orders does not expose rejected attempts. A buyer who saw a decline can leave the same `created` state as a buyer who has yet to scan. Keep the sale pending, reconcile the original order and withhold fulfillment. Never create a replacement from that observation alone.

The [static QR regression](../tests/qr_lifecycle.rs) reads `created/ready_to_process` twice, then cancels the original order through the API. A separate [read-only check](verification.md#static-qr-cancellation) verifies an existing cancellation. Neither observation establishes a mobile decline.

## Choose the right identifiers

1. Create the store for the test seller's `user_id`. Supply a unique alphanumeric store `external_id` of up to 60 characters. Keep address details and coordinates accurate in the intended environment. The service uses them for location and tax handling. The SDK checks coordinate ranges and allows up to four intervals per weekday.
2. Assign the register to that store using `StoreRef::Id(store.id)` or `StoreRef::External(...)`. Use `OperatingMode::Pdv` for attended integrated sales. Give each register a unique alphanumeric `external_id` of up to 40 characters. POS v2 can omit this field, but QR Orders needs it. Supply one stored key of 1–64 characters per register mutation.
3. Use the **register's external ID** in `CreateOrder::new`. Use the **provider's register ID** for updates, reads and deletion. Create a unique external order reference of 1–64 ASCII letters, digits, hyphens or underscores. Keep personal information out of all references and descriptions.
4. Store the external reference, intended seller, application, register, item prices, allowed discounts, currency, order key and request before sending. On success, persist the provider order ID and payment transaction ID. A partial refund takes the payment ID, separate from the order ID and any payment reference ID.

| QR mode | Display to the buyer |
|---|---|
| `Mode::Static` | The register's reusable `qr_response.qr_code` or supplied image. |
| `Mode::Dynamic` | The exact payload from `order.qr_data()`, specific to this order. |
| `Mode::Hybrid` | Either code for one payment. Both refer to the same order. |

An isolated cURL example spells the hybrid value `hibrid`. The [endpoint reference](https://www.mercadopago.com.ar/developers/es/reference/in-person-payments/qr-code/orders/create-order/post) and product field table agree on `hybrid`, which the client sends. Keep payloads, images and URLs out of logs.

The [mobile purchase guide](https://www.mercadopago.com.ar/developers/es/docs/qr-code/test-integration/test-purchase) mentions `fixed_amount=true` for static codes. The [POS v2 creation reference](https://www.mercadopago.com.ar/developers/es/reference/in-person-payments/qr-code/pos/create-pos/post) uses `config.qr.operating_mode` and does not list that field. Cobrizo follows POS v2. Our [test register](argentina-tests.md#observed-results) accepted orders in all three QR modes with `pdv`. In a [separate dynamic QR purchase](argentina-tests.md#mobile-qr-purchase), the buyer saw the description and total on the phone. That observation cannot establish whether the wallet enforces the amount or how it displays other orders.

The [register reference](https://www.mercadopago.com.ar/developers/es/reference/in-person-payments/qr-code/pos/create-pos/post) also lists `Standalone` for nonintegrated use and two merchant-enabled modes. `Unattended` requires provider enablement in Argentina or Uruguay. `SelfService` is restricted to enabled Argentine fuel stations with category 473000. Both require an HTTPS callback. The SDK only configures these registers. It does not host a callback or establish a merchant's eligibility.

## Show the cart

Keep prices and quantities in `items`. If the buyer needs a short summary, set `description` before saving the request and its idempotency key. Use up to 150 characters without personal information. A short description may fit on a phone that only shows one line. The app controls what it displays.

```rust
draft.description = Some("2 lápices, 1 regla, 1 cuaderno".into());
```

For a heading and one line per product, you can include line feeds in the same description. This example uses a fixed test cart. For a variable cart, derive the subtotals from the same quantities and unit prices used for the order.

```rust
draft.description = Some("Kit escolar\n2 lápices · $300\n1 regla · $300\n1 cuaderno · $900".into());
```

In an [Argentine test](argentina-tests.md#qr-preview-checks), both the create response and a later GET preserved the line feeds within a single description. The phone preview showed just the heading with an ellipsis and the total. After payment, the [order still contained the description and items](argentina-tests.md#multiline-description-after-payment). The buyer’s Activity view showed approval and the amount without the description or product lines. If every line must be visible, display the itemized ticket next to the code. Encode the original QR payload unchanged.

The [local tests](../tests/qr.rs) check both descriptions independently of the priced items and distinguish the payment transaction ID from the reference on the buyer's receipt.

### When the buyer needs an itemized view

Give each line a `title`, `unit_price`, `quantity` and `unit_measure`. Use the order's optional `description` for a short summary. The [QR migration guide](https://www.mercadopago.com.ar/developers/es/docs/qr-code/resources/migrate-dynamic-qr-model-to-orders) lists the old order-level `title` and per-item `description` as removed. Hybrid mode lets the buyer scan the register code or the order-specific code. The [QR creation API](https://www.mercadopago.com.ar/developers/es/reference/in-person-payments/qr-code/orders/create-order/post) has no documented wallet layout setting.

The limit of ten entries applies to product lines. Quantities count units within a line. In the [local boundary test](../tests/qr.rs), ten lines contain eleven units and produce one ARS 1,100.56 payment. The four wallet offers each replace the cart total for one payment method. They never add payment transactions. This check covers the outgoing JSON only.

Run the [local cart test](../tests/qr.rs) to check the full request and the retrieved items without credentials. Two tickets at ARS 7,000.00 each plus one service charge at ARS 1,500.00 result in one payment of ARS 15,500.00 in `created`. In two Argentine hybrid previews, both the [order-specific code](argentina-tests.md#hybrid-qr-with-two-line-items) and the [reusable register code](argentina-tests.md#hybrid-purchase-with-the-register-qr) showed the description and total without the two lines. The second order retained both items after payment.

```sh
cargo test --locked --test qr qr_hybrid_ticket_and_service_charge -- --exact
```

In a [test without an order description](argentina-tests.md#products-without-an-order-description), the buyer saw “Producto” and the total, with no product rows. For a precise layout, render the saved cart in the merchant application before payment and offer it as a receipt after reconciling the payment. Keep payment status separate from the product list.

Other products have different presentation rules. [Checkout Pro Preferences](https://www.mercadopago.com.ar/developers/es/reference/online-payments/checkout-pro-preferences/create-preference/post) documents product titles in checkout and activity. [Payment Brick](https://www.mercadopago.com.ar/developers/es/docs/checkout-bricks/payment-brick/advanced-features/add-confirmation-step) offers a web review step with items and amounts. Neither setting configures the in-person QR screen. Choose one payment flow per sale.

## Validate the sale

`CreateOrder::new` computes the total from one to ten items and emits a single payment of that same amount. Input prices accept whole pesos or exactly two decimals. The SDK checks multiplication and addition in integer cents and writes a two-decimal total as a JSON string. The account determines currency. Optional expiration is a whole-second duration between 30 seconds and 3,600 hours. The provider documents a 15-minute default.

The [create reference](https://www.mercadopago.com.ar/developers/es/reference/in-person-payments/qr-code/orders/create-order/post) marks items required and prohibits combining item categories with explicit order discounts, even though one sample combines them. The SDK follows the field definitions. A payment method can receive one discounted total. Check that an applied discount was offered for the method used, and compare the resulting `paid_amount` with the intended price. An OAuth marketplace fee requires a correctly authorized integration.

A [hybrid test order](argentina-tests.md#qr-pricing-and-item-categories) retained its original payment amount and separate wallet offer through expiry. It still reported `created` after a wait longer than the requested lifetime. Stop displaying a code at your local deadline, then confirm both states by ID before replacing an order.

A scan, a `created` response and a notification are insufficient to release goods. Follow [signature verification and reconciliation](notifications.md). Retrieve an expected order using its original stored ID, even if delivery fails. Confirm the account, application, QR product, reference, register, currency, amount, payment ID, status, detail and refund records from that authenticated read. Hold for reconciliation if a required field is missing, unexpected or inconsistent.

The [QR state table](https://www.mercadopago.com.ar/developers/es/docs/qr-code/resources/status-order-transaction) distinguishes an order with `processed/processed` and a payment with `processed/accredited` from a partially refunded order that can still report `processed`. The [QR GET reference](https://www.mercadopago.com.ar/developers/es/reference/in-person-payments/qr-code/orders/get-order/get) also lists `accredited` as a successful order detail. The [optional accreditation test](verification.md#qr-payment-accreditation) accepts either successful order detail and always requires `processed/accredited` on the original payment. Inspect the payment and refunds individually. Unknown values are preserved for the caller. Neither a missing array in a write response nor a nonterminal refund authorizes a new operation.

## Recovery and limits

The [local server](../examples/support/server.rs) checks each route, method, key and request body in order. Both examples use one dynamic ARS payment without discounts. They store synthetic state in memory. An application must durably save the intent, seller, amount, exact request and unique key before dispatch, serialize work on the same payment and retain unresolved operations across restarts. Never reuse the example keys or timestamps.

**Lost create response.** Run [`qr_recovery`](../examples/qr_recovery.rs) with `cargo run --locked --example qr_recovery`. The server reads the whole POST, then closes the socket. The client checks `Error::is_indeterminate()`. If you already have the order ID, retrieve it directly. With no ID, the example searches by the original reference within a five-minute UTC window around the simulated creation time.

The [general order search](https://www.mercadopago.com.ar/developers/es/reference/online-payments/checkout-api/search-order/get) worked for [one Argentine QR test seller](argentina-tests.md#observed-results). The Checkout API reference does not guarantee QR pagination behavior. Check support and response fields for your integration.

**How the simulator chooses a candidate**

1. The recovery example requests offset 0 and limit 30. These are local choices. The example requires `paging.offset` to equal `"0"` and `paging.limit` to equal `"30"`. A different positive limit leaves the sale unresolved even if the server normalized the page size.
2. The search must return exactly one complete result. The example checks it against the saved sale before calling `qr().get` by ID. Both reads must match the sale and show a single unpaid transaction. Missing required fields or conflicting observations leave the case open.

Two [later searches for a previously retrieved cart](argentina-tests.md#dynamic-qr-expiry-and-accreditation) returned empty pages. An empty search result cannot prove the write failed.

**Full refund.** A successful POST can return a refund in `processing`. Save its ID and follow it with `qr().get` on the original order. For a single full-price payment with no earlier refunds, match the refund ID, payment link and amount against the saved request and receipt. Check for a `processed` refund, a `refunded` order and payment, and a consistent cumulative amount. A missing `refunded_amount` is unknown. The [Argentine test](argentina-tests.md#full-refund-of-a-dynamic-qr-order) needed a later read to confirm the total. Use the [optional readback](verification.md#qr-full-refund-readback) for an existing test refund. Reproduce the asynchronous case locally with `cargo test --locked --test qr_lifecycle qr_full_refund`.

**Second partial refund.** Run [`qr_refund`](../examples/qr_refund.rs) with `cargo run --locked --example qr_refund`. The ledger starts with one ARS 5.00 refund on ARS 49.98. The example checks that ledger and the available balance, requests another ARS 5.00 and retains its distinct refund ID. A stale read still shows the first refund. A subsequent read confirms both IDs, payment links, individual amounts, processed states and the ARS 10.00 aggregate. The example covers partial refunds with a positive remaining balance. A lost acknowledgement leaves the new refund unattributed. Never infer its identity from amount alone or automatically repeat the POST.

### Operational limits

- Each call makes one attempt by default. Writes always make a single attempt. Only GET requests can opt into bounded retries. Preserve the same key and identical request when retrying the same intent. Use a different key for a genuinely different operation. Orders accept keys up to 128 characters. The create reference documents conflicts for different payloads within 24 hours. This does not establish a safe replay guarantee after 24 hours. Investigate a conflict, wait on a lock and honor throttling.
- After a lost response, timeout, cancellation or server error, reconcile before issuing another write. For store creation the API documents no key. Search by the unique external ID and check the owner before deciding whether another attempt is justified. For a missing order ID, recover it through the seller's supported order lookup or manual reconciliation. Never assume that the original write failed.
- Cancel only in `created`. The [product guide](https://www.mercadopago.com.ar/developers/es/docs/qr-code/payment-processing) limits direct retrieval to orders less than three months old. Keep reconciliation records beyond that window.
- Refund deadlines differ across the Argentine documentation. The [payment guide](https://www.mercadopago.com.ar/developers/es/docs/qr-code/payment-processing) gives 180 days after payment. The [refund error table](https://www.mercadopago.com.ar/developers/es/docs/qr-code/resources/refund-errors) gives 360 days. Confirm eligibility with the provider before promising a refund. The example assumes an eligible payment and hardcodes neither limit.
- The [refund endpoint](https://www.mercadopago.com.ar/developers/es/reference/in-person-payments/qr-code/orders/refund-order/post) requires a processed order. `Refund::Full` sends no body. `Refund::Partial` always sends one transaction ID and a positive exact amount. Verify the outstanding balance and previous refunds separately before requesting it. Confirm the refund's own ID, amount and state afterwards.

## Local evidence by operation

The [Argentina OpenAPI snapshot](https://github.com/mercadopago/openapi/blob/4bf7b8751434d29f5a1d9a2dfe498c69ce50d3cb/by-site/MLA/spec3.yaml) includes older unversioned POS operations. The product guide and [current POS reference](https://www.mercadopago.com.ar/developers/es/reference/in-person-payments/qr-code/pos/update-pos/patch) specify v2 and PATCH. Store and register management are additional operations beyond the pinned Go and Node clients. This module excludes legacy Instore order APIs and Point status simulation.

| Method on `client.qr()` | HTTP contract | Test in [tests/qr.rs](../tests/qr.rs) |
|---|---|---|
| `create` | [POST /v1/orders](https://www.mercadopago.com.ar/developers/es/reference/in-person-payments/qr-code/orders/create-order/post) | `qr_create_modes_and_single_payment` |
| `get` | [GET /v1/orders/{id}](https://www.mercadopago.com.ar/developers/es/reference/in-person-payments/qr-code/orders/get-order/get) | `qr_get_reconciliation_fields`, `qr_get_authenticates_and_preserves_unknown_states` |
| `cancel` | [POST /v1/orders/{id}/cancel](https://www.mercadopago.com.ar/developers/es/docs/qr-code/payment-processing) | `qr_cancel_is_bodyless_and_surfaces_conflicts` |
| `refund` | [POST /v1/orders/{id}/refund](https://www.mercadopago.com.ar/developers/es/reference/in-person-payments/qr-code/orders/refund-order/post) | `qr_full_refund_omits_body`, `qr_partial_refund_targets_one_payment` |
| `create_store` | [POST /users/{user_id}/stores](https://www.mercadopago.com.ar/developers/es/reference/in-person-payments/qr-code/stores/create-store/post) | `qr_store_creation_and_lookup` |
| `get_store` | [GET /stores/{id}](https://www.mercadopago.com.ar/developers/es/reference/in-person-payments/qr-code/stores/get-store/get) | `qr_store_creation_and_lookup` |
| `search_stores` | [GET /users/{user_id}/stores/search](https://www.mercadopago.com.ar/developers/es/reference/in-person-payments/qr-code/stores/search-store/get) | `qr_store_reference_accepts_published_search_wrapper_and_both_dates` |
| `update_store` | [PUT /users/{user_id}/stores/{id}](https://www.mercadopago.com.ar/developers/es/reference/in-person-payments/qr-code/stores/update-store/put) | `qr_store_update_and_delete` |
| `delete_store` | [DELETE /users/{user_id}/stores/{id}](https://www.mercadopago.com.ar/developers/es/reference/in-person-payments/qr-code/stores/delete-store/delete) | `qr_store_update_and_delete` |
| `create_register` | [POST /v2/pos](https://www.mercadopago.com.ar/developers/es/reference/in-person-payments/qr-code/pos/create-pos/post) | `qr_register_creation_and_lookup` |
| `get_register` | [GET /v2/pos/{pos_id}](https://www.mercadopago.com.ar/developers/es/reference/in-person-payments/qr-code/pos/get-pos/get) | `qr_register_creation_and_lookup` |
| `search_registers` | [GET /v2/pos](https://www.mercadopago.com.ar/developers/es/reference/in-person-payments/qr-code/pos/search-pos/get) | `qr_register_store_filter_and_mode_constraints` |
| `update_register` | [PATCH /v2/pos/{pos_id}](https://www.mercadopago.com.ar/developers/es/reference/in-person-payments/qr-code/pos/update-pos/patch) | `qr_register_update_and_delete` |
| `delete_register` | [DELETE /v2/pos/{pos_id}](https://www.mercadopago.com.ar/developers/es/reference/in-person-payments/qr-code/pos/delete-pos/delete) | `qr_register_update_and_delete` |

Store search accepts a single result object and the reference's one-element array. If both date names are present, `Store::created_at()` prefers `date_created` and preserves `date_creation` separately. POS search uses `data` and accepts page sizes from 1 through 30. A repeated POS deletion can return HTTP 200 with an empty body after the first 204.
