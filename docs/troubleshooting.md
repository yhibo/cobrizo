# Troubleshooting

| Observation | What to do |
|---|---|
| Build fails inside AWS-LC | Check the Rust version, C compiler, CMake and platform build tools. Use `cargo tree -e features` to inspect unified TLS providers in the consuming application. |
| Local simulator times out | Allow TCP on the loopback interface. Check that the Tokio runtime has timers and networking enabled. Use the two requests in the example in order. |
| `InvalidInput` | Check the field format, precision, ID, key and product restrictions. Construction or validation failed locally. |
| 400 or 422 | Compare the typed request with the country and product contract. Check omitted versus null fields, payment method and currency. Resolve the reported cause privately. |
| 401, 403 or unexpected 404 | Check application, seller, permissions, product availability and resource ownership. Avoid retrying another route or switching credentials automatically. |
| 409, 423, 424, 425 or 408 on a write | The request may conflict with an operation already in progress. Keep the original key and reconcile. |
| 429 | Stop sending new work and honor the provider delay. A numeric Retry-After is available for throttling, timeouts and server errors. An HTTP date, duplicate header or invalid value stops automatic retries. Only explicit read policies perform automatic retries. |
| Lost response, redirect, malformed success, 5xx, timeout or canceled task | Treat a dispatched write as unresolved. Keep the original payload and key. Retrieve the resource or find the existing order by reference. Escalate multiple matches. |
| Rapipago shows `processing` without a barcode | Save the order ID and check again with bounded GET requests. Wait for [matching instructions](argentina-tests.md#checkout-api-via-orders-with-rapipago) before presenting a voucher. Do not treat the voucher as payment. |
| A test seller has a preference with `live_mode: true` | Stop before opening the link. Verify the test environment, seller and application. Keep the original ID and resolve the [conflicting mode](argentina-tests.md#checkout-pro-via-preferences) before continuing. |
| Unknown status or missing transaction | Preserve the raw status, keep the intent pending and retrieve it again later. Never turn a new status into a paid sale. |
| Missing or invalid signature | Check the raw header multiplicity, exact request ID, query data ID and local clock. Reject the delivery on a signed route. Use authenticated readback on a separate reconciliation path. |

## Reconciliation

Prefer a fresh UUID v4 per keyed intent where the product permits it. Save the key for every subsequent attempt of that intent. Use `Error::is_indeterminate()` for a returned error. Cancellation can leave no error at all. Persist a pending record before polling the future. A definitive rejection of a later attempt cannot settle an earlier unknown one.

For a partial refund, locate its payment and compare the individual refund ID, amount and cumulative refunded amount against the saved intent. Never replace a partial refund with a total one. For a store write with no idempotency key, use a unique external reference and check ownership before any manual retry. A timeout during OAuth token exchange or a terminal print also requires endpoint-specific recovery. Replaying a grant or print action can have lasting effects.

Use [the security policy](../SECURITY.md) for incident reporting. A sanitized request ID and HTTP status may help a private investigation.
