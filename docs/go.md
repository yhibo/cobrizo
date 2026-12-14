# Go compatibility reference

[Coverage matrix](coverage.md) · [Operation and model inventory](go.json) · [Rust tests](../tests) · [Node comparison](upstream.md)

The official [Mercado Pago Go SDK release 1.17.0](https://github.com/mercadopago/sdk-go/releases/tag/1.17.0) is the primary reference for this port. Its [pinned source](https://github.com/mercadopago/sdk-go/tree/a6faa108d825a51cbf18c7bfef6350cbc32d92fb/pkg) defines the operations, request and response shapes, and behavior being compared. The Node SDK supplies additional cases. A matching HTTP exchange alone cannot establish whether a seller, country or payment product has access.

## Pin the right release

The Git tag is `1.17.0`. On 2026-12-12 the public Go proxy resolved `@latest` to `v1.14.0` and returned 404 for `@v1.17.0`. [Go module versions](https://go.dev/ref/mod#versions) use a leading `v`. Resolving the release commit produced the following module identity.

| Property | Verified value |
| --- | --- |
| Module | `github.com/mercadopago/sdk-go` |
| Commit | `a6faa108d825a51cbf18c7bfef6350cbc32d92fb` |
| Pseudo-version | `v0.0.0-20261211163636-a6faa108d825` |
| Module sum | `h1:7oafhmzwEF5s87lBNh7zMULc/Bt1Ht76zgYaiiI4ZTI=` |
| Minimum Go version | 1.23.0, according to [go.mod](https://github.com/mercadopago/sdk-go/blob/a6faa108d825a51cbf18c7bfef6350cbc32d92fb/go.mod) |

The resolved module and the tagged checkout matched byte for byte across 286 files, including all 116 files under `pkg/`. The inventory also records the `go.mod` sum. Pin the commit when updating the comparison.

## Surface and verification

There are **81 resource operations**. The 19 public `Client` interfaces declare 80. The [Orders extension](https://github.com/mercadopago/sdk-go/blob/a6faa108d825a51cbf18c7bfef6350cbc32d92fb/pkg/order/events.go) adds `EventsClient.SimulateStatus`, exposed through the same concrete Go client. One operation constructs an OAuth URL locally. The other 80 map to 69 distinct method and path pairs. Several helpers share an endpoint, including page iteration, both OAuth grants and full or partial capture.

| Go package | Rust module | Operations | Particulars |
| --- | --- | ---: | --- |
| `order` | [order](../src/order.rs) | 11 | `SimulateStatus` maps to `events` for Point tests. [QR Orders](qr.md) use the ordinary Orders endpoints. |
| `payment` | [payment](../src/payment.rs) | 8 | `CaptureAmount` maps to `capture_amount`. |
| `refund` | [payment_refund](../src/payment_refund.rs) | 4 | `Create` maps to `total`, `CreatePartialRefund` to `create`. |
| `advancedpayment` | [advanced_payment](../src/advanced_payment.rs) | 7 | Includes disbursement release dates. |
| `disbursementrefund` | [disbursement_refund](../src/disbursement_refund.rs) | 3 | Includes the bare array returned by `ListAll`. |
| `merchantorder` | [merchant_order](../src/merchant_order.rs) | 4 | Separate legacy resource. |
| `point` | [point](../src/point.rs) | 7 | Device operations and legacy payment intents. |
| `preference` | [preference](../src/preference.rs) | 4 | Checkout preferences. |
| `preapproval` | [pre_approval](../src/pre_approval.rs) | 5 | Includes `search_all`. |
| `preapprovalplan` | [pre_approval_plan](../src/pre_approval_plan.rs) | 5 | Includes `search_all`. |
| `invoice` | [invoice](../src/invoice.rs) | 2 | Authorized payments. |
| `customer` | [customer](../src/customer.rs) | 6 | `Delete` maps to `remove`. Four Rust card aliases are counted separately from Go. |
| `customercard` | [customer_card](../src/customer_card.rs) | 5 | `Delete` maps to `remove`. |
| `cardtoken` | [card_token](../src/card_token.rs) | 2 | Uses synthetic cardholder metadata in model tests. |
| `chargeback` | [chargeback](../src/chargeback.rs) | 2 | Get and search. |
| `identificationtype` | [identification_type](../src/identification_type.rs) | 1 | List. |
| `paymentmethod` | [payment_method](../src/payment_method.rs) | 1 | `List` maps to `get`. |
| `user` | [user](../src/user.rs) | 1 | Authenticated user. |
| `oauth` | [oauth](../src/oauth.rs) | 3 | Two token grants and `Authorization::url`. |

### How to read the inventory

[go.json](go.json) indexes public declarations under `pkg/<package>`, excluding test fixtures and internal packages from the API count. Follow `source` relative to the pinned repository. An operation ID uses the package and method. Its `rust`, `test_file` and `test` identify a Rust entry point and one local test. The [wire suite](../tests/wire.rs) and [Go regressions](../tests/go.rs) together cover these entry points. Go has no dedicated top-level unit test for `preapprovalplan.SearchAll`.

- **Types** list 430 public declarations, including 406 structs with 1,973 explicitly named exported fields. Each field maps its JSON key, or its Go name when untagged, to its Go type. The `omitempty` marker records serialization tags. Embedded error bases are recorded separately. Rust references identify where the corresponding data or behavior lives. One Go type can feed several Rust request, update or response types.
- **Support** records another 64 exported functions, methods and constants. These include client constructors, search helpers, options, errors and webhook verification. A null Rust reference identifies a Go-only customization or accessor. The lower-level `requester.Requester` transport contract is listed with the interfaces.
- **Tests** include 132 top-level Go unit tests and 22 external integration tests. A unit result is the observed Go result. A Rust link identifies the same operation (`operation`), a relevant scenario (`related`) or a deliberate difference (`different`). Three `go-specific` tests concern request reconstruction, closing Go response bodies and a nil error factory argument. The `external` entries carry an `integration/` prefix and were only inventoried. Test links do not assert identical subtests, branch coverage or live transactions.

## Behavior to account for when migrating

**Request bodies.** The comparison starts from the Go method inputs and results and follows nested JSON tags, including arrays. It treats the order event interface, operation-specific bodies and search query objects separately. The Go structs `order.PayerAddress`, `order.TravelRouteRequest` and `order.RefundReferenceResponse` are standalone declarations. The pinned resource models use other declarations or scalar lists in those positions. No Rust struct is required solely for those three names.

Rust uses decimal types for money and distinguishes omission, explicit zero and explicit null where supported by updates. The SDK derives the OAuth grant and the fixed body fields of capture and cancellation helpers. Selecting a refund split requires a single receiver or user target. [Model tests](../tests/go_models.rs) exercise masked payment expiration dates, numeric and textual IDs, counter-currency objects, exact amounts and subscription fields. A masked expiration value is absent after decoding. Item quantity and unit price may be normalized to numbers. The inventory compares schemas. Equivalent values can serialize to different bytes.

**Search.** Ordinary searches use a limit of 30 and an offset of zero by default. The SDK lowercases custom filter names and rejects unsafe keys. Payment, customer, subscription and plan searches have a [lazy cursor](../src/pagination.rs) corresponding to [Go pagination](https://github.com/mercadopago/sdk-go/blob/a6faa108d825a51cbf18c7bfef6350cbc32d92fb/pkg/internal/pagination/iterator.go). It defaults to 100 per page, advances by the actual page length and stops on an empty page or the reported total. Use `next().await` to pull an item. Dropping the cursor stops subsequent reads.

**Subscription charges.** [Invoice search](https://www.mercadopago.com.ar/developers/es/reference/online-payments/subscriptions/authorized-payment-search/get) has a smaller page size. Cobrizo defaults to 12 results and rejects explicit limits outside 1–15. Supply at least one of `id`, `payment_id`, `payer_id` or `preapproval_id`. These rules apply to the final query after merging custom filters with typed fields. A processed invoice can also mean that charge attempts ran out. Check its linked payment before treating a charge as approved. See the [recurring payment tests](../tests/recurring_flows.rs).

**Response fields.** The [subscription](https://www.mercadopago.com.ar/developers/es/reference/online-payments/subscriptions/get-preapproval/get) and [charge](https://www.mercadopago.com.ar/developers/es/reference/online-payments/subscriptions/get-authorized-payment/get) examples show numeric external references. Cobrizo accepts text or unsigned integers and keeps the digits as text. The same rule covers the [saved card](https://www.mercadopago.com.ar/developers/es/reference/online-payments/checkout-api/cards/save-card/post) digit fragments, user ID and identification number, plus the [customer's default card](https://www.mercadopago.com.ar/developers/es/reference/online-payments/checkout-api/customers/search-customer/get). A customer response containing `"cards":[{}]` leaves card details unavailable (`None`). An empty array stays empty. Call `customer().list_cards` for the current list.

**Options and transport.** [Go configuration](https://github.com/mercadopago/sdk-go/blob/a6faa108d825a51cbf18c7bfef6350cbc32d92fb/pkg/config/config.go) can supply a requester. In this revision, setting a positive timeout or retry count rebuilds the default requester even when a custom requester was supplied. Rust exposes a pooled [Client](../src/client.rs), isolated `with_options` views and a loopback constructor. The public Rust boundary excludes arbitrary transports and remote base URLs. Platform, integrator, corporation and expansion options are supported. Cobrizo sends `X-Expand-Response-Nodes` per the [Argentine recurring charges guide](https://www.mercadopago.com.ar/developers/es/docs/automatic-payments/recurring-charges). Both pinned SDKs spell the header `X-Expand-Responde-Nodes`. Go-specific tracking values and automatic request IDs are outside this contract.

**Idempotency and retries.** [Go HTTP handling](https://github.com/mercadopago/sdk-go/blob/a6faa108d825a51cbf18c7bfef6350cbc32d92fb/pkg/internal/httpclient/helper.go) generates a UUID for writes without a context key. Rust requires an explicit `IdempotencyKey` for the mapped writes. Persist it with the intended payload before sending. The additional QR store operations have no documented idempotency key. Reconcile by external reference and owner. Reconcile an uncertain outcome before deciding whether to submit again. The [Go default requester](https://github.com/mercadopago/sdk-go/blob/a6faa108d825a51cbf18c7bfef6350cbc32d92fb/pkg/internal/defaultrequester/default_requester.go) has a ten-second timeout, three retries and a two-second backoff. Its retry logic includes transport errors and statuses 429, 500, 502, 503 and 504 without a method restriction. A zero retry count retains the Go default. Rust starts with retries disabled. [ReadRetry](../src/retry.rs) applies only to GET requests.

**Authentication and errors.** The [Go OAuth client](https://github.com/mercadopago/sdk-go/blob/a6faa108d825a51cbf18c7bfef6350cbc32d92fb/pkg/oauth/client.go) uses the configured access token as its grant secret. Rust keeps the OAuth secret separate and omits bearer authentication on token grants. [Typed Go HTTP errors](https://github.com/mercadopago/sdk-go/blob/a6faa108d825a51cbf18c7bfef6350cbc32d92fb/pkg/mperror/typed_errors.go) map to [Rust failure categories](../src/error.rs). Rust retains limited metadata, including the status, a validated request ID and applicable retry delay. Raw error bodies and arbitrary headers stay out of error messages.

**Webhooks.** [Go signature verification](https://github.com/mercadopago/sdk-go/blob/a6faa108d825a51cbf18c7bfef6350cbc32d92fb/pkg/webhook/webhook.go) preserves the case of the supplied data ID, supports a configurable version list and makes tolerance optional. Rust lowercases the data ID for the signed manifest, verifies v1, checks the supplied tolerance and rejects ambiguous inputs. Use the [notification guide](notifications.md) to verify delivery and reconcile the resource.

## Reproduce the checks

From the Rust checkout, these suites use synthetic payloads and loopback HTTP.

```sh
cargo test --locked --test wire --test go --test go_models
cargo test --locked --test recurring_flows --test checkout_flows
cargo test --locked --test safety --test webhook --test qr
```

To inspect the upstream module, use Go 1.23 or later in a clean temporary directory. The first steps contact the public Go module proxy and checksum service. The test command disables dependency downloads, directs outbound HTTP through an unused loopback port and permits local mock servers. Use a clean shell without credentials. Avoid the external integration tree.

```sh
work=$(mktemp -d)
cd "$work"
module=github.com/mercadopago/sdk-go
revision=a6faa108d825a51cbf18c7bfef6350cbc32d92fb
export GOPROXY=https://proxy.golang.org
go mod download -json "$module@$revision" > module.json
source_dir=$(python3 -c 'import json; print(json.load(open("module.json"))["Dir"])')
cd "$source_dir"
go mod download
export GOPROXY=off
export HTTP_PROXY=http://127.0.0.1:1 HTTPS_PROXY=http://127.0.0.1:1
export NO_PROXY=127.0.0.1,localhost
go test -mod=readonly -count=1 ./pkg/...
```

The recorded run used Go 1.23.1. All 132 top-level tests passed. Four packages had no test files. Test names under `test/integration` were read from source without executing them. No seller credentials or payment API calls were used for this comparison.

## Upstream notice

The declaration and test inventory refers to the [Go SDK license](https://github.com/mercadopago/sdk-go/blob/a6faa108d825a51cbf18c7bfef6350cbc32d92fb/LICENSE).

```text
MIT License

Copyright (c) 2023 MercadoPago Developers

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.

```
