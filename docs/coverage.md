# Server API coverage

[Workflow tests](flows.md) · [Go inventory](go.md) · [Go JSON](go.json) · [Go comparisons](go-differential.md) · [Node compatibility](node-coverage.md) · [Country limits](compatibility.md)

The primary Go release has 81 methods across 19 packages. It includes four automatic search helpers, a local OAuth URL builder and a separate Point events interface. Several helpers share an HTTP operation. Method counts from Go and Node overlap and must not be added.

Each row below links a Rust module and the synthetic regression for its call shape. Use `cargo test --locked --test wire`, `cargo test --locked --test go` and `cargo test --locked --test go_models`. Run `cargo test --locked --test coverage` to validate the inventories. See [Argentine sandbox observations](argentina-tests.md) for the subset exercised externally. API errors, optional fields and eligibility can vary. See [limitations and design](../PORTING.md).

## Executable examples

Use `cargo run --locked --example NAME` from the checkout. The [full English index](../README.md#examples) and [índice en español](../README.es.md#ejemplos) link each program. These examples exercise the client with synthetic responses or run entirely in memory. They cover the operation families below, including the Go methods in the following tables. See [provider readbacks](verification.md#provider-readbacks) for the narrower set of external checks.

| Client or module | Start here | Scope |
|---|---|---|
| `qr` | [qr](../examples/qr.rs), [qr_cart](../examples/qr_cart.rs), [qr_stores](../examples/qr_stores.rs) | Orders in three modes, items, alternative prices, cancellation and the full store and register lifecycle |
| `qr`, `order` | [qr_recovery](../examples/qr_recovery.rs), [qr_full_refund](../examples/qr_full_refund.rs), [qr_refund](../examples/qr_refund.rs) | Lost replies, full and partial refunds, stale reads and payment links |
| `order`, `point`, `terminals` | [point](../examples/point.rs), [point_legacy](../examples/point_legacy.rs), [terminals](../examples/terminals.rs) | Virtual events, terminal cancellation, device intents, configuration and print actions |
| `order` | [checkout_api](../examples/checkout_api.rs), [checkout_pro_orders](../examples/checkout_pro_orders.rs), [vouchers](../examples/vouchers.rs) | Automatic Visa approval, recovery after HTTP 402, transaction changes, processing, [refund reconciliation after manual and automatic capture](flows.md#manual-capture-and-partial-refunds), split targets, hosted checkout and unpaid tickets |
| `preference`, `merchant_order` | [checkout_pro](../examples/checkout_pro.rs), [merchant_orders](../examples/merchant_orders.rs), [checkout_mode](../examples/checkout_mode.rs) | Creation, lookup, update, search, payment matching and conflicting environment signals |
| `payment`, `payment_refund` | [payment](../examples/payment.rs), [payments](../examples/payments.rs) | Serialization, search, pagination, updates, capture, cancellation and refunds |
| `user`, `identification_type`, `payment_method`, `installments` | [catalog](../examples/catalog.rs) | Seller, DNI, Visa quotes and a bounded read retry |
| `customer`, `customer_card`, `card_token` | [customers](../examples/customers.rs) | Profiles, search, tokens, both card interfaces and removal |
| `pre_approval_plan`, `pre_approval`, `invoice` | [subscriptions](../examples/subscriptions.rs) | Plans, agreements, pagination and recurring payments |
| `advanced_payment`, `disbursement_refund` | [marketplace](../examples/marketplace.rs) | Split disbursements, capture, release dates and refunds |
| `chargeback`, `oauth` | [chargebacks](../examples/chargebacks.rs), [oauth](../examples/oauth.rs) | Seller-specific and legacy queries, authorization URL, PKCE, grant and refresh |
| `webhook` | [webhook](../examples/webhook.rs), [webhook_axum](../examples/webhook_axum.rs) | Fixed and current clocks, signature binding, duplicate delivery and authenticated order lookup |

## Go 1.17.0

### [advancedpayment](../src/advanced_payment.rs)

| Go | Rust | Route or helper | Local test |
|---|---|---|---|
| `Create` | `create` | `POST /v1/advanced_payments` | [`advanced_payment_create`](../tests/wire.rs) |
| `Get` | `get` | `GET /v1/advanced_payments/{id}` | [`advanced_payment_get`](../tests/wire.rs) |
| `Search` | `search` | `GET /v1/advanced_payments/search` | [`advanced_payment_search`](../tests/wire.rs) |
| `Update` | `update` | `PUT /v1/advanced_payments/{id}` | [`advanced_payment_update`](../tests/wire.rs) |
| `Capture` | `capture` | `PUT /v1/advanced_payments/{id}` | [`advanced_payment_capture`](../tests/wire.rs) |
| `Cancel` | `cancel` | `PUT /v1/advanced_payments/{id}` | [`advanced_payment_cancel`](../tests/wire.rs) |
| `UpdateReleaseDate` | `update_release_date` | `POST /v1/advanced_payments/{id}/disburses` | [`advanced_payment_update_release_date`](../tests/wire.rs) |

### [cardtoken](../src/card_token.rs)

| Go | Rust | Route or helper | Local test |
|---|---|---|---|
| `Create` | `create` | `POST /v1/card_tokens` | [`card_token_create`](../tests/wire.rs) |
| `Get` | `get` | `GET /v1/card_tokens/{id}` | [`card_token_get`](../tests/wire.rs) |

### [chargeback](../src/chargeback.rs)

| Go | Rust | Route or helper | Local test |
|---|---|---|---|
| `Get` | `get` | `GET /v1/chargebacks/{id}` | [`chargeback_get`](../tests/wire.rs) |
| `Search` | `search` | `GET /v1/chargebacks/search` | [`chargeback_search`](../tests/wire.rs) |

For Argentina, use `client.chargeback().for_seller(seller_id)?` for both [search](https://www.mercadopago.com.ar/developers/es/reference/online-payments/checkout-api/chargebacks/search-chargebacks/get) and [case detail](https://www.mercadopago.com.ar/developers/es/reference/online-payments/checkout-api/chargebacks/get-chargeback/get). This view sends the authenticated seller's `X-Caller-Id` only on these reads. Supply a trusted seller ID and a positive `payment_id` for search. Pagination defaults to 10 cases at offset zero. The unscoped methods retain the legacy SDK behavior without that header. [Loopback tests](../tests/platform_flows.rs) cover both variants, grouped payments and a forbidden read.

### [customer](../src/customer.rs)

| Go | Rust | Route or helper | Local test |
|---|---|---|---|
| `Create` | `create` | `POST /v1/customers` | [`customer_create`](../tests/wire.rs) |
| `Search` | `search` | `GET /v1/customers/search` | [`customer_search`](../tests/wire.rs) |
| `SearchAll` | `search_all` | `GET /v1/customers/search` | [`customer_search_all`](../tests/wire.rs) |
| `Get` | `get` | `GET /v1/customers/{id}` | [`customer_get`](../tests/wire.rs) |
| `Update` | `update` | `PUT /v1/customers/{id}` | [`customer_update`](../tests/wire.rs) |
| `Delete` | `remove` | `DELETE /v1/customers/{id}` | [`customer_remove`](../tests/wire.rs) |

### [customercard](../src/customer_card.rs)

| Go | Rust | Route or helper | Local test |
|---|---|---|---|
| `Create` | `create` | `POST /v1/customers/{customer_id}/cards` | [`customer_card_create`](../tests/wire.rs) |
| `Get` | `get` | `GET /v1/customers/{customer_id}/cards/{card_id}` | [`customer_card_get`](../tests/wire.rs) |
| `Update` | `update` | `PUT /v1/customers/{customer_id}/cards/{card_id}` | [`customer_card_update`](../tests/wire.rs) |
| `Delete` | `remove` | `DELETE /v1/customers/{customer_id}/cards/{card_id}` | [`customer_card_remove`](../tests/wire.rs) |
| `List` | `list` | `GET /v1/customers/{customer_id}/cards` | [`customer_card_list`](../tests/wire.rs) |

### [disbursementrefund](../src/disbursement_refund.rs)

| Go | Rust | Route or helper | Local test |
|---|---|---|---|
| `ListAll` | `list_all` | `GET /v1/advanced_payments/{id}/refunds` | [`disbursement_refund_list_all`](../tests/wire.rs) |
| `CreateAll` | `create_all` | `POST /v1/advanced_payments/{id}/refunds` | [`disbursement_refund_create_all`](../tests/wire.rs) |
| `Create` | `create` | `POST /v1/advanced_payments/{id}/disbursements/{disbursement_id}/refunds` | [`disbursement_refund_create`](../tests/wire.rs) |

### [identificationtype](../src/identification_type.rs)

| Go | Rust | Route or helper | Local test |
|---|---|---|---|
| `List` | `list` | `GET /v1/identification_types` | [`identification_type_list`](../tests/wire.rs) |

### [invoice](../src/invoice.rs)

| Go | Rust | Route or helper | Local test |
|---|---|---|---|
| `Get` | `get` | `GET /authorized_payments/{id}` | [`invoice_get`](../tests/wire.rs) |
| `Search` | `search` | `GET /authorized_payments/search` | [`invoice_search`](../tests/wire.rs) |

### [merchantorder](../src/merchant_order.rs)

| Go | Rust | Route or helper | Local test |
|---|---|---|---|
| `Get` | `get` | `GET /merchant_orders/{id}` | [`merchant_order_get`](../tests/wire.rs) |
| `Search` | `search` | `GET /merchant_orders/search` | [`merchant_order_search`](../tests/wire.rs) |
| `Update` | `update` | `PUT /merchant_orders/{id}` | [`merchant_order_update`](../tests/wire.rs) |
| `Create` | `create` | `POST /merchant_orders` | [`merchant_order_create`](../tests/wire.rs) |

### [oauth](../src/oauth.rs)

| Go | Rust | Route or helper | Local test |
|---|---|---|---|
| `Create` | `create` | `POST /oauth/token` | [`oauth_create`](../tests/wire.rs) |
| `GetAuthorizationURL` | `url` | `LOCAL https://auth.mercadopago.com/authorization` | [`oauth_get_authorization_url`](../tests/wire.rs) |
| `Refresh` | `refresh` | `POST /oauth/token` | [`oauth_refresh`](../tests/wire.rs) |

### [order](../src/order.rs)

| Go | Rust | Route or helper | Local test |
|---|---|---|---|
| `Create` | `create` | `POST /v1/orders` | [`order_create`](../tests/wire.rs) |
| `Get` | `get` | `GET /v1/orders/{orderID}` | [`order_get`](../tests/wire.rs) |
| `Process` | `process` | `POST /v1/orders/{orderID}/process` | [`order_process`](../tests/wire.rs) |
| `Cancel` | `cancel` | `POST /v1/orders/{orderID}/cancel` | [`order_cancel`](../tests/wire.rs) |
| `Capture` | `capture` | `POST /v1/orders/{orderID}/capture` | [`order_capture`](../tests/wire.rs) |
| `Refund` | `refund` | `POST /v1/orders/{orderID}/refund` | [`order_refund`](../tests/wire.rs) |
| `CreateTransaction` | `create_transaction` | `POST /v1/orders/{orderID}/transactions` | [`order_create_transaction`](../tests/wire.rs) |
| `UpdateTransaction` | `update_transaction` | `PUT /v1/orders/{orderID}/transactions/{transactionID}` | [`order_update_transaction`](../tests/wire.rs) |
| `DeleteTransaction` | `delete_transaction` | `DELETE /v1/orders/{orderID}/transactions/{transactionID}` | [`order_delete_transaction`](../tests/wire.rs) |
| `Search` | `search` | `GET /v1/orders` | [`order_search`](../tests/wire.rs) |
| `SimulateStatus` | `events` | `POST /v1/orders/{orderID}/events` | [`order_events`](../tests/wire.rs) |

### [payment](../src/payment.rs)

| Go | Rust | Route or helper | Local test |
|---|---|---|---|
| `Create` | `create` | `POST /v1/payments` | [`payment_create`](../tests/wire.rs) |
| `Search` | `search` | `GET /v1/payments/search` | [`payment_search`](../tests/wire.rs) |
| `SearchAll` | `search_all` | `GET /v1/payments/search` | [`payment_search_all`](../tests/wire.rs) |
| `Get` | `get` | `GET /v1/payments/{id}` | [`payment_get`](../tests/wire.rs) |
| `Cancel` | `cancel` | `PUT /v1/payments/{id}` | [`payment_cancel`](../tests/wire.rs) |
| `Capture` | `capture` | `PUT /v1/payments/{id}` | [`payment_capture`](../tests/wire.rs) |
| `CaptureAmount` | `capture_amount` | `PUT /v1/payments/{id}` | [`payment_capture_amount`](../tests/go.rs) |
| `Update` | `update` | `PUT /v1/payments/{id}` | [`payment_update`](../tests/wire.rs) |

### [paymentmethod](../src/payment_method.rs)

| Go | Rust | Route or helper | Local test |
|---|---|---|---|
| `List` | `get` | `GET /v1/payment_methods` | [`payment_method_get`](../tests/wire.rs) |

### [point](../src/point.rs)

| Go | Rust | Route or helper | Local test |
|---|---|---|---|
| `Create` | `create_payment_intent` | `POST /point/integration-api/devices/{device_id}/payment-intents` | [`point_create_payment_intent`](../tests/wire.rs) |
| `Get` | `search_payment_intent` | `GET /point/integration-api/payment-intents/{payment_intent_id}` | [`point_search_payment_intent`](../tests/wire.rs) |
| `Cancel` | `cancel_payment_intent` | `DELETE /point/integration-api/devices/{device_id}/payment-intents/{payment_intent_id}` | [`point_cancel_payment_intent`](../tests/wire.rs) |
| `ListDevices` | `get_devices` | `GET /point/integration-api/devices` | [`point_get_devices`](../tests/wire.rs) |
| `UpdateOperatingMode` | `change_device_operating_mode` | `PATCH /point/integration-api/devices/{device_id}` | [`point_change_device_operating_mode`](../tests/wire.rs) |
| `GetPaymentIntentList` | `get_payment_intent_list` | `GET /point/integration-api/payment-intents/events` | [`point_get_payment_intent_list`](../tests/wire.rs) |
| `GetPaymentIntentStatus` | `get_payment_intent_status` | `GET /point/integration-api/payment-intents/{payment_intent_id}/events` | [`point_get_payment_intent_status`](../tests/wire.rs) |

### [preapproval](../src/pre_approval.rs)

| Go | Rust | Route or helper | Local test |
|---|---|---|---|
| `Create` | `create` | `POST /preapproval` | [`pre_approval_create`](../tests/wire.rs) |
| `Get` | `get` | `GET /preapproval/{id}` | [`pre_approval_get`](../tests/wire.rs) |
| `Update` | `update` | `PUT /preapproval/{id}` | [`pre_approval_update`](../tests/wire.rs) |
| `Search` | `search` | `GET /preapproval/search` | [`pre_approval_search`](../tests/wire.rs) |
| `SearchAll` | `search_all` | `GET /preapproval/search` | [`pre_approval_search_all`](../tests/go.rs) |

### [preapprovalplan](../src/pre_approval_plan.rs)

| Go | Rust | Route or helper | Local test |
|---|---|---|---|
| `Create` | `create` | `POST /preapproval_plan` | [`pre_approval_plan_create`](../tests/wire.rs) |
| `Get` | `get` | `GET /preapproval_plan/{id}` | [`pre_approval_plan_get`](../tests/wire.rs) |
| `Update` | `update` | `PUT /preapproval_plan/{id}` | [`pre_approval_plan_update`](../tests/wire.rs) |
| `Search` | `search` | `GET /preapproval_plan/search` | [`pre_approval_plan_search`](../tests/wire.rs) |
| `SearchAll` | `search_all` | `GET /preapproval_plan/search` | [`pre_approval_plan_search_all`](../tests/go.rs) |

### [preference](../src/preference.rs)

| Go | Rust | Route or helper | Local test |
|---|---|---|---|
| `Create` | `create` | `POST /checkout/preferences` | [`preference_create`](../tests/wire.rs) |
| `Get` | `get` | `GET /checkout/preferences/{id}` | [`preference_get`](../tests/wire.rs) |
| `Update` | `update` | `PUT /checkout/preferences/{id}` | [`preference_update`](../tests/wire.rs) |
| `Search` | `search` | `GET /checkout/preferences/search` | [`preference_search`](../tests/wire.rs) |

### [refund](../src/payment_refund.rs)

| Go | Rust | Route or helper | Local test |
|---|---|---|---|
| `Get` | `get` | `GET /v1/payments/{id}/refunds/{refund_id}` | [`payment_refund_get`](../tests/wire.rs) |
| `List` | `list` | `GET /v1/payments/{id}/refunds` | [`payment_refund_list`](../tests/wire.rs) |
| `Create` | `total` | `POST /v1/payments/{id}/refunds` | [`payment_refund_total`](../tests/wire.rs) |
| `CreatePartialRefund` | `create` | `POST /v1/payments/{id}/refunds` | [`payment_refund_create`](../tests/wire.rs) |

### [user](../src/user.rs)

| Go | Rust | Route or helper | Local test |
|---|---|---|---|
| `Get` | `get` | `GET /users/me` | [`user_get`](../tests/wire.rs) |

## Additional operations

| Client | Methods | Evidence |
|---|---|---|
| `order()` | `refund_split_total` refunds one participant in full | [Split refund tests](../tests/split_refund.rs) and [identifier formats](migration.md#orders-and-recurring-payments) |
| `order::Refund` | `online_partial` builds a Checkout API request for a single payment | [Request checks](../tests/safety.rs) and [HTTP 422 investigation](refund-422.md) |
| `qr()` | `create`, `get`, `cancel`, `refund` specialize Orders for Argentine QR | [QR contracts](qr.md) and [HTTP tests](../tests/qr.rs) |
| `qr()` | `create_store`, `get_store`, `search_stores`, `update_store`, `delete_store` | [Stores](../src/qr/stores.rs) and [HTTP tests](../tests/qr.rs) |
| `qr()` | `create_register`, `get_register`, `search_registers`, `update_register`, `delete_register` | [Registers](../src/qr/registers.rs) and [HTTP tests](../tests/qr.rs) |
| `terminals()` | `list`, `setup`, `create_action`, `get_action`, `cancel_action` | [Point](extensions.md) and [catalog tests](../tests/catalog.rs) |
| `installments()` | `get` | [Quote limitations](extensions.md) and [catalog tests](../tests/catalog.rs) |
| `webhook` | `Delivery::from_values`, `verify`, `verify_at`, `Notification::parse` | [Signing decisions](notifications.md), [vectors](../tests/webhook.rs) and [Checkout API test delivery](argentina-tests.md#signed-order-webhook-and-automatic-capture) |

Use explicit total or partial refund methods where a single Go method permits omitted amounts. Avoid retrying an unknown write. For the 82 supplemental Node entries, including card aliases, use the [compatibility inventory](node-coverage.json), [case classifications](node-coverage.md) and [differential evidence](differential.md).
