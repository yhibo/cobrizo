//! Explicit opt-in. Read the exact synthetic sale provided by the test operator.
//! A pass confirms only this readback, never payment authorization or fulfillment.
use super::{common, required, required_id, sequence};
use cobrizo::{Amount, Client, Id, order::OrderResponse, preference};

type Check = Result<(), &'static str>;

struct Sale {
    seller: u64,
    resource: Id,
    reference: String,
    cents: u64,
}

enum Product<'a> {
    Preference(&'a str),
    // Reports resource identity only. Never a payment or environment verdict.
    PreferenceIdentity(&'a str),
    Order {
        app: &'a str,
        status: &'a str,
        check: OrderCheck<'a>,
    },
    Payment(&'a str),
}

enum OrderCheck<'a> {
    Generic,
    ProCreated,
    ProAccredited,
    ApiCard(&'a str, CardOutcome),
    Ticket(&'a str),
}

enum CardOutcome {
    Accredited,
    IssuerDeclined,
    FailedPartialRefund {
        amount: u64,
        capture_mode: &'static str,
    },
    AutomaticPartialRefund {
        amount: u64,
        id: Id,
    },
}

impl CardOutcome {
    fn from_product(
        kind: &str,
        lookup: impl Fn(&str) -> Result<String, &'static str>,
    ) -> Result<Self, &'static str> {
        let refund_cents = || {
            lookup("COBRIZO_TEST_REFUND_CENTS")?
                .parse()
                .map_err(|_| "invalid refund amount")
        };
        let capture_mode = match kind {
            "api_card_accredited" => return Ok(Self::Accredited),
            "api_card_declined" => return Ok(Self::IssuerDeclined),
            "api_card_auto_partial_refund" => {
                return Ok(Self::AutomaticPartialRefund {
                    amount: refund_cents()?,
                    id: lookup("COBRIZO_TEST_REFUND")?
                        .parse()
                        .map_err(|_| "invalid refund identifier")?,
                });
            }
            "api_card_refund_failed" => "manual",
            "api_card_auto_refund_failed" => "automatic",
            _ => return Err("unexpected product"),
        };
        Ok(Self::FailedPartialRefund {
            amount: refund_cents()?,
            capture_mode,
        })
    }

    fn status(&self) -> &'static str {
        match self {
            Self::Accredited
            | Self::FailedPartialRefund { .. }
            | Self::AutomaticPartialRefund { .. } => "processed",
            Self::IssuerDeclined => "failed",
        }
    }

    fn valid_for(&self, total: u64, order: &Id, payment: &str) -> bool {
        match self {
            Self::AutomaticPartialRefund { amount, id } => {
                (1..total).contains(amount)
                    && id != order
                    && id.as_str() != payment
                    && (1..=64).contains(&id.as_str().len())
                    && id.as_str().bytes().all(|b| b.is_ascii_alphanumeric())
            }
            Self::FailedPartialRefund { amount, .. } => (1..total).contains(amount),
            Self::Accredited | Self::IssuerDeclined => true,
        }
    }
}

impl<'a> Product<'a> {
    fn order(kind: &'a str, app: &'a str, status: &'a str) -> Result<Self, &'static str> {
        let check = match kind {
            "order" => OrderCheck::Generic,
            "pro_created" => OrderCheck::ProCreated,
            "pro_accredited" => OrderCheck::ProAccredited,
            "rapipago" | "pagofacil" => OrderCheck::Ticket(kind),
            _ => return Err("unexpected product"),
        };
        Ok(Self::Order { app, status, check })
    }
}

// The operator identifies the Checkout Pro application independently.
fn matches_pro_cart(order: &OrderResponse, cents: u64) -> bool {
    order.processing_mode.as_deref() == Some("manual") && super::simple_cart(order, cents)
}

// A GET can show no reported activity even when the paid total was omitted.
fn pro_created(order: &OrderResponse, cents: u64) -> bool {
    matches_pro_cart(order, cents)
        && order
            .status_detail
            .as_deref()
            .is_none_or(|d| d == "created")
        && order
            .total_paid_amount
            .as_ref()
            .is_none_or(|a| a.to_minor_units(2) == Some(0))
        && order
            .transactions
            .as_ref()
            .and_then(|tx| tx.payments.as_ref())
            .is_none_or(Vec::is_empty)
}

// This simulation checks approval for one reported payment. Omitted reversal
// fields cannot establish a zero refund balance or authorize fulfillment.
// https://www.mercadopago.com.ar/developers/es/docs/checkout-pro-orders/payment-management/status/order-status
// https://www.mercadopago.com.ar/developers/es/reference/online-payments/checkout-pro/get-order/get
fn pro_accredited(order: &OrderResponse, cents: u64) -> bool {
    matches_pro_cart(order, cents)
        && order
            .capture_mode
            .as_deref()
            .is_none_or(|mode| mode == "automatic_async")
        && visa_result(order, cents, None, &CardOutcome::Accredited)
}

// The automatic Orders fixture is a single card charge. It may omit line items.
// Bind the exact transaction to the original intent, never to the browser token.
fn api_card(order: &OrderResponse, cents: u64, payment: &str, outcome: &CardOutcome) -> bool {
    let Some(tx) = &order.transactions else {
        return false;
    };
    let single_refund = |amount: u64, status: &str, expected: Option<&Id>| {
        let Some([refund]) = tx.refunds.as_deref() else {
            return false;
        };
        refund.id.as_ref().is_some_and(|id| {
            id != &order.id && id.as_str() != payment && expected.is_none_or(|v| v == id)
        }) && refund.transaction_id.as_deref() == Some(payment)
            && refund.status.as_deref() == Some(status)
            && refund.amount.as_ref().and_then(|a| a.to_minor_units(2)) == Some(amount)
    };
    let activity = match outcome {
        CardOutcome::AutomaticPartialRefund { amount, id } => {
            order.capture_mode.as_deref() == Some("automatic")
                && single_refund(*amount, "processed", Some(id))
        }
        CardOutcome::FailedPartialRefund {
            amount,
            capture_mode,
        } => {
            order.capture_mode.as_deref() == Some(*capture_mode)
                && single_refund(*amount, "failed", None)
        }
        CardOutcome::IssuerDeclined | CardOutcome::Accredited => {
            order
                .capture_mode
                .as_deref()
                .is_none_or(|mode| mode == "automatic")
                && tx.refunds.as_ref().is_none_or(Vec::is_empty)
        }
    };
    // The outcome already checks refund history. A refund may coexist with items.
    let cart_matches = if order.items.is_some() {
        super::full_price_cart(order, cents)
    } else {
        super::unadjusted_order(order)
    };
    activity
        && outcome.valid_for(cents, &order.id, payment)
        && cart_matches
        && order.processing_mode.as_deref() == Some("automatic")
        && visa_result(order, cents, Some(payment), outcome)
}

fn visa_result(
    order: &OrderResponse,
    cents: u64,
    expected: Option<&str>,
    outcome: &CardOutcome,
) -> bool {
    let Some([payment]) = order
        .transactions
        .as_ref()
        .and_then(|tx| tx.payments.as_deref())
    else {
        return false;
    };
    let Some(method) = &payment.payment_method else {
        return false;
    };
    let full = |amount: &Amount| amount.to_minor_units(2) == Some(cents);
    let zero = |amount: &Amount| amount.to_minor_units(2) == Some(0);
    let refund_matches = match outcome {
        CardOutcome::AutomaticPartialRefund { amount, .. } => {
            payment
                .refunded_amount
                .as_ref()
                .and_then(|a| a.to_minor_units(2))
                == Some(*amount)
        }
        _ => payment.refunded_amount.as_ref().is_none_or(zero),
    };
    payment
        .id
        .as_ref()
        .is_some_and(|id| expected.is_none_or(|v| v == id.as_str()))
        && payment.status.as_deref() == Some(outcome.status())
        && payment.attempt_number.is_none_or(|n| n == 1)
        && payment.attempts.as_ref().is_none_or(Vec::is_empty)
        && payment.discounts.as_ref().is_none_or(Vec::is_empty)
        && method.kind.as_deref() == Some("credit_card")
        && method.id.as_ref().map(Id::as_str) == Some("visa")
        && method.installments == Some(1)
        && payment.amount.as_ref().is_some_and(full)
        && payment.installment_amount.as_ref().is_none_or(full)
        && method.installment_amount.as_ref().is_none_or(full)
        && refund_matches
        && payment.tip_amount.as_ref().is_none_or(zero)
        && payment.taxes_amount.as_ref().is_none_or(zero)
        && match outcome {
            CardOutcome::Accredited
            | CardOutcome::FailedPartialRefund { .. }
            | CardOutcome::AutomaticPartialRefund { .. } => {
                let detail = if matches!(outcome, CardOutcome::AutomaticPartialRefund { .. }) {
                    "partially_refunded"
                } else {
                    "accredited"
                };
                order.status_detail.as_deref() == Some(detail)
                    && payment.status_detail.as_deref() == Some(detail)
                    && order.total_paid_amount.as_ref().is_some_and(full)
                    && payment.paid_amount.as_ref().is_some_and(full)
                    && payment.confirmed_amount.as_ref().is_none_or(full)
            }
            // This specific fixture requires the issuer detail observed in Argentina.
            // An HTTP 402 or a different failure reason cannot establish that outcome.
            CardOutcome::IssuerDeclined => {
                order.status_detail.as_deref() == Some("failed")
                    && payment.status_detail.as_deref() == Some("rejected_by_issuer")
                    && order.total_paid_amount.as_ref().is_some_and(zero)
                    && payment.paid_amount.as_ref().is_none_or(zero)
                    && payment.confirmed_amount.as_ref().is_none_or(zero)
            }
        }
}

// A voucher is an instruction to pay. Never open its link or log the barcode.
// https://www.mercadopago.com.ar/developers/es/docs/checkout-api-orders/integration-test/rapipago-pagofacil
fn unpaid_ticket(order: &OrderResponse, cents: u64, expected_method: &str) -> bool {
    let Some(tx) = &order.transactions else {
        return false;
    };
    let Some([payment]) = tx.payments.as_deref() else {
        return false;
    };
    let Some(method) = &payment.payment_method else {
        return false;
    };
    order.processing_mode.as_deref() == Some("automatic")
        && order.status_detail.as_deref() == Some("waiting_payment")
        && order
            .total_paid_amount
            .as_ref()
            .and_then(|a| a.to_minor_units(2))
            == Some(0)
        && tx.cash_outs.as_ref().is_none_or(Vec::is_empty)
        && tx.refunds.as_ref().is_none_or(Vec::is_empty)
        && tx.chargebacks.as_ref().is_none_or(Vec::is_empty)
        && payment.id.is_some()
        && payment.status.as_deref() == Some("action_required")
        && payment.status_detail.as_deref() == Some("waiting_payment")
        && payment.amount.as_ref().and_then(|a| a.to_minor_units(2)) == Some(cents)
        && [
            &payment.paid_amount,
            &payment.confirmed_amount,
            &payment.refunded_amount,
        ]
        .into_iter()
        .flatten()
        .all(|a| a.to_minor_units(2) == Some(0))
        && method.kind.as_deref() == Some("ticket")
        && method.id.as_ref().map(Id::as_str) == Some(expected_method)
        && method
            .barcode_content
            .as_deref()
            .is_some_and(|s| !s.trim().is_empty())
        && method.ticket_url.as_deref().is_some_and(is_ticket_url)
}

fn is_ticket_url(url: &str) -> bool {
    let path = url.split_once('?').map_or(url, |(path, _)| path);
    path.strip_prefix("https://www.mercadopago.com.ar/payments/")
        .and_then(|tail| tail.strip_suffix("/ticket"))
        .is_some_and(|id| !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit()))
}

impl Sale {
    fn validate(&self, product: &Product<'_>) -> Check {
        let bounded = |s: &str| {
            (1..=128).contains(&s.len())
                && s.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
        };
        let id = self.resource.as_str();
        let valid_app = |app: &str| {
            app.parse::<u64>()
                .is_ok_and(|v| v > 0 && v != self.seller && v.to_string() == app)
        };
        let valid_order = |app: &str| valid_app(app) && id.starts_with("ORDTST") && id.len() > 6;
        let valid_product = match product {
            Product::Preference(app) | Product::PreferenceIdentity(app) => {
                valid_app(app) && !id.eq_ignore_ascii_case("search")
            }
            Product::Order { app, status, check } => {
                valid_order(app)
                    && match check {
                        OrderCheck::Ticket(_) => *status == "action_required",
                        OrderCheck::ProCreated => *status == "created",
                        OrderCheck::ProAccredited => *status == "processed",
                        OrderCheck::ApiCard(payment, outcome) => {
                            *status == outcome.status()
                                && outcome.valid_for(self.cents, &self.resource, payment)
                                && payment.strip_prefix("PAY").is_some_and(|suffix| {
                                    (1..=61).contains(&suffix.len())
                                        && suffix.bytes().all(|c| c.is_ascii_alphanumeric())
                                })
                        }
                        OrderCheck::Generic => matches!(
                            *status,
                            "created"
                                | "action_required"
                                | "processing"
                                | "processed"
                                | "canceled"
                                | "refunded"
                                | "failed"
                                | "expired"
                                | "charged_back"
                        ),
                    }
            }
            Product::Payment(status) => {
                id.parse::<u64>().is_ok_and(|v| v > 0)
                    && matches!(
                        *status,
                        "pending"
                            | "authorized"
                            | "in_process"
                            | "in_mediation"
                            | "charged_back"
                            | "approved"
                            | "rejected"
                            | "refunded"
                            | "cancelled"
                    )
            }
        };
        if !valid_product
            || !bounded(id)
            || !bounded(&self.reference)
            || self.cents == 0
            || self.seller == 0
        {
            return Err("invalid checkout test configuration");
        }
        Ok(())
    }

    async fn read(&self, client: &Client, product: Product<'_>) -> Check {
        self.validate(&product)?;
        let user = client
            .user()
            .get()
            .await
            .map_err(|_| "seller lookup failed")?;
        let country_required = matches!(
            &product,
            Product::PreferenceIdentity(_)
                | Product::Order {
                    check: OrderCheck::ApiCard(..),
                    ..
                }
        );
        if user.id.as_str() != self.seller.to_string()
            || !super::is_argentine_test_user(&user)
            || (country_required && user.country_id.as_deref() != Some("AR"))
        {
            return Err("sandbox seller mismatch");
        }
        let matched = match product {
            Product::Preference(app) => return self.preference(client, app, false).await,
            Product::PreferenceIdentity(app) => {
                return self.preference(client, app, true).await;
            }
            Product::Order { app, status, check } => {
                let order = client
                    .order()
                    .get(&self.resource)
                    .await
                    .map_err(|_| "order lookup failed")?;
                let matched = match check {
                    OrderCheck::Generic => true,
                    OrderCheck::ProCreated => pro_created(&order, self.cents),
                    OrderCheck::ProAccredited => pro_accredited(&order, self.cents),
                    OrderCheck::ApiCard(payment, outcome) => {
                        api_card(&order, self.cents, payment, &outcome)
                    }
                    OrderCheck::Ticket(method) => unpaid_ticket(&order, self.cents, method),
                };
                matched
                    && !order.reports_live_mode()
                    && order.id == self.resource
                    && order.kind.as_deref() == Some("online")
                    && order.country_code.as_deref() == Some("ARG")
                    && order.user_id.is_some_and(|u| u == user.id)
                    && order
                        .integration_data
                        .and_then(|d| d.application_id)
                        .is_some_and(|id| id.as_str() == app)
                    && order.currency.is_some_and(|c| c.as_str() == "ARS")
                    && order.external_reference.as_ref() == Some(&self.reference)
                    && order.total_amount.and_then(|a| a.to_minor_units(2)) == Some(self.cents)
                    && order.status.as_deref() == Some(status)
            }
            Product::Payment(status) => {
                let p = client
                    .payment()
                    .get(&self.resource)
                    .await
                    .map_err(|_| "payment lookup failed")?;
                p.id == self.resource
                    && p.live_mode == Some(false)
                    && p.collector_id == Some(self.seller)
                    && p.currency_id.is_some_and(|c| c.as_str() == "ARS")
                    && p.external_reference.as_ref() == Some(&self.reference)
                    && p.transaction_amount.and_then(|a| a.to_minor_units(2)) == Some(self.cents)
                    && p.status.as_deref() == Some(status)
            }
        };
        matched
            .then_some(())
            .ok_or("unexpected checkout test receipt")
    }

    async fn preference(&self, client: &Client, app: &str, identity_only: bool) -> Check {
        let api = client.preference();
        let p = api
            .get(&self.resource)
            .await
            .map_err(|_| "preference lookup failed")?;
        if !identity_only && p.live_mode == Some(true) {
            return Err("preference lookup reported live mode");
        }
        let subtotal = p
            .items
            .unwrap_or_default()
            .iter()
            .try_fold(0_u64, |sum, item| {
                if item.currency_id.as_ref()?.as_str() != "ARS" || item.quantity? == 0 {
                    return None;
                }
                sum.checked_add(
                    item.unit_price
                        .as_ref()?
                        .to_minor_units(2)?
                        .checked_mul(item.quantity?)?,
                )
            });
        if p.id != self.resource
            || p.client_id.as_deref() != Some(app)
            || p.collector_id != Some(self.seller)
            || p.site_id.as_deref().is_some_and(|s| s != "MLA")
            || p.external_reference.as_ref() != Some(&self.reference)
            || p.total_amount
                .is_some_and(|a| a.to_minor_units(2) != Some(self.cents))
            || subtotal != Some(self.cents)
        {
            return Err("unexpected preference receipt");
        }
        let results = api
            .search(&preference::Search {
                external_reference: Some(self.reference.clone()),
                limit: Some(2),
                site_id: Some("MLA".into()),
                ..Default::default()
            })
            .await
            .map_err(|_| "preference search failed")?;
        let hit = results
            .single_result()
            .ok_or("preference search was not unique")?;
        if hit.id.as_ref() != Some(&self.resource)
            || hit.site_id.as_deref() != Some("MLA")
            || hit.external_reference.as_ref() != Some(&self.reference)
            || hit.collector_id != Some(self.seller)
            || hit.client_id.as_deref() != Some(app)
        {
            return Err("unexpected preference search result");
        }
        if identity_only {
            // Output only typed observations for the verified cart. This mode
            // never opens a redirect or treats a provider flag as authorization.
            println!(
                "Preference identity only. GET live_mode={:?}, search live_mode={:?}",
                p.live_mode, hit.live_mode
            );
            return Ok(());
        }
        // A matching seller tagged test_user is insufficient. In Argentina
        // search returned live_mode=true on a matching test-panel preference.
        match hit.live_mode {
            Some(false) => Ok(()),
            Some(true) if p.live_mode == Some(false) => {
                Err("preference lookup reported test mode but search reported live mode")
            }
            Some(true) => Err("preference lookup omitted mode and search reported live mode"),
            None => Err("preference search did not report mode"),
        }
    }
}

fn private_sale() -> Result<Sale, &'static str> {
    Ok(Sale {
        seller: required("COBRIZO_TEST_SELLER")?
            .parse()
            .map_err(|_| "invalid seller")?,
        resource: required_id("COBRIZO_TEST_RESOURCE")?,
        reference: required("COBRIZO_TEST_EXTERNAL_REFERENCE")?,
        cents: required("COBRIZO_TEST_CENTS")?
            .parse()
            .map_err(|_| "invalid cents")?,
    })
}

#[tokio::test]
#[ignore = "checks only the identity of a test preference, never a payment or its environment"]
async fn isolated_preference_identity_only() -> Check {
    if std::env::var_os("CI").is_some()
        || required("COBRIZO_TEST_CONTEXT")? != "confirmed-dedicated-mla-preference-identity"
    {
        return Err("preference identity readback disabled");
    }
    let sale = private_sale()?;
    let app = required("COBRIZO_TEST_APPLICATION")?;
    let client = Client::new(&required("COBRIZO_TEST_ACCESS_TOKEN")?)
        .map_err(|_| "test client initialization failed")?;
    sale.read(&client, Product::PreferenceIdentity(&app)).await
}

#[tokio::test]
#[ignore = "requires a dedicated Argentine test integration and an existing checkout resource"]
async fn isolated_checkout_readback() -> Check {
    if std::env::var_os("CI").is_some()
        || required("COBRIZO_TEST_CONTEXT")? != "confirmed-dedicated-mla-checkout-test"
    {
        return Err("checkout readback disabled");
    }
    let sale = private_sale()?;
    let status;
    let app;
    let payment;
    let kind = required("COBRIZO_TEST_PRODUCT")?;
    let product = match kind.as_str() {
        "preference" => {
            app = required("COBRIZO_TEST_APPLICATION")?;
            Product::Preference(&app)
        }
        kind if kind.starts_with("api_card_") => {
            let outcome = CardOutcome::from_product(kind, required)?;
            app = required("COBRIZO_TEST_APPLICATION")?;
            payment = required("COBRIZO_TEST_PAYMENT")?;
            status = required("COBRIZO_TEST_STATUS")?;
            Product::Order {
                app: &app,
                status: &status,
                check: OrderCheck::ApiCard(&payment, outcome),
            }
        }
        "payment" => {
            // GET /v1/payments/{id} does not identify the originating application.
            status = required("COBRIZO_TEST_STATUS")?;
            Product::Payment(&status)
        }
        kind => {
            app = required("COBRIZO_TEST_APPLICATION")?;
            status = required("COBRIZO_TEST_STATUS")?;
            Product::order(kind, &app, &status)?
        }
    };
    let client = Client::new(&required("COBRIZO_TEST_ACCESS_TOKEN")?)
        .map_err(|_| "test client initialization failed")?;
    sale.read(&client, product).await
}

fn fixture(id: &str) -> Sale {
    Sale {
        seller: 42,
        resource: id.parse().unwrap(),
        reference: "case-7".into(),
        cents: 250100,
    }
}
const USER: &str = r#"{"id":42,"site_id":"MLA","tags":["test_user"]}"#;
const PREF: &str = r#"{"id":"pref-3","client_id":81,"collector_id":42,"external_reference":"case-7","items":[{"currency_id":"ARS","unit_price":1250.50,"quantity":2}]}"#;
const HIT: &str = r#"{"total":1,"elements":[{"id":"pref-3","collector_id":42,"client_id":"81","site_id":"MLA","external_reference":"case-7","live_mode":false}]}"#;
const ONLINE: &str = r#"{"id":"ORDTST1","user_id":42,"integration_data":{"application_id":81},"type":"online","country_code":"ARG","currency":"ARS","external_reference":"case-7","total_amount":"2501","status":"created"}"#;
const PAYMENT: &str = r#"{"id":52,"live_mode":false,"collector_id":42,"external_reference":"case-7","currency_id":"ARS","transaction_amount":2501.0,"status":"pending"}"#;

async fn simulate(
    sale: Sale,
    product: Product<'_>,
    responses: &[&str],
    expected: Check,
) -> Vec<common::Request> {
    let (client, listener) = common::listener();
    let server = tokio::spawn(sequence::serve(
        listener,
        responses.iter().map(|s| (200, s.to_string())).collect(),
    ));
    assert_eq!(sale.read(&client, product).await, expected);
    let calls = server.await.unwrap();
    assert_eq!(calls[0].target, "/users/me");
    for request in &calls {
        assert_eq!(request.method, "GET");
        assert!(request.body.is_empty());
        assert!(!request.headers.contains_key("x-idempotency-key"));
    }
    calls
}

#[tokio::test]
async fn confirms_only_the_expected_sale_via_scoped_reads() {
    let r = simulate(
        fixture("pref-3"),
        Product::Preference("81"),
        &[USER, PREF, HIT],
        Ok(()),
    )
    .await;
    assert_eq!(r[1].target, "/checkout/preferences/pref-3");
    assert!(r[2].target.starts_with("/checkout/preferences/search?"));
    assert!(r[2].target.contains("external_reference=case-7"));
    assert!(r[2].target.contains("limit=2"));
    assert!(r[2].target.contains("site_id=MLA"));
    let r = simulate(
        fixture("ORDTST1"),
        Product::order("order", "81", "created").unwrap(),
        &[USER, ONLINE],
        Ok(()),
    )
    .await;
    assert_eq!(r[1].target, "/v1/orders/ORDTST1");
    let r = simulate(
        fixture("52"),
        Product::Payment("pending"),
        &[USER, PAYMENT],
        Ok(()),
    )
    .await;
    assert_eq!(r[1].target, "/v1/payments/52");
}

#[tokio::test]
async fn untrusted_identity_or_wrong_receipt_stops_the_readback() {
    assert!(
        fixture("SeArCh")
            .validate(&Product::Preference("81"))
            .is_err()
    );
    assert!(
        fixture("pref-3")
            .validate(&Product::Preference("42"))
            .is_err()
    );
    simulate(
        fixture("pref-3"),
        Product::Preference("81"),
        &[USER, PREF, &HIT.replace("MLA", "MLU")],
        Err("unexpected preference search result"),
    )
    .await;
    simulate(
        fixture("pref-3"),
        Product::Preference("81"),
        &[USER, &PREF.replacen("{", r#"{"site_id":"MLU","#, 1)],
        Err("unexpected preference receipt"),
    )
    .await;
    assert!(
        fixture("ORD1")
            .validate(&Product::order("order", "81", "created").unwrap())
            .is_err()
    );
    simulate(
        fixture("pref-3"),
        Product::Preference("81"),
        &[USER, &PREF.replacen("{", r#"{"total_amount":1,"#, 1)],
        Err("unexpected preference receipt"),
    )
    .await;
    assert!(fixture("52").validate(&Product::Payment("")).is_err());
    simulate(
        fixture("52"),
        Product::Payment("pending"),
        &[&USER.replace("test_user", "other")],
        Err("sandbox seller mismatch"),
    )
    .await;
    for mismatch in [
        PAYMENT.replace("false", "true"),
        PAYMENT.replace("2501", "2502"),
        PAYMENT.replace("pending", "approved"),
    ] {
        simulate(
            fixture("52"),
            Product::Payment("pending"),
            &[USER, &mismatch],
            Err("unexpected checkout test receipt"),
        )
        .await;
    }
    simulate(
        fixture("ORDTST1"),
        Product::order("order", "81", "created").unwrap(),
        &[USER, &ONLINE.replace("81", "82")],
        Err("unexpected checkout test receipt"),
    )
    .await;
    simulate(
        fixture("pref-3"),
        Product::Preference("81"),
        &[USER, &PREF.replace("1250.50", "1250.51")],
        Err("unexpected preference receipt"),
    )
    .await;
}

#[tokio::test]
async fn direct_preference_mode_can_veto_but_cannot_replace_search() {
    let with_mode = |mode: &str| PREF.replacen('{', &format!(r#"{{"live_mode":{mode},"#), 1);
    for (mode, reason) in [
        ("true", "preference lookup reported live mode"),
        ("null", "preference lookup failed"),
        (r#""false""#, "preference lookup failed"),
        ("0", "preference lookup failed"),
        (r#"false,"live_mode":true"#, "preference lookup failed"),
    ] {
        let calls = simulate(
            fixture("pref-3"),
            Product::Preference("81"),
            &[USER, &with_mode(mode)],
            Err(reason),
        )
        .await;
        assert_eq!(calls.len(), 2);
        assert_eq!(calls[1].target, "/checkout/preferences/pref-3");
    }
    for (hit, result) in [
        (HIT.to_owned(), Ok(())),
        (
            HIT.replace("false", "true"),
            Err("preference lookup reported test mode but search reported live mode"),
        ),
    ] {
        simulate(
            fixture("pref-3"),
            Product::Preference("81"),
            &[USER, &with_mode("false"), &hit],
            result,
        )
        .await;
    }
}

#[tokio::test]
async fn matched_preference_requires_explicit_nonlive_search_result() {
    let calls = simulate(
        fixture("pref-3"),
        Product::Preference("81"),
        &[USER, PREF, &HIT.replace("false", "true")],
        Err("preference lookup omitted mode and search reported live mode"),
    )
    .await;
    assert_eq!(calls.len(), 3);
    for body in [
        HIT.replace("false", "null"),
        HIT.replace(r#","live_mode":false"#, ""),
    ] {
        simulate(
            fixture("pref-3"),
            Product::Preference("81"),
            &[USER, PREF, &body],
            Err("preference search did not report mode"),
        )
        .await;
    }
    for body in [
        HIT.replace("false", r#""false""#),
        HIT.replace("false", r#"true,"live_mode":false"#),
    ] {
        simulate(
            fixture("pref-3"),
            Product::Preference("81"),
            &[USER, PREF, &body],
            Err("preference search failed"),
        )
        .await;
    }
}

#[tokio::test]
async fn online_readback_covers_non_success_states_without_crossing_apis() {
    for status in ["processing", "failed", "expired", "charged_back"] {
        simulate(
            fixture("ORDTST1"),
            Product::order("order", "81", status).unwrap(),
            &[USER, &ONLINE.replace("created", status)],
            Ok(()),
        )
        .await;
    }
    for status in ["in_process", "in_mediation", "charged_back"] {
        simulate(
            fixture("52"),
            Product::Payment(status),
            &[USER, &PAYMENT.replace("pending", status)],
            Ok(()),
        )
        .await;
    }
    assert!(
        fixture("ORDTST1")
            .validate(&Product::order("order", "81", "in_process").unwrap())
            .is_err()
    );
    assert!(
        fixture("52")
            .validate(&Product::Payment("processing"))
            .is_err()
    );
    simulate(
        fixture("ORDTST1"),
        Product::order("order", "81", "expired").unwrap(),
        &[USER, ONLINE],
        Err("unexpected checkout test receipt"),
    )
    .await;
}

fn pro_cart() -> serde_json::Value {
    let mut order: serde_json::Value = serde_json::from_str(ONLINE).unwrap();
    order["processing_mode"] = "manual".into();
    order["items"] = serde_json::json!([
        {"quantity":2,"unit_price":"1250.25","currency_id":"ARS"},
        {"quantity":1,"unit_price":"0.50"}
    ]);
    order
}

#[tokio::test]
async fn pro_created_reads_only_the_matching_order_with_no_reported_activity() {
    for (id, app, status) in [
        ("ORDTST1", "81", "processing"),
        ("ORDTST1", "81", "processed"),
        ("ORDTST1", "81", "canceled"),
        ("ORD1", "81", "created"),
        ("ORDTST1", "42", "created"),
    ] {
        let product = Product::order("pro_created", app, status).unwrap();
        assert!(fixture(id).validate(&product).is_err());
    }
    let mut explicit = pro_cart();
    explicit["status_detail"] = "created".into();
    explicit["total_paid_amount"] = "0.00".into();
    explicit["transactions"] = serde_json::json!({
        "payments":[],"cash_outs":[],"chargebacks":[],"refunds":[]
    });
    explicit["splits"] = serde_json::json!([]);
    for receipt in [pro_cart(), explicit] {
        let calls = simulate(
            fixture("ORDTST1"),
            Product::order("pro_created", "81", "created").unwrap(),
            &[USER, &receipt.to_string()],
            Ok(()),
        )
        .await;
        assert_eq!(calls.len(), 2);
        assert_eq!(calls[1].target, "/v1/orders/ORDTST1");
    }
}

#[tokio::test]
async fn pro_created_rejects_conflicting_activity_and_cart_totals() {
    use serde_json::json;
    let mut missing = pro_cart();
    missing.as_object_mut().unwrap().remove("items");
    simulate(
        fixture("ORDTST1"),
        Product::order("pro_created", "81", "created").unwrap(),
        &[USER, &missing.to_string()],
        Err("unexpected checkout test receipt"),
    )
    .await;
    for (field, value) in [
        ("processing_mode", json!("automatic")),
        ("processing_mode", json!(null)),
        ("status", json!("canceled")),
        ("status_detail", json!("waiting_payment")),
        ("status_detail", json!("accredited")),
        ("total_paid_amount", json!("0.01")),
        ("total_paid_amount", json!("0.001")),
        ("total_amount", json!("2501.01")),
        ("total_amount", json!(null)),
        ("transactions", json!({"payments":[{"status":"created"}]})),
        ("transactions", json!({"refunds":[{}]})),
        ("transactions", json!({"chargebacks":[{}]})),
        ("transactions", json!({"cash_outs":[{}]})),
        ("splits", json!([{"amount":"0"}])),
        ("marketplace_fee", json!("0.01")),
        ("shipment", json!({"cost":"1"})),
        ("taxes", json!([{"value":"1"}])),
        (
            "discounts",
            json!({"payment_methods":[{"new_total_amount":"5"}]}),
        ),
        (
            "items",
            json!([{"quantity":1,"unit_price":"2501","currency_id":"UYU"}]),
        ),
        ("items", json!([{"quantity":1,"unit_price":"2500.99"}])),
        ("items", json!(null)),
        ("items", json!([])),
        (
            "items",
            json!([{"quantity":1,"unit_price":"0.00"},{"quantity":1,"unit_price":"2501"}]),
        ),
        ("items", json!([{"quantity":1,"unit_price":"2501.001"}])),
        ("items", json!([{"quantity":u64::MAX,"unit_price":"1.00"}])),
        (
            "items",
            json!([{"quantity":0,"unit_price":"5"},{"quantity":1,"unit_price":"2501"}]),
        ),
        ("items", json!([{"quantity":1}])),
        ("integration_data", json!({"application_id":82})),
        ("external_reference", json!("other")),
        ("user_id", json!(43)),
    ] {
        let mut changed = pro_cart();
        changed[field] = value;
        simulate(
            fixture("ORDTST1"),
            Product::order("pro_created", "81", "created").unwrap(),
            &[USER, &changed.to_string()],
            Err("unexpected checkout test receipt"),
        )
        .await;
    }
}

fn pro_visa() -> serde_json::Value {
    let mut order = pro_cart();
    order["status"] = "processed".into();
    order["status_detail"] = "accredited".into();
    order["total_paid_amount"] = "2501.00".into();
    order["transactions"] = serde_json::json!({"payments":[{
        "id":"PAYTST1", "amount":"2501.0", "paid_amount":"2501",
        "status":"processed", "status_detail":"accredited",
        "payment_method":{"type":"credit_card", "id":"visa", "installments":1}
    }]});
    order
}

#[tokio::test]
async fn pro_accredited_reads_only_the_expected_test_seller_and_order() {
    use serde_json::json;
    for (id, app, status) in [
        ("ORDTST1", "81", "created"),
        ("ORDTST1", "81", "processing"),
        ("ORDTST1", "81", "approved"),
        ("ORD1", "81", "processed"),
        ("ORDTST1", "42", "processed"),
    ] {
        let product = Product::order("pro_accredited", app, status).unwrap();
        assert!(fixture(id).validate(&product).is_err());
    }
    let product = || Product::order("pro_accredited", "81", "processed").unwrap();
    for wrong_user in [
        USER.replace("test_user", "other"),
        USER.replace("42", "43"),
        USER.replace("MLA", "MLU"),
        USER.replace(r#""MLA""#, r#""MLA","country_id":"UY""#),
    ] {
        simulate(
            fixture("ORDTST1"),
            product(),
            &[&wrong_user],
            Err("sandbox seller mismatch"),
        )
        .await;
    }
    let mut explicit = pro_visa();
    explicit["capture_mode"] = json!("automatic_async");
    let tx = &mut explicit["transactions"];
    tx["chargebacks"] = json!([]);
    tx["refunds"] = json!([]);
    let pay = &mut tx["payments"][0];
    pay["confirmed_amount"] = json!("2501.00");
    pay["installment_amount"] = json!("2501");
    pay["payment_method"]["installment_amount"] = json!("2501");
    pay["refunded_amount"] = json!("0");
    pay["tip_amount"] = json!("0.00");
    pay["taxes_amount"] = json!("0");
    for receipt in [pro_visa(), explicit] {
        let calls = simulate(
            fixture("ORDTST1"),
            product(),
            &[USER, &receipt.to_string()],
            Ok(()),
        )
        .await;
        assert_eq!(calls.len(), 2);
        assert_eq!(calls[1].target, "/v1/orders/ORDTST1");
    }
}

#[tokio::test]
async fn pro_accredited_distinguishes_retry_permission_from_payment_attempts() {
    use serde_json::json;

    // The hosted test returned this setting after approval, even though
    // creation omitted it. A permission does not count payment attempts.
    let mut receipt = pro_visa();
    receipt["config"] = json!({"online":{"retries":{"allowed":true}}});
    receipt["transactions"]["payments"][0]["attempt_number"] = json!(1);
    let parsed: OrderResponse = serde_json::from_value(receipt.clone()).unwrap();
    assert_eq!(
        parsed
            .config
            .and_then(|config| config.online)
            .and_then(|online| online.retries)
            .and_then(|retries| retries.allowed),
        Some(true)
    );
    let product = || Product::order("pro_accredited", "81", "processed").unwrap();
    simulate(
        fixture("ORDTST1"),
        product(),
        &[USER, &receipt.to_string()],
        Ok(()),
    )
    .await;

    for (key, value) in [
        ("attempt_number", json!(0)),
        ("attempt_number", json!(2)),
        ("attempts", json!([{"status":"failed"}])),
        ("status", json!("action_required")),
        ("live_mode", json!(true)),
    ] {
        let mut changed = receipt.clone();
        changed["transactions"]["payments"][0][key] = value;
        simulate(
            fixture("ORDTST1"),
            product(),
            &[USER, &changed.to_string()],
            Err("unexpected checkout test receipt"),
        )
        .await;
    }
}

#[tokio::test]
async fn pro_accredited_rejects_partial_conflicting_or_unrelated_approvals() {
    use serde_json::json;
    let tx = "/transactions";
    let pay = "/transactions/payments/0";
    let method = "/transactions/payments/0/payment_method";
    let sample = pro_visa();
    let duplicate = &sample["transactions"]["payments"][0];
    for (path, key, value) in [
        ("", "id", json!("ORDTST2")),
        ("", "user_id", json!(43)),
        ("/integration_data", "application_id", json!(82)),
        ("", "external_reference", json!("other")),
        ("", "type", json!("point")),
        ("", "country_code", json!("URY")),
        ("", "currency", json!("UYU")),
        ("", "processing_mode", json!("automatic")),
        ("", "capture_mode", json!("manual")),
        ("", "status", json!("created")),
        ("", "status_detail", json!(null)),
        ("", "status_detail", json!("partially_refunded")),
        ("", "total_amount", json!("2500.99")),
        ("", "total_paid_amount", json!(null)),
        ("", "total_paid_amount", json!("2501.01")),
        ("", "items", json!(null)),
        ("/items/0", "unit_price", json!("1250.26")),
        ("/items/0", "currency_id", json!("USD")),
        ("", "splits", json!([{}])),
        ("", "shipment", json!({"cost":"1"})),
        ("", "marketplace_fee", json!("0.01")),
        ("", "taxes", json!([{}])),
        ("", "discounts", json!({"payment_methods":[{}]})),
        ("", "transactions", json!(null)),
        (tx, "payments", json!([])),
        (tx, "payments", json!([duplicate, duplicate])),
        (tx, "chargebacks", json!([{}])),
        (tx, "refunds", json!([{}])),
        (tx, "cash_outs", json!([{}])),
        (pay, "id", json!(null)),
        (pay, "status", json!("processing")),
        (pay, "status_detail", json!("partially_refunded")),
        (pay, "status_detail", json!(null)),
        (pay, "amount", json!("2500.99")),
        (pay, "paid_amount", json!(null)),
        (pay, "paid_amount", json!("2501.001")),
        (pay, "confirmed_amount", json!("2500.99")),
        (pay, "installment_amount", json!("2500.99")),
        (pay, "refunded_amount", json!("0.01")),
        (pay, "tip_amount", json!("0.01")),
        (pay, "taxes_amount", json!("0.01")),
        (pay, "discounts", json!([{}])),
        (pay, "attempt_number", json!(2)),
        (pay, "attempts", json!([{"status":"failed"}])),
        (pay, "payment_method", json!(null)),
        (method, "id", json!("master")),
        (method, "type", json!("debit_card")),
        (method, "installments", json!(null)),
        (method, "installments", json!(2)),
        (method, "installment_amount", json!("2500.99")),
    ] {
        let mut changed = sample.clone();
        changed.pointer_mut(path).unwrap()[key] = value;
        simulate(
            fixture("ORDTST1"),
            Product::order("pro_accredited", "81", "processed").unwrap(),
            &[USER, &changed.to_string()],
            Err("unexpected checkout test receipt"),
        )
        .await;
    }
}

fn voucher(method: &str) -> serde_json::Value {
    let mut order: serde_json::Value = serde_json::from_str(ONLINE).unwrap();
    order["processing_mode"] = "automatic".into();
    order["status"] = "action_required".into();
    order["status_detail"] = "waiting_payment".into();
    order["total_paid_amount"] = "0".into();
    order["transactions"] = serde_json::json!({"payments":[{
        "id":"PAYTST1", "amount":"2501.00",
        "status":"action_required", "status_detail":"waiting_payment",
        "payment_method":{
            "type":"ticket", "id":method, "barcode_content":"fixture-code",
            "ticket_url":concat!("https://www.mercadopago.com.ar", "/payments/000/ticket")
        }
    }]});
    order
}

#[tokio::test]
async fn tickets_read_only_the_order_after_checking_the_test_seller() {
    assert!(Product::order("other", "81", "action_required").is_err());
    for method in ["rapipago", "pagofacil"] {
        for (id, app, status) in [
            ("ORDTST1", "81", "processing"),
            ("ORDTST1", "81", "processed"),
            ("ORD1", "81", "action_required"),
            ("ORDTST1", "42", "action_required"),
        ] {
            let product = Product::order(method, app, status).unwrap();
            assert!(fixture(id).validate(&product).is_err());
        }
        let calls = simulate(
            fixture("ORDTST1"),
            Product::order(method, "81", "action_required").unwrap(),
            &[USER, &voucher(method).to_string()],
            Ok(()),
        )
        .await;
        assert_eq!(calls.len(), 2);
        assert_eq!(calls[1].target, "/v1/orders/ORDTST1");
    }
}

#[tokio::test]
async fn tickets_reject_the_other_cash_network_in_both_directions() {
    for (expected, actual) in [("rapipago", "pagofacil"), ("pagofacil", "rapipago")] {
        simulate(
            fixture("ORDTST1"),
            Product::order(expected, "81", "action_required").unwrap(),
            &[USER, &voucher(actual).to_string()],
            Err("unexpected checkout test receipt"),
        )
        .await;
    }
}

#[tokio::test]
async fn tickets_reject_incomplete_or_contradictory_vouchers() {
    for method in ["rapipago", "pagofacil"] {
        check_invalid_vouchers(method).await;
    }
}

async fn check_invalid_vouchers(expected: &str) {
    use serde_json::json;
    let tx = "/transactions";
    let pay = "/transactions/payments/0";
    let method = "/transactions/payments/0/payment_method";
    let sample = voucher(expected);
    let duplicate = &sample["transactions"]["payments"][0];
    for (path, key, value) in [
        ("", "status", json!("processing")),
        ("", "status", json!("processed")),
        ("", "status_detail", json!(null)),
        ("", "status_detail", json!("waiting_capture")),
        ("", "processing_mode", json!("manual")),
        ("", "total_paid_amount", json!(null)),
        ("", "total_paid_amount", json!("0.01")),
        ("", "user_id", json!(43)),
        ("/integration_data", "application_id", json!(82)),
        ("", "external_reference", json!("other")),
        ("", "currency", json!("UYU")),
        ("", "country_code", json!("URY")),
        (tx, "payments", json!([duplicate, duplicate])),
        (tx, "refunds", json!([{}])),
        (tx, "cash_outs", json!([{}])),
        (tx, "chargebacks", json!([{}])),
        (pay, "id", json!(null)),
        (pay, "amount", json!("2500.99")),
        (pay, "paid_amount", json!("0.01")),
        (pay, "confirmed_amount", json!("0.01")),
        (pay, "refunded_amount", json!("0.01")),
        (pay, "status", json!("processing")),
        (pay, "status", json!("processed")),
        (pay, "status_detail", json!(null)),
        (pay, "status_detail", json!("waiting_retry")),
        (method, "type", json!("credit_card")),
        (method, "id", json!(null)),
        (method, "barcode_content", json!("  ")),
        (method, "ticket_url", json!(null)),
        (
            method,
            "ticket_url",
            json!("https://example.invalid/payments/000/ticket"),
        ),
    ] {
        let mut changed = sample.clone();
        changed.pointer_mut(path).unwrap()[key] = value;
        simulate(
            fixture("ORDTST1"),
            Product::order(expected, "81", "action_required").unwrap(),
            &[USER, &changed.to_string()],
            Err("unexpected checkout test receipt"),
        )
        .await;
    }
}

#[tokio::test]
async fn contradictory_mode_stops_order_readbacks_even_on_a_later_payment() {
    use serde_json::json;
    let mut receipt = pro_visa();
    receipt["live_mode"] = json!(false);
    receipt["transactions"]["payments"][0]["live_mode"] = json!(false);
    let product = || Product::order("pro_accredited", "81", "processed").unwrap();
    let blocked = Err("unexpected checkout test receipt");
    simulate(
        fixture("ORDTST1"),
        product(),
        &[USER, &receipt.to_string()],
        Ok(()),
    )
    .await;
    for path in ["", "/transactions/payments/0"] {
        let mut changed = receipt.clone();
        changed.pointer_mut(path).unwrap()["live_mode"] = json!(true);
        simulate(
            fixture("ORDTST1"),
            product(),
            &[USER, &changed.to_string()],
            blocked,
        )
        .await;
    }
    let mut unrelated = receipt.clone();
    unrelated["integration_data"]["application_id"] = json!(82);
    simulate(
        fixture("ORDTST1"),
        product(),
        &[USER, &unrelated.to_string()],
        blocked,
    )
    .await;
    receipt["transactions"]["payments"]
        .as_array_mut()
        .unwrap()
        .push(json!({"live_mode":true}));
    simulate(
        fixture("ORDTST1"),
        Product::order("order", "81", "processed").unwrap(),
        &[USER, &receipt.to_string()],
        blocked,
    )
    .await;
}

#[tokio::test]
async fn preference_search_rejects_conflicting_totals_before_mode() {
    let conflict = HIT.replacen('{', r#"{"paging":{"total":2,"offset":0,"limit":1},"#, 1);
    let calls = simulate(
        fixture("pref-3"),
        Product::Preference("81"),
        &[USER, PREF, &conflict],
        Err("preference search was not unique"),
    )
    .await;
    assert_eq!(calls.len(), 3);
}

#[tokio::test]
async fn nested_preference_counts_do_not_replace_identity_or_mode_checks() {
    let hit = HIT.replace(
        r#""total":1"#,
        r#""paging":{"total":1,"offset":0,"limit":2}"#,
    );
    for (response, expected) in [
        (hit.clone(), Ok(())),
        (
            hit.replace("pref-3", "pref-4"),
            Err("unexpected preference search result"),
        ),
        (
            hit.replace("false", "true"),
            Err("preference lookup omitted mode and search reported live mode"),
        ),
        (
            hit.replace("false", "null"),
            Err("preference search did not report mode"),
        ),
        (
            hit.replace(r#""offset":0"#, r#""offset":1"#),
            Err("preference search was not unique"),
        ),
    ] {
        simulate(
            fixture("pref-3"),
            Product::Preference("81"),
            &[USER, PREF, &response],
            expected,
        )
        .await;
    }
}

#[tokio::test]
async fn positional_receipts_stop_before_the_next_read() {
    use serde_json::{Value, json};

    let mut seller = vec![Value::Null; 29];
    seller[0] = json!(42);
    seller[12] = json!(["test_user"]);
    seller[16] = json!("MLA");
    let mut preference = vec![Value::Null; 40];
    preference[0] = json!("pref-3");
    preference[1] = json!(false);
    preference[7] = json!(81);
    preference[8] = json!(42);
    preference[17] = json!("case-7");
    preference[20] = json!([{"currency_id":"ARS","unit_price":1250.50,"quantity":2}]);

    let first = simulate(
        fixture("pref-3"),
        Product::Preference("81"),
        &[&Value::Array(seller).to_string()],
        Err("seller lookup failed"),
    )
    .await;
    assert_eq!(first.len(), 1);
    let second = simulate(
        fixture("pref-3"),
        Product::Preference("81"),
        &[USER, &Value::Array(preference).to_string()],
        Err("preference lookup failed"),
    )
    .await;
    assert_eq!(second.len(), 2);
}

const AR_USER: &str = r#"{"id":42,"country_id":"AR","site_id":"MLA","tags":["test_user"]}"#;

#[tokio::test]
async fn preference_identity_records_both_flags_without_deciding_the_environment() {
    for direct in [
        PREF.to_owned(),
        PREF.replace("{\"id\"", "{\"live_mode\":true,\"id\""),
    ] {
        for page in [
            HIT.to_owned(),
            HIT.replace("false", "true"),
            HIT.replace(r#","live_mode":false"#, ""),
        ] {
            let reads = simulate(
                fixture("pref-3"),
                Product::PreferenceIdentity("81"),
                &[AR_USER, &direct, &page],
                Ok(()),
            )
            .await;
            assert_eq!(reads.len(), 3);
            assert_eq!(reads[1].target, "/checkout/preferences/pref-3");
            assert!(reads[2].target.starts_with("/checkout/preferences/search?"));
        }
    }
}

#[tokio::test]
async fn preference_identity_cannot_override_ownership_or_ambiguity() {
    let preference = || Product::PreferenceIdentity("81");
    for user in [
        USER.to_owned(),
        AR_USER.replace("42", "43"),
        AR_USER.replace("MLA", "MLU"),
        AR_USER.replace("test_user", "other"),
    ] {
        simulate(
            fixture("pref-3"),
            preference(),
            &[&user],
            Err("sandbox seller mismatch"),
        )
        .await;
    }
    for changed in [
        PREF.replace("42", "43"),
        PREF.replace("81", "82"),
        PREF.replace("ARS", "BRL"),
        PREF.replace("1250.50", "1250.51"),
        PREF.replace("case-7", "case-8"),
    ] {
        simulate(
            fixture("pref-3"),
            preference(),
            &[AR_USER, &changed],
            Err("unexpected preference receipt"),
        )
        .await;
    }
    for changed in [
        HIT.replace("pref-3", "pref-4"),
        HIT.replace("81", "82"),
        HIT.replace("42", "43"),
        HIT.replace("MLA", "MLU"),
        HIT.replace("case-7", "case-8"),
    ] {
        simulate(
            fixture("pref-3"),
            preference(),
            &[AR_USER, PREF, &changed],
            Err("unexpected preference search result"),
        )
        .await;
    }
    simulate(
        fixture("pref-3"),
        preference(),
        &[AR_USER, PREF, &HIT.replace("total\":1", "total\":2")],
        Err("preference search was not unique"),
    )
    .await;
}

fn api_card_product(payment: &str) -> Product<'_> {
    Product::Order {
        app: "81",
        status: "processed",
        check: OrderCheck::ApiCard(payment, CardOutcome::Accredited),
    }
}

#[tokio::test]
async fn api_card_approval_requires_the_original_automatic_order_and_visa_transaction() {
    let mut receipt = pro_visa();
    receipt["processing_mode"] = "automatic".into();
    receipt["capture_mode"] = "automatic".into();
    for with_items in [true, false] {
        if !with_items {
            receipt.as_object_mut().unwrap().remove("items");
        }
        let calls = simulate(
            fixture("ORDTST1"),
            api_card_product("PAYTST1"),
            &[AR_USER, &receipt.to_string()],
            Ok(()),
        )
        .await;
        assert_eq!(calls.len(), 2);
        assert_eq!(calls[1].target, "/v1/orders/ORDTST1");
    }
    for value in ["", "PAY", "PAY_other", "ORDTST1"] {
        assert!(
            fixture("ORDTST1")
                .validate(&api_card_product(value))
                .is_err()
        );
    }
    let product = || api_card_product("PAYTST1");
    simulate(
        fixture("ORDTST1"),
        product(),
        &[USER],
        Err("sandbox seller mismatch"),
    )
    .await;
    for (field, value) in [
        ("/user_id", 43.into()),
        ("/integration_data/application_id", 82.into()),
        ("/processing_mode", "manual".into()),
        ("/capture_mode", "manual".into()),
        ("/transactions/payments/0/id", "PAYTST2".into()),
        (
            "/transactions/payments/0/payment_method/id",
            "master".into(),
        ),
        (
            "/transactions/payments/0/payment_method/installments",
            2.into(),
        ),
        ("/transactions/payments/0/paid_amount", "2500.99".into()),
        ("/transactions/payments/0/status_detail", "pending".into()),
        ("/total_amount", "2501.01".into()),
    ] {
        let mut changed = receipt.clone();
        *changed.pointer_mut(field).unwrap() = value;
        simulate(
            fixture("ORDTST1"),
            product(),
            &[AR_USER, &changed.to_string()],
            Err("unexpected checkout test receipt"),
        )
        .await;
    }
    for key in ["order", "payment", "refund", "adjustment", "cart"] {
        let mut changed = receipt.clone();
        match key {
            "order" => changed["live_mode"] = true.into(),
            "payment" => changed["transactions"]["payments"][0]["live_mode"] = true.into(),
            "refund" => {
                changed["transactions"]["refunds"] = serde_json::json!([{"status":"processing"}])
            }
            "adjustment" => changed["marketplace_fee"] = "1.00".into(),
            _ => changed["items"] = serde_json::json!([{"quantity":1,"unit_price":"1.00"}]),
        }
        simulate(
            fixture("ORDTST1"),
            product(),
            &[AR_USER, &changed.to_string()],
            Err("unexpected checkout test receipt"),
        )
        .await;
    }
}

#[tokio::test]
async fn api_card_decline_requires_an_issuer_rejection_and_no_paid_amount() {
    let product = |status| Product::Order {
        app: "81",
        status,
        check: OrderCheck::ApiCard("PAYTST1", CardOutcome::IssuerDeclined),
    };
    let mut receipt = pro_visa();
    receipt["processing_mode"] = "automatic".into();
    receipt["capture_mode"] = "automatic".into();
    receipt["status"] = "failed".into();
    receipt["status_detail"] = "failed".into();
    receipt["total_paid_amount"] = "0.00".into();
    let payment = &mut receipt["transactions"]["payments"][0];
    payment["status"] = "failed".into();
    payment["status_detail"] = "rejected_by_issuer".into();
    payment.as_object_mut().unwrap().remove("paid_amount");
    assert!(fixture("ORDTST1").validate(&product("processed")).is_err());
    let got = simulate(
        fixture("ORDTST1"),
        product("failed"),
        &[AR_USER, &receipt.to_string()],
        Ok(()),
    )
    .await;
    assert_eq!(got.len(), 2);
    assert_eq!(got[1].target, "/v1/orders/ORDTST1");
    let mut explicit = receipt.clone();
    explicit.as_object_mut().unwrap().remove("items");
    for key in ["paid_amount", "confirmed_amount"] {
        explicit["transactions"]["payments"][0][key] = "0".into();
    }
    simulate(
        fixture("ORDTST1"),
        product("failed"),
        &[AR_USER, &explicit.to_string()],
        Ok(()),
    )
    .await;
    let failure = Err("unexpected checkout test receipt");
    explicit
        .as_object_mut()
        .unwrap()
        .remove("total_paid_amount");
    simulate(
        fixture("ORDTST1"),
        product("failed"),
        &[AR_USER, &explicit.to_string()],
        failure,
    )
    .await;
    simulate(
        fixture("ORDTST1"),
        api_card_product("PAYTST1"),
        &[AR_USER, &receipt.to_string()],
        failure,
    )
    .await;
    let row = "/transactions/payments/0";
    for (ptr, key, value) in [
        ("", "status", "processed".into()),
        ("", "status_detail", "pending".into()),
        ("", "total_paid_amount", serde_json::Value::Null),
        ("", "total_paid_amount", "0.01".into()),
        ("", "live_mode", true.into()),
        (row, "id", "PAYTST2".into()),
        (row, "status", "processed".into()),
        (row, "status_detail", "processing_error".into()),
        (row, "paid_amount", "0.01".into()),
        (row, "confirmed_amount", "0.01".into()),
        (row, "refunded_amount", "1".into()),
        (row, "live_mode", true.into()),
        (
            "/transactions",
            "refunds",
            serde_json::json!([{"status":"processing"}]),
        ),
    ] {
        let mut changed = receipt.clone();
        changed.pointer_mut(ptr).unwrap()[key] = value;
        simulate(
            fixture("ORDTST1"),
            product("failed"),
            &[AR_USER, &changed.to_string()],
            failure,
        )
        .await;
    }
}

#[test]
fn only_refund_products_require_the_independent_refund_amount() {
    let unused = |_: &str| panic!("unexpected refund configuration lookup");
    assert!(matches!(
        CardOutcome::from_product("api_card_accredited", unused),
        Ok(CardOutcome::Accredited)
    ));
    assert!(matches!(
        CardOutcome::from_product("api_card_declined", unused),
        Ok(CardOutcome::IssuerDeclined)
    ));
    assert!(CardOutcome::from_product("api_card_unknown", unused).is_err());
    for kind in [
        "api_card_refund_failed",
        "api_card_auto_refund_failed",
        "api_card_auto_partial_refund",
    ] {
        assert!(CardOutcome::from_product(kind, |_| Err("missing amount")).is_err());
    }
}

#[tokio::test]
async fn failed_partial_refund_requires_a_single_failed_record_on_the_captured_payment() {
    check_failed_refund("api_card_refund_failed", "manual", "automatic").await;
}

#[tokio::test]
async fn automatic_failed_partial_refund_rejects_other_or_missing_capture_modes() {
    check_failed_refund("api_card_auto_refund_failed", "automatic", "manual").await;
}

async fn check_failed_refund(kind: &str, capture: &str, other: &str) {
    use serde_json::json;
    let product = |amount: u64| Product::Order {
        app: "81",
        status: "processed",
        check: OrderCheck::ApiCard(
            "PAYTST1",
            CardOutcome::from_product(kind, |name| {
                assert_eq!(name, "COBRIZO_TEST_REFUND_CENTS");
                Ok(amount.to_string())
            })
            .unwrap(),
        ),
    };
    let mut receipt = pro_visa();
    receipt["processing_mode"] = json!("automatic");
    receipt["capture_mode"] = json!(capture);

    let failed =
        json!({"id":"REFTST1","transaction_id":"PAYTST1","amount":"501.00","status":"failed"});
    receipt["transactions"]["refunds"] = json!([failed]);
    let sale = || fixture("ORDTST1");
    for with_items in [true, false] {
        if !with_items {
            receipt.as_object_mut().unwrap().remove("items");
        }
        let calls = simulate(
            sale(),
            product(50_100),
            &[AR_USER, &receipt.to_string()],
            Ok(()),
        )
        .await;
        assert_eq!(calls.len(), 2);
        assert_eq!(calls[1].target, "/v1/orders/ORDTST1");
    }
    for amount in [0, 250_100, 250_101] {
        assert!(sale().validate(&product(amount)).is_err());
    }
    let mut missing = receipt.clone();
    missing.as_object_mut().unwrap().remove("capture_mode");
    simulate(
        sale(),
        product(50_100),
        &[AR_USER, &missing.to_string()],
        Err("unexpected checkout test receipt"),
    )
    .await;
    for (path, wrong) in [
        ("/processing_mode", json!("manual")),
        ("/capture_mode", json!(other)),
        ("/capture_mode", json!("automatic_async")),
        ("/capture_mode", json!(null)),
        ("/status_detail", json!("partially_refunded")),
        ("/total_paid_amount", json!("2000")),
        ("/transactions/payments/0/paid_amount", json!("2000")),
        ("/transactions/refunds", json!([])),
        ("/transactions/refunds", json!([failed, failed])),
        ("/transactions/refunds/0/amount", json!("501.01")),
        ("/transactions/refunds/0/status", json!("processed")),
        ("/transactions/refunds/0/transaction_id", json!("PAYTST2")),
        ("/transactions/refunds/0/id", json!("PAYTST1")),
    ] {
        let mut changed = receipt.clone();
        *changed.pointer_mut(path).unwrap() = wrong;
        simulate(
            sale(),
            product(50_100),
            &[AR_USER, &changed.to_string()],
            Err("unexpected checkout test receipt"),
        )
        .await;
    }
    receipt["transactions"]["payments"][0]["refunded_amount"] = json!("501.00");
    simulate(
        sale(),
        product(50_100),
        &[AR_USER, &receipt.to_string()],
        Err("unexpected checkout test receipt"),
    )
    .await;
}

fn partial_refund_product(
    amount: &str,
    refund: Option<&str>,
) -> Result<Product<'static>, &'static str> {
    let outcome = CardOutcome::from_product("api_card_auto_partial_refund", |name| match name {
        "COBRIZO_TEST_REFUND_CENTS" => Ok(amount.into()),
        "COBRIZO_TEST_REFUND" => refund.map(str::to_owned).ok_or("missing refund identifier"),
        _ => panic!("unexpected configuration lookup"),
    })?;
    Ok(Product::Order {
        app: "81",
        status: "processed",
        check: OrderCheck::ApiCard("PAYTST1", outcome),
    })
}

#[test]
fn automatic_partial_refund_requires_an_independent_id_and_partial_cents() {
    let valid = |amount, id| {
        partial_refund_product(amount, id)
            .and_then(|product| fixture("ORDTST1").validate(&product))
            .is_ok()
    };
    assert!(valid("50100", Some("REFTST1")));
    let too_long = "a".repeat(65);
    for id in [
        None,
        Some(""),
        Some("ORDTST1"),
        Some("PAYTST1"),
        Some("REF/1"),
        Some(&too_long),
    ] {
        assert!(!valid("50100", id));
    }
    for amount in ["", "501.00", "0", "250100", "250101"] {
        assert!(!valid(amount, Some("REFTST1")));
    }
}

#[tokio::test]
async fn automatic_partial_refund_requires_one_linked_reversal_and_full_gross_amounts() {
    use serde_json::json;
    let product = || partial_refund_product("50100", Some("REFTST1")).unwrap();
    let mut receipt = pro_visa();
    receipt["processing_mode"] = json!("automatic");
    receipt["capture_mode"] = json!("automatic");
    receipt["status_detail"] = json!("partially_refunded");
    let refund = json!({
        "id":"REFTST1", "transaction_id":"PAYTST1", "amount":"501.00", "status":"processed"
    });
    receipt["transactions"]["refunds"] = json!([refund]);
    let payment = &mut receipt["transactions"]["payments"][0];
    payment["status_detail"] = json!("partially_refunded");
    payment["refunded_amount"] = json!("501");
    payment["confirmed_amount"] = json!("2501.00");
    for with_items in [true, false] {
        if !with_items {
            receipt.as_object_mut().unwrap().remove("items");
        }
        let calls = simulate(
            fixture("ORDTST1"),
            product(),
            &[AR_USER, &receipt.to_string()],
            Ok(()),
        )
        .await;
        assert_eq!(calls.len(), 2);
        assert_eq!(calls[1].target, "/v1/orders/ORDTST1");
    }

    let tx = "/transactions";
    let pay = "/transactions/payments/0";
    let row = "/transactions/refunds/0";
    let mismatch = Err("unexpected checkout test receipt");
    // Matching refund and payment amounts alone cannot establish this intent.
    simulate(
        fixture("ORDTST1"),
        partial_refund_product("50099", Some("REFTST1")).unwrap(),
        &[AR_USER, &receipt.to_string()],
        mismatch,
    )
    .await;
    let mut missing = receipt.clone();
    missing.as_object_mut().unwrap().remove("capture_mode");
    simulate(
        fixture("ORDTST1"),
        product(),
        &[AR_USER, &missing.to_string()],
        mismatch,
    )
    .await;
    let payment = &receipt["transactions"]["payments"][0];
    for (path, field, value) in [
        ("", "processing_mode", json!("manual")),
        ("", "capture_mode", json!("manual")),
        ("", "capture_mode", json!("automatic_async")),
        ("", "capture_mode", json!(null)),
        ("", "status", json!("refunded")),
        ("", "status_detail", json!("accredited")),
        ("", "total_amount", json!("2000")),
        ("", "total_paid_amount", json!("2000")),
        ("", "marketplace_fee", json!("0.01")),
        ("", "live_mode", json!(true)),
        (tx, "payments", json!([payment, payment])),
        (tx, "cash_outs", json!([{}])),
        (tx, "chargebacks", json!([{}])),
        (tx, "refunds", json!([])),
        (tx, "refunds", json!([refund, refund])),
        (pay, "id", json!("PAYTST2")),
        (pay, "status", json!("failed")),
        (pay, "status_detail", json!("accredited")),
        (pay, "amount", json!("2000.00")),
        (pay, "paid_amount", json!("2000.00")),
        (pay, "confirmed_amount", json!("2000.00")),
        (pay, "refunded_amount", json!(null)),
        (pay, "refunded_amount", json!("501.01")),
        (pay, "refunded_amount", json!("501.001")),
        (pay, "live_mode", json!(true)),
        (pay, "attempts", json!([{"status":"failed"}])),
        (
            "/transactions/payments/0/payment_method",
            "id",
            json!("master"),
        ),
        (row, "id", json!(null)),
        (row, "id", json!("REFTST2")),
        (row, "id", json!("PAYTST1")),
        (row, "id", json!("ORDTST1")),
        (row, "transaction_id", json!("PAYTST2")),
        (row, "amount", json!("500.99")),
        (row, "amount", json!("501.001")),
        (row, "status", json!("processing")),
        (row, "status", json!("failed")),
    ] {
        let mut changed = receipt.clone();
        changed.pointer_mut(path).unwrap()[field] = value;
        simulate(
            fixture("ORDTST1"),
            product(),
            &[AR_USER, &changed.to_string()],
            mismatch,
        )
        .await;
    }
}
