# Public API evidence

The [official catalog](https://www.mercadopago.com.ar/developers/es/docs/sdks-library/overview) lists seven server languages. The common resource families include checkout, subscriptions, card vault, disputes, OAuth, in-person payments and marketplace payments. The [Go release](go.md) defines the primary scope. Node supplies a complementary package comparison and additional compatibility methods. For example, Python and Ruby expose Subscription as another route to preapproval. Go adds automatic pagination for subscriptions and plans, an amount-specific capture helper and [Point simulation through an extra interface](https://github.com/mercadopago/sdk-go/blob/a6faa108d825a51cbf18c7bfef6350cbc32d92fb/pkg/order/events.go).

These stable tags matched each default branch tip at inspection. Dates are Git commit dates. Test counts describe source files and include integration tests, with differing conventions across languages. The Go package tests and Node unit suites ran locally. Other clients were inspected for scope.

| Client and tagged source | Date | License | Test source files | Selection |
|---|---|---|---:|---|
| [Node 3.7.0](https://github.com/mercadopago/sdk-nodejs/tree/5215c03d77573ca6ae746ced6a3faab48ad299a3) | 2026-12-04 | MIT | 132 | *.spec.ts |
| [Go 1.17.0](https://github.com/mercadopago/sdk-go/tree/a6faa108d825a51cbf18c7bfef6350cbc32d92fb) | 2026-12-11 | MIT | 42 | *_test.go |
| [Java 3.8.0](https://github.com/mercadopago/sdk-java/tree/0f3ac07bc2074dc02c966ad5795e2ac677007d85) | 2026-12-04 | MIT | 58 | src/test Java files |
| [PHP 3.17.0](https://github.com/mercadopago/sdk-php/tree/5c27ecebb063f027838ed060384f3e11cd4ce477) | 2026-12-03 | MIT | 41 | tests/ PHP paths containing test below that directory |
| [Python 3.7.0](https://github.com/mercadopago/sdk-python/tree/60f79c7976179351c6ca09845ebf650adff733b9) | 2026-12-03 | MIT | 27 | tests/ Python paths containing test below that directory |
| [Ruby 3.6.0](https://github.com/mercadopago/sdk-ruby/tree/e5d63cf95dd89f743994e09934bddd744eb204a9) | 2026-12-04 | MIT | 29 | tests/ Ruby paths containing test below that directory |
| [.NET 3.8.0](https://github.com/mercadopago/sdk-dotnet/tree/fe5ff0fc80b50e187316eac09e32fe346245c5d1) | 2026-12-03 | MIT | 31 | MercadoPago.Tests C# paths containing test below that directory |

## Go and Node check on December 14, 2026

The default branches still matched the pinned releases in both directions when rechecked on December 14. [Go 1.17.0](https://github.com/mercadopago/sdk-go/releases/tag/1.17.0) matched `main` at `a6faa10`. [Node 3.7.0](https://github.com/mercadopago/sdk-nodejs/releases/tag/3.7.0) matched `master` at `5215c03` and the npm package checked on December 13. Neither comparison showed a new commit. The Go baseline and Node inventory remain unchanged.

[Node proposal 496](https://github.com/mercadopago/sdk-nodejs/pull/496) was outside that release. We checked automatic payments against the [Argentine guide](https://www.mercadopago.com.ar/developers/es/docs/automatic-payments/recurring-charges). It supports the corrected expansion header and Mastercard link identifier. See the [additional request comparisons](differential.md#orders-and-payment-expansion) and [migration notes](migration.md#orders-and-recurring-payments).

## Reproducing the Node comparison

The [inventory](upstream.json) records the npm archive URL, integrity, commit and publication date, root runtime exports, type-only exports, client methods, signatures and test locations. The declaration map includes internal modules shipped under dist, including helper functions. The package entry point defines the Node comparison. Source case names identify tests and occasionally misdescribe their HTTP verb. The recorded method comes from the package itself.

1. Run `npm view mercadopago@3.7.0 --json` and `npm pack --ignore-scripts mercadopago@3.7.0` in a disposable directory. Verify SHA-512 against the inventory. Extract the 399-file package. Its gitHead matches the pin. The latest npm tag was 3.7.0.
2. In a separate clean checkout of the pin run `npm install --ignore-scripts` and `npm run build`. A recursive byte comparison of dist against the extracted package found zero differences. Node 26.13.1 with Jest in band, network disabled, watchman and coverage off, passed 190 tests in 82 suites. The 59 end-to-end cases in 50 files are inventory only.
3. Enumerate `Object.keys(require('./package'))` and each client prototype's own method names excluding the constructor. Compare these to the class methods in src and dist. There are 38 runtime names, including the default alias for MercadoPagoConfig, and one additional type-only export.
4. With network disabled, stub global fetch before invoking each method. Supply distinct path markers, synthetic configuration, an explicit key and empty results. Advance searchAll once. Check authentication and the presence of the key on writes. Normalize marker values to path parameters. The 82 methods produce 69 distinct verb/path pairs and a local OAuth authorization URL builder. The difference includes four card aliases, two lazy search helpers, alternate writes to the same paths and two OAuth grants. Four card aliases and DisbursementRefund.createAll have no dedicated upstream spec.

## Contract boundaries

[Options](https://github.com/mercadopago/sdk-nodejs/blob/5215c03d77573ca6ae746ced6a3faab48ad299a3/src/types.ts) include global accessToken plus optional request overrides. The [transport](https://github.com/mercadopago/sdk-nodejs/blob/5215c03d77573ca6ae746ced6a3faab48ad299a3/src/utils/restClient/index.ts) generates keys for non-GET requests, encodes query strings skipping undefined values, and defaults to three retries on network errors and selected HTTP statuses. maxRetries overrides legacy retries, backoff is exponential with optional jitter and onRetry, and 429 can supply Retry-After seconds. The Node timeout ends at response headers. Success attaches status and headers under api_response, including on 204. Unparseable JSON falls back to an empty object. buildError maps status, message and causes to classes. Connection errors wrap their cause. Request methods such as [Payment.create](https://github.com/mercadopago/sdk-nodejs/blob/5215c03d77573ca6ae746ced6a3faab48ad299a3/src/clients/payment/index.ts) write merged options back to shared configuration. Avoid this behavior when sharing Rust clients. The Node webhook validator accepts xSignature, xRequestId, dataId, secret, toleranceSeconds, supportedVersions and an optional clock. Its selected header values and casing require separate review for each product.

The inventory's sites field records exact method and path presence after normalizing placeholder names in [OpenAPI site files](https://github.com/mercadopago/openapi/tree/4bf7b8751434d29f5a1d9a2dfe498c69ce50d3cb/by-site) dated 2026-09-02. Empty means no exact match. It cannot establish product eligibility. In particular,

- Node appends a trailing slash to Preference.create, PreApproval.create, PreApprovalPlan.create and PaymentRefund.list. Go and the site specifications use the unsuffixed collection.
- Node and Go delete customers via the customer ID. The MLA specification adds /delete. Confirm availability before use. Never probe both by retrying a write.
- The [invoice search](https://www.mercadopago.com.ar/developers/es/reference/online-payments/subscriptions/authorized-payment-search/get) and [chargeback search](https://www.mercadopago.com.ar/developers/es/reference/online-payments/checkout-pro-orders/overview) references confirm /search despite gaps in the site file. Advanced payments, disbursements and users/me also have incomplete coverage in that file.
- [Point simulation](https://www.mercadopago.com.ar/developers/es/docs/mp-point/integration-test) is a test-only POST returning 204. It provides no evidence of a QR payment. The [API reference](https://www.mercadopago.com.ar/developers/es/reference) distinguishes QR and Point Orders and labels Checkout API Payments as legacy. Prefer [terminal and Orders APIs](https://www.mercadopago.com.ar/developers/es/docs/mp-point/resources/migrate-payment-intent-to-orders) over legacy Point intents.
- [MLA tags](https://github.com/mercadopago/openapi/blob/4bf7b8751434d29f5a1d9a2dfe498c69ce50d3cb/by-site/MLA/spec3.yaml#L94-L123) list Terminals in MLA, MLB, MLC and MLM. QR Orders list MLA, MLB, MLC, MCO, MPE and MLU. [Mexican QR CA](https://www.mercadopago.com.mx/developers/es/docs/qr-code-ca/payment-processing) has separate documentation. The site files describe ARS, BRL, MXN, CLP, COP, PEN and UYU respectively for Argentina, Brazil, Mexico, Chile, Colombia, Peru and Uruguay. CLP requires whole units. Product-specific rules override generic decimals, including [integer Colombian VAT](https://www.mercadopago.com.co/developers/es/docs/checkout-pro-preferences/additional-settings/iva-colombia).
- [Store and POS management](https://www.mercadopago.com.ar/developers/es/docs/qr-code/create-store-and-pos) and installment lookup extend the Go and Node entry points. Broader OpenAPI families such as reports, claims, payouts and Wallet Connect have no automatic implication for server SDK parity.

## Attribution and release review

The code licenses of the upstream clients, the OpenAPI repository's Apache-2.0 license, API access and trademark rights are distinct. This project uses route facts and references the schema without redistributing it. The [Argentine developer terms](https://www.mercadopago.com.ar/developers/es/docs/resources/legal/terms-and-conditions) cover limited API access, confidentiality, personal data, branding and restrictions on sublicensing and API-equivalent services. Keep this independent library clearly unofficial. Review terms, name, marks, notices and distribution rights before any release. This review gives no legal clearance.

The following notice covers identification of Node declarations and test titles in the inventory.

```text
MIT License

Copyright (c) 2021 MercadoPago Developers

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
