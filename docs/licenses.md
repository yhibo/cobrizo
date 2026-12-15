# Rights, notices and release status

Cobrizo is an independent community SDK. There is no affiliation with, sponsorship by or endorsement from Mercado Pago. Provider names identify the APIs and sources. The cover is an original AI-generated illustration created for Cobrizo. It contains no provider logo. The name and image still need a release review for trademark conflicts and applicable rights.

**No distribution license has been selected for the original Rust code, tests, documentation or artwork.** Cargo publication is disabled. The MIT notices for upstream work do not grant rights to the new contributions. A public repository, a package release and authorization to use a payment service are separate decisions.

## Provenance

- The primary [Go source and license](https://github.com/mercadopago/sdk-go/blob/a6faa108d825a51cbf18c7bfef6350cbc32d92fb/LICENSE) informed typed models, behavior and test mappings. Its full MIT notice follows.
- The complementary [Node source and license](https://github.com/mercadopago/sdk-nodejs/blob/5215c03d77573ca6ae746ced6a3faab48ad299a3/LICENSE) informed wire declarations, compatibility and test mappings. Its [full notice](upstream.md) is retained. Preserve both notices in copies or substantial portions of derived material.
- The [OpenAPI repository](https://github.com/mercadopago/openapi/tree/4bf7b8751434d29f5a1d9a2dfe498c69ce50d3cb) is cited for protocol facts. Its Apache-2.0 schema files are not bundled. No upstream checkout, merchant records or account traffic is included.
- The [Argentine developer terms](https://www.mercadopago.com.ar/developers/es/docs/resources/legal/terms-and-conditions) separately address API access, branding, data processing, confidentiality and redistribution restrictions. Review the applicable terms before distribution or integration. This document gives no legal clearance.
- [Axum](https://github.com/tokio-rs/axum) is a development dependency for the local webhook example. It adds no HTTP server to the library dependency graph. The lockfile includes axum-core, httpdate, matchit and mime. The license check includes this development graph.
- [Dependency policy](../deny.toml) checks SPDX expressions for the resolved dependency graph. The unpublished workspace is evaluated separately. The [fuzz workspace policy](../fuzz/deny.toml) limits the NCSA exception to the LLVM fuzz runtime. Preserve applicable third-party notices, including native dependencies, if distributing compiled software.

## Before sharing

Resolve the original-work license and review API terms, artwork provenance, attribution and name. Audit every proposed commit, including the author and committer addresses, fixture provenance, binary metadata and any logs. Git metadata can disclose a personal address. Enable a private reporting channel and separately authorize any publication. A local check of a name against a package registry cannot reserve it or establish trademark clearance.

## Go SDK notice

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
