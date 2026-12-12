# Migrate from the Go or Node.js SDK

Start with [the local order](../examples/qr.rs) and [the in-memory payment](../examples/payment.rs). They need no provider access. The crate is an unpublished path dependency called `cobrizo`. See the [application setup](../README.md) and [complete operation index](coverage.md).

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

## Rehearse a migration

Run these commands from the checkout. The first two commands demonstrate the different JSON forms. The tests exercise the corresponding operations and recovery paths against a local HTTP server.

```sh
cargo run --locked --example payment
cargo run --locked --example qr
cargo test --locked --test go --test go_models --test wire --test safety
```

Before switching a consumer, compare saved synthetic request fixtures, including exact types, product eligibility and keys. Keep pending intents under a single writer during cutover. Reconcile them with the original seller and reference. Never send a second live payment for comparison.

The prerelease working name in early local commits predates Cobrizo. Existing local consumers should use `cobrizo` in Cargo and Rust imports and `COBRIZO_TEST_` for the optional readback configuration. The checkout directory can remain `mercadopago-rs`.
