# Go 1.17.0 differential checks

We compared the [primary Go client](https://github.com/mercadopago/sdk-go/tree/a6faa108d825a51cbf18c7bfef6350cbc32d92fb) with the Rust library on arm64 macOS using Go 1.23.1 and Rust 1.100.1. All observations used synthetic fixtures. Go dispatched to a recording requester in memory. Rust sent actual HTTP requests to loopback. No credentials, account, provider service or terminal participated.

## Results

We exercised [all 81 operations](go.json) across 19 clients. The 80 HTTP requests covered 69 distinct method and path combinations. The remaining operation built the OAuth authorization URL locally. Methods, encoded paths, queries, JSON headers, supplied idempotency keys and the authorization URL agreed. Of 35 nonempty request bodies, 34 matched after normalization. **78 of 81 operations** agreed across all compared fields. The table explains the three exceptions.

All **28 extra search cases** matched. Ten search methods defaulted to limit 30 and offset 0. Four lazy iterators defaulted to limit 100 and offset 0. Each method also lowercased a mixed-case custom filter key while preserving the supplied value. All **nine additional payload cases** matched, including static, dynamic and hybrid QR orders.

**Subsequent change.** These results describe the original run. Cobrizo now enforces the Argentine [invoice search contract](https://www.mercadopago.com.ar/developers/es/reference/online-payments/subscriptions/authorized-payment-search/get). A search requires a charge, payment, subscription or payer ID and defaults to 12 results. The maximum is 15. The [current tests](../tests/recurring_flows.rs) cover the differences from Go's generic pagination.

| Operation | Observation | Rust decision |
|---|---|---|
| `oauth.Create`, `oauth.Refresh` | Go uses the configured value as both the bearer and the JSON client secret. | Supply the client secret explicitly and omit the bearer for exchanges. With the same synthetic client secret, both grant documents matched. |
| `preference.Create` | Go included `category_descriptor: {}` on a basic item whose optional descriptor was unset. | Omit the descriptor until supplied. The Go declaration uses a [non-pointer structure with omitempty](https://github.com/mercadopago/sdk-go/blob/a6faa108d825a51cbf18c7bfef6350cbc32d92fb/pkg/preference/request.go#L174-L207). |

The comparison includes the verb, encoded path or local authorization URL base, sorted decoded query pairs, normalized JSON body, absence of a body, JSON headers, bearer and caller-supplied idempotency key. It excludes generated transport IDs, platform tracking, product IDs, user agents, framing and header ordering. Empty JSON objects and absent bodies remain distinct. A successful comparison is evidence for a specific input. It cannot establish account eligibility, server acceptance or the handling of every response variant.

## Checkout mode decoding

We ran a separate synthetic comparison with Go 1.23.1 and the same pinned SDK. An in-memory requester returned each fixture to [Preferences search](https://github.com/mercadopago/sdk-go/blob/a6faa108d825a51cbf18c7bfef6350cbc32d92fb/pkg/preference/search_response.go) and [server card token](https://github.com/mercadopago/sdk-go/blob/a6faa108d825a51cbf18c7bfef6350cbc32d92fb/pkg/cardtoken/response.go) GET and create. All 18 Go outcomes matched decoding into a fresh result with `encoding/json`. These checks are separate from the request comparison above and do not exercise browser Fields.

| JSON for `live_mode` | Go SDK 1.17.0 | Cobrizo search row and server token |
|---|---|---|
| `true` or `false` | Supplied value | `Some(true)` or `Some(false)` |
| Omitted or `null` | `false` | `None` |
| String `"false"` | Decode error | Decode error |
| Duplicate key, `true` followed by `false` | `false` | Decode error |

We also passed 12 malformed JSON fixtures directly to Go's `encoding/json` with the pinned SDK response types. All 12 returned an array type error. The cases covered the seller, preference, server card token, direct payment, Payments page, pagination and result, order, order payment, integration data, transactions and QR payload. Some equivalent Rust decoders previously accepted a full positional list, including a boolean in the slot for `live_mode`. The [Checkout fixtures](../tests/checkout_compat.rs) and [QR fixtures](../tests/qr_receipt_shape.rs) now require named records along these paths. These were synthetic cases. We have no evidence of a positional response in the external runs.

The [Rust search tests](../tests/checkout_compat.rs) check the row even when the enclosing page carries an unrelated flag. The [server token tests](../tests/checkout_flows.rs) also cover an active token with unknown mode. Rust fixtures include the required token ID. Preserve the original JSON text when testing duplicate keys. Parsing into a map first loses that evidence. See the [Argentine observations](argentina-tests.md#checkout-environment-diagnostics) for the limits of this comparison.

## Orders pagination and customer records

On December 13, 2026, we used Go's `encoding/json` and the same pinned release with additional synthetic inputs. These are local decoder checks.

- Both [Go Orders](https://github.com/mercadopago/sdk-go/blob/a6faa108d825a51cbf18c7bfef6350cbc32d92fb/pkg/order/response.go#L500-L518) and [Rust Orders](../tests/node_variants.rs) preserved an empty list with total and total pages `"0"`, limit and offset `"1"`. The [Argentine search](argentina-tests.md#checkout-api-orders-search) was a separate Rust check.
- Go rejected all six positional arrays used in [the Rust customer tests](../tests/recurring_flows.rs). These cover the page, paging metadata, a customer inside a search result, a card embedded in a profile, and the two direct card response types.
- To compare duplicate keys, decode `{"id":"A","id":"B","live_mode":true,"live_mode":false}` directly from bytes. Go kept the second ID for [customers and embedded cards](https://github.com/mercadopago/sdk-go/blob/a6faa108d825a51cbf18c7bfef6350cbc32d92fb/pkg/customer/response.go) and [the dedicated card response](https://github.com/mercadopago/sdk-go/blob/a6faa108d825a51cbf18c7bfef6350cbc32d92fb/pkg/customercard/response.go). The customer and dedicated card types reported false. The Go embedded card type has no mode field. Rust rejects either repeated field in all three records. Decoding through an intermediate JSON map can discard duplicate keys before validation.

## Error and webhook checks

All 200 status classifications from HTTP 400 through 599 agreed after mapping [Go error types](https://github.com/mercadopago/sdk-go/blob/a6faa108d825a51cbf18c7bfef6350cbc32d92fb/pkg/mperror/typed_errors.go) to [Rust categories](../src/error.rs). To reproduce this check, compare the dynamic type from `mperror.BuildError` against `Failure::from_status`. Drop the Go suffix `Error` and map Idempotency to Conflict, ResourceLocked to Locked, RateLimit to RateLimited and the base Response to UnexpectedStatus. This checks classification only. Rust redacts error details and separately tracks indeterminate writes.

Of 18 synthetic webhook checks, 13 agreed. They covered seconds and milliseconds, missing manifest fields, the tolerance boundary, stale and future deliveries, malformed and missing signatures, a changed digest, and multiple signature versions. The five differences follow the [documented signing and ambiguity rules](notifications.md).

- With an uppercase incoming data ID, Rust accepted the signature for the lowercase canonical ID and rejected a signature computed over the original uppercase ID. [Go](https://github.com/mercadopago/sdk-go/blob/a6faa108d825a51cbf18c7bfef6350cbc32d92fb/pkg/webhook/webhook.go) made the opposite decisions.
- Rust rejected a repeated timestamp, a repeated v1 hash and a space-padded data ID. Go accepted each sample, taking the last value of repeated fields and trimming the ID.

These are local verification experiments. They say nothing about which signatures a specific product will deliver.

## Reproducing the observations

The cross-language harness is intentionally disposable. Keep it in a separate directory. The [wire tests](../tests/wire.rs), [Go-specific regressions](../tests/go.rs) and [webhook vectors](../tests/webhook.rs) stay in this repository.

1. Pin the Go module using a local replacement for the exact commit. Verify its dependencies against `go.sum`, then run with `GOPROXY=off`. Create an in-memory `requester.Requester` with `config.WithHTTPClient`, assert the injected requester was retained and install a fail-on-use default HTTP transport. Omit timeout and retry overrides. At this revision [config.New](https://github.com/mercadopago/sdk-go/blob/a6faa108d825a51cbf18c7bfef6350cbc32d92fb/pkg/config/config.go) replaces a custom requester if either value is positive.
2. Construct each of the 19 public clients. Enumerate the exported methods of the concrete values, including [EventsClient.SimulateStatus](https://github.com/mercadopago/sdk-go/blob/a6faa108d825a51cbf18c7bfef6350cbc32d92fb/pkg/order/events.go). Invoke typed methods with a context carrying the fixed synthetic test key. Advance each iterator once. Return JSON objects, empty arrays for lists, one result with paging for iterators and HTTP 204 for deletion of an order transaction and Point status simulation. Assert one intercepted HTTP request per non-local call. The OAuth URL helper performs no I/O.
3. In an isolated Cargo test project, reference the Rust library by path. Adapt the public wire cases to common inputs shared by the two SDKs. Use numeric IDs 42 and 17 for integer API arguments. Use `A/42` and `B#17` for string IDs, retaining escapes during comparison. Use the existing order and payment fixtures for partial captures, refunds, transaction updates, checkout items and release dates. Compare card token expiration fields, a token update for a saved card, a new customer first name, capture on payment update, an updated plan reason, and explicit Point event dates. Omit the extra client ID from the two Rust grant bodies for this test.
4. Inspect actual loopback requests in the Rust fixture helper and the HTTP requests received by the Go requester. Hash the compact key-sorted JSON document and sorted query-pair list with SHA-256 separately. Preserve array order and scalar types. Use small decimal samples that round-trip under Go's numeric representation. Compare header presence and expected values in memory. Record no raw credentials, request headers or payment documents.
5. Exercise each search with offset 1 and limit 7, then separately with no inputs and with a mixed-case custom filter whose value contains a plus sign, a space and a slash. Repeat on lazy iterators. For current invoice comparisons, include `payer_id=42` on both sides and specify the same limit. Check unfiltered requests separately for local rejection in Rust. For additional payloads use the three [QR modes](../tests/qr.rs), a full order refund without a body, two split refunds using different recipient types, a failed debit-card Point simulation, a payment with nested network data and a transaction update containing only a financial institution in the payment method.
6. For signatures, sign the same synthetic manifests independently with Python HMAC-SHA256, pin the receipt clock and use a 60-second tolerance in both implementations. Compare accept/reject outcomes. A valid signature does not establish payment status.

Run the retained local regressions with `cargo test --locked --test go --test wire --test webhook`. For the secondary SDK, see [the Node comparison](differential.md).
