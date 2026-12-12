# Complementary Node.js coverage

Go is the primary reference for Cobrizo. The [Node.js 3.7.0 inventory](upstream.json) adds another view of order variants, request options, error handling and webhook verification. The [coverage map](node-coverage.json) links all 82 public operations and 249 upstream case IDs to Rust tests. It also maps the 38 runtime exports, the type-only export, configuration, HTTP error categories and six signature failures.

Join the two JSON files on `operations[].id` or `tests[].id`. Each `file` is relative to the repository root and `test` names a Rust function. Several cases share one fixture. The [endpoint tests](../tests/wire.rs) exercise 81 HTTP calls on loopback and one locally built OAuth URL. See the [separate comparison](differential.md) for cross-language observations.

| Case status | Count | Evidence |
|---|---:|---|
| `local` | 79 | A synthetic Rust test checks the specific behavior or field. |
| `wire` | 43 | A representative request checks the operation, or a local URL check covers OAuth. Individual payload fields and response assertions may differ. |
| `partial` | 32 | The note identifies a narrower check, often an endpoint test with shared option handling. |
| `different` | 36 | The note describes an explicit Rust policy or API difference. |
| `external-unrun` | 59 | The Node end-to-end case was never run here. The Rust link gives only a local counterpart. |

These counts describe traceability. They cannot establish payment acceptance, a completed 3DS challenge, product eligibility or country support. The [additional fixtures](../tests/node_variants.rs) exercise serialization and decoding, including Checkout Pro, Point, cash-outs, split refunds, transaction updates and stored credentials. They do not prescribe valid combinations for a seller. Use the [Argentina QR guide](qr.md) for the narrower purchase flow.

## Differences to check when migrating

- The client uses Go collection paths without trailing slashes, a 10-second attempt timeout, and JSON with a UTF-8 charset. A full payment refund sends no body. A partial refund requires an amount.
- Persist the key for each write. The SDK never generates a key or replays a write. Reads can opt into bounded retries. Option overrides create an isolated client view. The transport omits the seller bearer on OAuth grants and uses its own user agent.
- Single-page searches with Go pagination default to 30 results at offset zero. Lazy cursors default to 100 and honor a positive caller limit.
- Match `Error::Request` by `Failure` and optional status. A callback receives selected response metadata. Raw server error text and arbitrary headers stay outside the public result. See [signature verification](notifications.md) for canonical IDs, timestamp handling and ambiguous fields.

Run the mapped suites with synthetic credentials and loopback listeners. Cargo needs the locked dependencies cached for offline runs.

```sh
cargo test --locked --offline --lib --test wire --test node_variants --test safety --test webhook --test qr --test values
```
