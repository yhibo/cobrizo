# Offline comparison with the Node.js SDK

The [Node inventory](upstream.json) pins this complementary comparison. The evidence here covers Node.js 3.7.0 only. We ran its npm distribution under Node 26.13.1 and the local Rust SDK through a separate path-dependent project on arm64 macOS with Rust 1.100.1. Every input was synthetic. The Rust transport connected to ephemeral IPv4 loopback listeners. The JavaScript process had no network permission and used an in-memory fetch replacement. There was no provider account, terminal, transaction or customer involved.

## Scope and observations

All **82 Node client methods** ran, consisting of 81 HTTP calls and one local authorization URL. All 82 Rust fixture tests passed. The two clients agreed on the HTTP method, JSON media type and caller-supplied idempotency behavior for this set. All 35 bodies present in both clients matched, including decimal strings for Orders, numeric amounts for Payments and explicit nulls on updates. One additional Node request had an empty JSON object where Rust sent no body.

Across the compared dimensions, 73 cases agreed. Nine operations had deliberate differences. See the [primary Go comparison](go-differential.md) for the behavior adopted by Rust.

| Methods | Node 3.7.0 | Rust 0.1.0 | Rationale |
|---|---|---|---|
| Customer.searchAll and Payment.searchAll | Uses limit 100 even when given 7 | Uses limit 7 and keeps offset 1 | Respect the caller's page bound. Both helpers default to 100. |
| OAuth.create and OAuth.refresh | Adds the configured bearer | Omits the bearer | Exchange client credentials without also transmitting an unrelated access token. The JSON grants matched. |
| Preference.create, PreApproval.create, PreApprovalPlan.create and PaymentRefund.list | Includes a trailing slash | Omits the trailing slash | Follow the Go routes directly, without redirect handling. |
| PaymentRefund.total | Sends an empty JSON object | Omits the body | Use the explicit Go full-refund request shape. |

All **11 additional variants** in step 5 agreed, including the optional terminal cancellation header. This also exercised Rust response decoding of network and financial institution identifiers.

In a separate two-call isolation experiment, the second Node client inherited both the first request's idempotency key and its session header. The Rust client required its own second key and did not inherit the session header from the isolated view. See the [concurrent Rust regression](../tests/safety.rs) and [Node's option assignment](https://github.com/mercadopago/sdk-nodejs/blob/5215c03d77573ca6ae746ced6a3faab48ad299a3/src/clients/order/index.ts#L124-L125).

The comparison measured request semantics. The media-type check ignores the extra UTF-8 charset parameter sent by Rust. It excluded the Node-specific product ID, tracking header, user agent, transport framing, header order and JSON key order. The query comparison sorted decoded pairs without collapsing duplicates. Exact path encoding and trailing slashes remained significant. Each client used its own return fixture. Rust checked its parsed results locally. The comparison does not imply matching response behavior for all fields, valid payment scenarios for every product, or acceptance by an external API.

## Reproduction protocol

Keep the comparison program and temporary project outside this repository. The Rust fixtures remain runnable with `cargo test --locked --test wire`. The cross-language experiment requires separate instrumentation.

1. Use the [source verification procedure](upstream.md) to extract the verified npm archive into a temporary directory. The package has no runtime dependencies. Use an environment without credentials and Node's permission model with file read access only. Replace global fetch before invoking any method. Set a fresh config per case, the same synthetic access token and idempotency key as [wire.rs](../tests/wire.rs), and zero retries. Return a JSON result object with one result and total metadata for paged calls. Return 204 for the two bodyless success fixtures.
2. In an isolated Cargo package, add this repository as a path dependency, plus Tokio, serde_json, url and sha2 with the same features as the SDK tests. Copy [wire.rs](../tests/wire.rs) and [the loopback helper](../tests/common/mod.rs). Instrument the shared request assertion in the copy before performing its original checks. Also inspect the locally built OAuth URL. Join test and operation names by lowercasing and removing punctuation and underscores. Require a unique match for each row.
3. Pass the input values in each Rust test to the corresponding public Node method independently. Use `A/42` and `B#17` in the first and second ID slots. Use nested options for the Point device and event-list filters. Pass update documents in the named request arguments for preferences and plans. Supply the numeric capture amount and release time as method arguments. Leave grant type and cancellation fields to their SDK helpers. Advance each search iterator once. Check there is exactly one fetch per non-local method.
4. Compare the HTTP method, encoded path, decoded query, body and the presence of the expected bearer, idempotency and JSON media type. Compare scheme and authority too for the local authorization URL. Compute SHA-256 in each process on the compact, recursively key-sorted JSON body and separately on the sorted query pairs. Keep array order, string amounts, numeric amounts, explicit nulls and body absence distinct. Use synthetic, small numeric literals that round-trip in both runtimes. Never persist header contents or raw payment documents. See [the value tests](../tests/values.rs) for exact-decimal checks outside this sample.
5. For additional cases, replay the three [QR create fixtures](../tests/qr.rs) against Node Order.create. Exercise one split receiver and one participant refund, an omitted Order.refund body, terminal cancellation opt-in, a failed debit-card simulation, an omitted capture amount, nested payment network identifiers and an order transaction update specifying a financial institution. Check the terminal override is confined to the requested call.
6. Separately share a configuration between order cancellation with request-specific options and payment cancellation with no overrides. Compare against an isolated Rust options view followed by its parent and a distinct second intent key.

The fixture tokens and test key are local stand-ins. Never reuse a test key across distinct real intents.

## Orders and payment expansion

On December 13, 2026 we checked ten additional requests from the verified npm package with synthetic data, fresh clients, retries disabled and an in-memory fetch replacement. These observations are separate from the method counts above.

| Request | Observed in Node 3.7.0 | Rust coverage |
|---|---|---|
| Three Orders searches | Sent the supplied dates, page parameters or offset parameters without adding the other pagination scheme. | [Orders queries](../tests/node_variants.rs) omit automatic offset and limit when a page parameter is present. Cobrizo keeps Go defaults when no pagination is supplied. |
| Six Orders refunds | A single split with a UUID or decimal string as `receiver_id`, or a numeric `user_id`, could omit the amount. Two partial cases included `"amount":"2.00"`. A whole-order refund omitted the body. | [Single-participant tests](../tests/split_refund.rs) keep an explicit target even when the amount is absent. |
| One Payments create | The request used `X-Expand-Responde-Nodes`. | [Payment expansion](../tests/expanded_payment.rs) checks the documented `X-Expand-Response-Nodes` spelling and preserves both response formats. |

The comparison checks serialization. It cannot establish merchant eligibility, a processor response or payment approval.
