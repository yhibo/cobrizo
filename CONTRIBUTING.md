# Contributing to Cobrizo

Check the [distribution status](docs/licenses.md) before sharing code. Use English in code and primary documentation. Keep [English](README.md) and [Argentine Spanish](README.es.md) examples identical.

1. Describe the observable behavior and link a pinned upstream file or the relevant country guide. Prefer the current product contract for protocol questions. Record conflicting evidence explicitly.
2. Write a failing test using synthetic data and a loopback listener. Assert the method, encoded path, query, headers, exact JSON types, response and a failure mode where applicable. Do not call shared payment services.
3. Keep changes scoped to one resource. Reuse the pooled transport, preserve redaction and keep retry policy separate from idempotency. Include a rustdoc example when introducing a new pattern.
4. Update [coverage](docs/coverage.md), the relevant source inventory, country restrictions, changelog and recovery guidance. Run the [local checks](docs/verification.md). Document any skipped case.
5. Review the patch, all fixtures, file metadata and authorship for private data and licensing. Do not commit network captures, credentials, environment files, tool caches or upstream clones. Use the [security policy](SECURITY.md) for sensitive findings.

CI uses read-only repository access. It runs loopback examples, ordinary tests and formatting, lint, documentation and release checks. It must never use account secrets or run ignored tests.

When you add an example, link it from both READMEs. For documentation changes, run `python3 .github/scripts/check_docs.py` with Python 3.11+ from the checkout. This offline check compares code blocks, validates local paths and checks that the [plain-text index](llms.txt) points to this repository. Review heading anchors and external sources separately.

## Git workflow and releases

Cobrizo follows **Trunk-Based Development** with [Conventional Commits](https://www.conventionalcommits.org/) (`feat:`, `fix:`, `perf:`, `docs:`, `refactor:`, `test:`, `build:`, `ci:`, `chore:`). PR titles are validated automatically by [PR & workflow checks](.github/workflows/pr-checks.yml). Sign commits and release tags cryptographically and do not add AI co-author trailers. See the [release guide](docs/releasing.md) for preparing signed releases with `scripts/release.py`.
