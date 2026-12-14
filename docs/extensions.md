# Additional server operations

These six operations extend the pinned Go 1.17.0 and Node 3.7.0 surfaces. Cross-checks used the [Argentina OpenAPI snapshot](https://github.com/mercadopago/openapi/blob/4bf7b8751434d29f5a1d9a2dfe498c69ce50d3cb/by-site/MLA/spec3.yaml) and product documentation. The automated fixtures use a loopback HTTP server. Separate [Argentine Point checks](argentina-tests.md#point-api-cancellation) covered the terminal list in a dedicated test account. They did not configure terminals or print tickets.

Run `cargo test --locked --test catalog` to exercise [the request and response fixtures](../tests/catalog.rs). See the [QR notes](qr.md) for additional store and register operations.

## Point devices and print actions

| Method on `client.terminals()` | Contract | Test |
|---|---|---|
| `list(&filters)` | [GET /terminals/v1/list](https://www.mercadopago.com.ar/developers/es/reference/in-person-payments/point/terminals/get-terminals/get.md) | `terminals_list_filters_page_and_unknown_state` |
| `setup(&changes)` | [PATCH /terminals/v1/setup](https://www.mercadopago.com.ar/developers/es/reference/in-person-payments/point/terminals/update-operation-mode/patch.md) | `terminals_setup_batch_and_confirmed_modes` |
| `create_action(&print, &key)` | [POST /terminals/v1/actions](https://www.mercadopago.com.ar/developers/es/reference/in-person-payments/point/impressions/create-terminal/post) | `terminals_create_print_custom_and_image` |
| `get_action(&id)` | [GET /terminals/v1/actions/{action_id}](https://www.mercadopago.com.ar/developers/es/reference/in-person-payments/point/impressions/get-action/get) | `terminals_get_action_open_status_and_cancel_bodyless` |
| `cancel_action(&id, &key)` | [POST /terminals/v1/actions/{action_id}/cancel](https://www.mercadopago.com.ar/developers/es/reference/in-person-payments/point/impressions/cancel-action/post) | `terminals_get_action_open_status_and_cancel_bodyless` |

Use [the Point setup guide](https://www.mercadopago.com.ar/developers/es/docs/mp-point/configure-terminal) to identify the device and its associated register. The current list response contains `data.terminals` and `paging`. Supply optional store and register IDs, an offset and a limit of 1–50. Setup takes a nonempty batch with unique IDs. Check the returned IDs and modes against the requested batch. No idempotency key is documented for setup. If the result is uncertain, read the devices again before applying any changes.

| Setup value | Meaning |
|---|---|
| `Mode::Pdv` | Attended integration |
| `Mode::Standalone` | Manual, independent operation |
| `Mode::SelfService` | Unattended kiosk operation, which can restrict device menus and manual use |

The setup reference lists Argentina, Brazil, Chile and Mexico in its site error. The snapshot omits Chile for setup and listing. Check site and device eligibility with the provider. The Argentine guide covers extra prints on Point Smart 1 and 2. These operations have no demonstrated hardware coverage.

The [printing guide](https://www.mercadopago.com.ar/developers/es/docs/mp-point/configure-printings) and current reference specify `type = "print"`, `config.point.terminal_id`, `config.point.subtype` and string `content`. The snapshot's `PRINT_INFO` URL and Chilean `PRINT_DTE` XML formats differ. This module implements the documented Argentine contract only.

- `Print::custom` accepts 100–4,096 characters with at least one supported formatting tag. The caller checks layout and balances tags.
- `Print::image` accepts raw PNG or JPEG bytes and performs Base64 encoding. The SDK checks a file header and limits input to 1,000,000 bytes, a conservative interpretation of the documented 1 MB cap. The caller validates the file and its dimensions. The wire test uses a synthetic PNG header to isolate encoding.
- Keep external references unique, free of personal information, and within 64 ASCII letters, digits, underscores or hyphens. Use separate persisted keys for creation and cancellation. The create parameter table calls the key optional, but its missing-header error and product guide indicate it is required. Reuse a key only for the same intent.
- A print may already have reached a physical device after an ambiguous result. Reconcile by action ID and never replay automatically. Only actions still in `created` can be canceled through this API. A processed print provides no evidence about payment.

## Installment quotes

`client.installments().get(&query)` implements [GET /v1/payment_methods/installments](https://github.com/mercadopago/openapi/blob/4bf7b8751434d29f5a1d9a2dfe498c69ce50d3cb/by-site/MLA/spec3.yaml#L2460-L2540) from the pinned MLA schema. An [Argentine test seller](argentina-tests.md) received HTTP 200 and available plans with only an active method and test amount. Both installment references in the Argentine navigation returned HTTP 404 during review. The affected routes were `checkout-pro/payment-methods/installments/get` and `checkout-pro-preferences/payment-methods/installments/get`.

Use `installments::Query::new(payment_method_id, amount)` for a positive decimal amount. The MLA schema lists optional issuer ID and six-digit `Bin` query filters. Cobrizo rejects the eight-digit prefix documented for the [browser SDK](https://github.com/mercadopago/sdk-js/blob/main/docs/core-methods.md). Avoid logging request URLs, even in proxies, and never submit a full card number. The [Argentine guide](https://www.mercadopago.com.ar/developers/es/docs/checkout-api-payments/additional-content/considerations-argentina) shows per-plan limits and financing details. When supplied, `PayerCost` preserves `min_allowed_amount` and `max_allowed_amount` as exact decimals, plus the original `recommended_message` and `labels`. Labels may contain CFT and TEA. Preserve the quoted installment and total amounts as returned. A quote confers no payment authorization.

The tests `installments_exact_quote_and_private_query`, `installments_without_card_data_omit_optional_filters` and `installments_reject_invalid_prefix_and_zero_before_io` check exact monetary text, numeric amounts beyond binary floating-point precision, leading zeroes, rejection of invalid prefixes and redacted diagnostics.
