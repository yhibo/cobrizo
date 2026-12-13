# Porting the Mercado Pago server SDK

[Operation index](docs/coverage.md) · [Go evidence](docs/go.md) · [Migration](docs/migration.md) · [Verification](docs/verification.md)

## Scope and sources

The primary reference is [Go 1.17.0 at a6faa108](https://github.com/mercadopago/sdk-go/tree/a6faa108d825a51cbf18c7bfef6350cbc32d92fb), dated 2026-12-11. Its typed server interfaces cover 19 resource packages, including subscription cursors and a separate Point simulation interface. This pin is explicit because resolving the module by latest can select an earlier version. [Node.js 3.7.0 at 5215c03d](https://github.com/mercadopago/sdk-nodejs/tree/5215c03d77573ca6ae746ced6a3faab48ad299a3) adds a useful compatibility target, including card aliases. See the [seven-language survey](docs/upstream.md).

Use the [product reference](https://www.mercadopago.com.ar/developers/es/reference) and [MLA OpenAPI snapshot](https://github.com/mercadopago/openapi/blob/4bf7b8751434d29f5a1d9a2dfe498c69ce50d3cb/by-site/MLA/spec3.yaml) for the wire contract. The snapshot predates the client pins. Site lists, live product availability and acceptance by an individual seller are different questions. [Country evidence](docs/compatibility.md) and [extensions](docs/extensions.md) document gaps. The project excludes hosted services, application storage and business rules, browser widgets, mobile UI and unrelated OpenAPI families.

## Decisions and tests

| Question | Decision and evidence | Remaining constraint |
|---|---|---|
| Which behavior wins when clients differ? | Use the Go paths, JSON headers, ten-second attempt timeout, bodyless total payment refund and default search parameters. Compare [Go](docs/go-differential.md) and [Node](docs/differential.md). | No automatic fallback to another spelling of a write. |
| How should money travel? | Orders use `Amount` strings. Payments use `NumberAmount` numeric tokens. [Parser tests](tests/values.rs) exercise exact scale, large numbers and disguised scalar objects. | Plain unsigned decimal text only, up to 128 bytes. Equality preserves scale. Currency and site rules still apply. |
| Can a write be replayed? | Keyed writes require a caller-supplied key. Disable redirects and transport retries. [Safety tests](tests/safety.rs) exercise collisions, response loss, concurrency and isolation. | A local key cannot guarantee deduplication by an endpoint. Reconcile ambiguous writes. |
| What happens to partial input? | `Field` separates omission, null and replacement in updates. Typed partial refunds require positive amounts, and total operations are explicit. | Product rules determine which fields may be cleared. Avoid nonempty but incomplete requests. |
| How do searches behave? | Lowercase extra filters, prefer typed fields, normally send limit 30 and offset 0. [Invoice searches](src/invoice.rs) require an ID and default to 12. [Seller-scoped chargeback searches](src/chargeback.rs) default to 10. [Four lazy cursors](src/pagination.rs) default to 100, advance by actual results and stop on empty pages or a known total. | Supply an application deadline and a maximum result count for changing result sets. |
| How are errors observed? | [Failure categories](src/error.rs) retain HTTP status, sanitized request ID, numeric throttling delay and write uncertainty. Raw server errors, arbitrary response headers and URL-bearing transport errors stay private. | An accepted response with an unknown status needs reconciliation. |
| Can notifications be trusted? | Use a separate [signature verifier](docs/notifications.md) with unambiguous headers, a mandatory window and authenticated resource retrieval. | QR signature applicability needs an actual isolated delivery. Point simulation does not settle it. |
| How is credential use constrained? | One pool per account, isolated [options](src/client.rs), loopback-only test construction, a separate OAuth grant client and no bearer on grant exchange. | Hosted use requires independent verification of credentials, seller, application and environment. |

These choices incorporate independent engineering review. They do not imply owner review of the code or provider certification. A local method mapping records the tested contract, with explicit differences and unexecuted external cases. It cannot certify every field combination.

## Rust implementation

- Use a Tokio runtime with time and networking. `reqwest` provides pooling, URL encoding, per-attempt deadlines and streaming body reads. The transport checks the response limit of 8 MiB incrementally and retains no untrusted error body. Test with a real loopback socket instead of exposing an arbitrary credential-bearing host override.
- `rustls-no-provider` lets the SDK supply an explicit rustls config using AWS-LC and bundled WebPKI roots without changing global process settings. AWS-LC has a native build cost. Ring offers a smaller alternative in some environments, but would require separate provider selection and testing. No second provider switching feature is offered. Check the resolved graph in the final application. TLS support is independent of webhook HMAC-SHA256.
- RustCrypto HMAC verifies decoded tags in constant time. A standard `SystemTime` plus `Duration` window and deterministic injected clock suffice for signatures. Preserve offset-bearing provider timestamps as wire strings. There is no calendar arithmetic to justify Jiff or another date library.
- Serde's raw JSON and arbitrary precision features distinguish decimal strings and numbers and preserve the original digits. Optional fields and open-ended status strings tolerate new response members. Flexible metadata stays JSON where the provider permits arbitrary application data. The SDK neither persists nor logs it.
- `url` builds and escapes URLs. `base64` supports Point print payloads. `rand` supplies optional read jitter. No database, application framework, global configuration singleton or hosted proxy is required.
- Go context cancellation becomes dropping a future. A requester interface is replaced by local HTTP fixtures. Node callbacks, iterators and classes map to isolated options, async cursors and typed errors. Go interfaces for Order events share the same Rust resource. See the two inventories for details.

## Updating a pin

Verify the new package against its tagged commit and license. Recount public methods, supporting types, tests and aliases. Diff requests in an isolated harness with no provider network access. Preserve a minimal synthetic regression for each meaningful discrepancy. Update the inventories, run the [checks](docs/verification.md) and retain any open question in the [ledger](docs/progress.md).
