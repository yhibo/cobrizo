# Argentine QR integration

The first local QR checkpoint is `a9f5c379b92d189f3f000b03b417b430654bd735` in the independent checkout. That checkpoint predates the final package name. Use `6ebfe94` or a reviewed later tip for the Go-compatible client, the [loopback example](../examples/qr.rs) and the [contract notes](qr.md). The unpublished crate is `cobrizo` 0.1.0, imported as `cobrizo`. No optional features are needed. Use Rust 1.90+, a native C toolchain and Tokio with networking and timers.

```toml
[dependencies]
cobrizo = { path = "../cobrizo" }
tokio = { version = "1", features = ["macros", "rt-multi-thread", "net", "io-util"] }
```

1. In the SDK checkout run `cargo run --locked --example qr` and `cargo test --locked --test qr --test webhook`. They use synthetic data. The example makes a create and an authenticated read on loopback.
2. For a separately confirmed test integration use one pooled client per seller. Verify the seller, store and register association. Store numeric IDs for administration and the external register ID for orders. The QR API lives under `client.qr()`.
3. Create a unique external reference and persist the order intent, exact ARS amount, payload and write key before dispatch. Build `qr::CreateOrder` with items and `Mode::Static`, `Dynamic` or `Hybrid`. Save both the order ID and payment ID. Render a returned dynamic payload unchanged. Never log it.
4. Verify signed events using [the notification guide](notifications.md). Bind the resource to a known order. Retrieve it with `get` and compare seller, reference, IDs, currency, total, credited payment and refund state. Treat missing or novel states as unresolved. Never infer settlement from the notification or the scan.
5. Use `cancel` only after an authenticated read confirms the order is still `created`. For refunds distinguish `Refund::Full` from `Refund::Partial { payment_id, amount }`. Each new operation needs its own persisted key. Reconcile the refund result with authenticated reads. A previously processed order can already have a partial refund.
6. A timeout, lost response, conflict, task cancellation or process exit can leave a write pending. Preserve the original intent and key. If the order ID is missing, search by reference and date with `client.order().search` on the full SDK tip. Resolve ambiguity before any new write. Never automatically replace a key.

Try the [lost create reply](../examples/qr_recovery.rs) and [partial refund](../examples/qr_refund.rs) examples with the [local recovery guide](qr.md#recovery-and-limits). The tests deliberately drop replies, return stale data and check for ambiguous matches.

The first checkpoint passed 16 local QR tests and 22 webhook tests. A [subsequent Argentine sandbox run](argentina-tests.md) verified the test seller, setup, QR order creation, replay, recovery and cancellation. Two [mobile purchases with dynamic QR](argentina-tests.md#mobile-qr-purchase) passed the full-price accreditation check. Show the itemized receipt from the saved cart. The [buyer’s Activity view](argentina-tests.md#multiline-description-after-payment) omitted those lines in the second test. We also verified a [hybrid purchase with the register QR](argentina-tests.md#hybrid-purchase-with-the-register-qr). A [full QR refund](argentina-tests.md#full-refund-of-a-dynamic-qr-order) returned HTTP 201 and remained in `processing` for three reads before a later GET confirmed `processed`. Keep the refund ID and reconcile by GET. Payments with `mode=static`, signed delivery and partial refunds remain open. The Point event simulator cannot verify QR. The consuming application owns persistence, concurrency control and final fulfillment.
