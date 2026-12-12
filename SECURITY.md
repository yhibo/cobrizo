# Security policy

Cobrizo is a preview. Only the latest commit on `main` receives security fixes. There are no published package releases.

## Reporting a concern

Please keep reports out of public issues and pull requests. If **Report a vulnerability** is available under **Security**, use it to contact the maintainer privately. Otherwise, use an established private channel.

Include a minimal synthetic reproduction, the affected revision, the expected behavior and the possible impact. Never include production traffic, credentials or personal information. Coordinate disclosure with the maintainer after verifying the fix.

## Boundaries

- `Client::new` uses the provider's shared HTTPS host. The caller must independently verify the seller, application and intended environment. A token prefix and the test-token request option are insufficient.
- `Client::loopback` accepts only loopback sockets and never takes an access token. Use synthetic payloads even on localhost. OAuth grants can contain secrets in the body.
- Keep account credentials in a secret store. Pass them directly to the constructor in memory. Never log request URLs, tokens, signatures, payloads, query strings, idempotency keys, webhook bodies, QR data or serialized models. Treat provider IDs as sensitive. Debug redaction cannot protect a field extracted by the application.
- Use a pooled client per account. Per-request options produce a separate view. Do not enable HTTP wire logging. The SDK enforces certificate validation and disables automatic redirects, proxy discovery and transport retries.
- Persist a single intent, request fingerprint and key atomically before dispatch. Store sensitive payloads only as required and protected. A key is useful only where the provider supports it. No automatic write retries are allowed. A dropped future cannot establish the state of a remote write. See [recovery](docs/troubleshooting.md).
- Authenticate signed webhook routes, check timestamps and deduplicate in durable storage. Retrieve the resource with the expected seller credentials. Compare the reference, seller, amount, currency, environment, transaction and refund state before acting. Follow the [QR caveat](docs/notifications.md) even when the notification suggests success.
- Do not handle live card data in the examples. Use appropriate hosted tokenization and review the requirements for your integration before collecting any payment data.

If credentials may have been exposed, stop the integration and involve the credential owner through a private incident channel. Avoid copying sensitive material into a bug report or repository.
