//! Strict reads for a pre-existing full-price QR purchase and its eventual full refund.
use std::ffi::OsStr;

use super::{Expected, POS, USER, common, fixture, required, required_id, sequence};
use cobrizo::{Client, Id, order::OrderResponse, qr::Mode};
use serde_json::{Value, json};

type Result<T> = std::result::Result<T, &'static str>;

struct Purchase {
    expected: Expected,
    payment: Id,
    cents: u64,
    mode: Mode,
    outcome: Outcome,
}

enum Outcome {
    Accredited,
    FullyRefunded(Id),
}

fn qr_mode(value: &str) -> Option<Mode> {
    match value {
        "dynamic" => Some(Mode::Dynamic),
        "static" => Some(Mode::Static),
        "hybrid" => Some(Mode::Hybrid),
        _ => None,
    }
}

impl Purchase {
    fn new(expected: Expected, payment: Id, cents: &str, mode: Option<&OsStr>) -> Result<Self> {
        expected.validate()?;
        let mode = match mode {
            None => Mode::Dynamic,
            Some(value) => value.to_str().and_then(qr_mode).ok_or("invalid QR mode")?,
        };
        let valid_payment = payment.as_str().strip_prefix("PAY").is_some_and(|suffix| {
            (1..=61).contains(&suffix.len()) && suffix.bytes().all(|b| b.is_ascii_alphanumeric())
        });
        let amount = cents
            .parse::<u64>()
            .ok()
            .filter(|n| *n > 0 && n.to_string() == cents);
        if !valid_payment {
            return Err("invalid QR payment ID");
        }
        Ok(Self {
            expected,
            payment,
            cents: amount.ok_or("invalid QR cents")?,
            mode,
            outcome: Outcome::Accredited,
        })
    }

    fn after_full_refund(mut self, id: Id) -> Result<Self> {
        if id == self.payment
            || id == self.expected.order
            || !(1..=64).contains(&id.as_str().len())
            || !id.as_str().bytes().all(|b| b.is_ascii_alphanumeric())
        {
            return Err("invalid QR refund ID");
        }
        self.outcome = Outcome::FullyRefunded(id);
        Ok(self)
    }

    async fn read(&self, client: &Client) -> Result<()> {
        let pos = self.expected.verified_register(client).await?;
        // Same endpoint as qr().get. The general model also exposes chargebacks,
        // cash-outs, splits and payment adjustments in this one snapshot.
        let order = client
            .order()
            .get(&self.expected.order)
            .await
            .map_err(|_| "QR order lookup failed")?;
        self.matches(&order, &pos)
            .then_some(())
            .ok_or(match self.outcome {
                Outcome::Accredited => "QR accreditation not established",
                Outcome::FullyRefunded(_) => "QR full refund not established",
            })
    }

    fn matches(&self, order: &OrderResponse, pos: &str) -> bool {
        let Some([payment]) = order
            .transactions
            .as_ref()
            .and_then(|t| t.payments.as_deref())
        else {
            return false;
        };
        let Some(config) = &order.config else {
            return false;
        };
        let Some(qr) = &config.qr else { return false };
        let full = |v: &cobrizo::Amount| v.to_minor_units(2) == Some(self.cents);
        let zero = |v: &cobrizo::Amount| v.to_minor_units(2) == Some(0);
        let outcome_matches = match &self.outcome {
            Outcome::Accredited => {
                order.status.as_deref() == Some("processed")
                    && matches!(
                        order.status_detail.as_deref(),
                        Some("processed" | "accredited")
                    )
                    && payment.status.as_deref() == Some("processed")
                    && payment.status_detail.as_deref() == Some("accredited")
                    && payment.refunded_amount.as_ref().is_none_or(zero)
                    && super::simple_cart(order, self.cents)
            }
            Outcome::FullyRefunded(id) => {
                let Some([refund]) = order
                    .transactions
                    .as_ref()
                    .and_then(|tx| tx.refunds.as_deref())
                else {
                    return false;
                };
                order.status.as_deref() == Some("refunded")
                    && order.status_detail.as_deref() == Some("refunded")
                    && payment.status.as_deref() == Some("refunded")
                    && payment.status_detail.as_deref() == Some("refunded")
                    && payment.refunded_amount.as_ref().is_some_and(full)
                    && refund.id.as_ref() == Some(id)
                    && refund.transaction_id.as_deref() == Some(self.payment.as_str())
                    && refund.status.as_deref() == Some("processed")
                    && refund.amount.as_ref().is_some_and(full)
                    && refund.items.as_ref().is_none_or(Vec::is_empty)
                    && super::full_price_cart(order, self.cents)
            }
        };
        let expected = &self.expected;
        order.id == expected.order
            && !order.reports_live_mode()
            && order.user_id.as_ref() == Some(&expected.seller)
            && order
                .integration_data
                .as_ref()
                .and_then(|d| d.application_id.as_ref())
                == Some(&expected.app)
            && order.external_reference.as_ref() == Some(&expected.reference)
            && order.kind.as_deref() == Some("qr")
            && order.country_code.as_deref() == Some("ARG")
            && order.currency.as_ref().is_some_and(|c| c.as_str() == "ARS")
            && order.processing_mode.as_deref() == Some("automatic")
            && config.point.is_none()
            && config.online.is_none()
            && config.split_rules.is_none()
            && qr.external_pos_id.as_deref() == Some(pos)
            && qr.mode.as_deref().and_then(qr_mode) == Some(self.mode)
            && outcome_matches
            && order.total_amount.as_ref().is_some_and(full)
            && order.total_paid_amount.as_ref().is_some_and(full)
            && payment.id.as_ref() == Some(&self.payment)
            && payment.amount.as_ref().is_some_and(full)
            && payment.paid_amount.as_ref().is_some_and(full)
            && payment.confirmed_amount.as_ref().is_none_or(full)
            && payment.installment_amount.as_ref().is_none_or(full)
            && payment.payment_method.as_ref().is_none_or(|method| {
                method.installments.is_none_or(|n| n == 1)
                    && method.installment_amount.as_ref().is_none_or(full)
            })
            && payment.tip_amount.as_ref().is_none_or(zero)
            && payment.taxes_amount.as_ref().is_none_or(zero)
            && payment.discounts.as_ref().is_none_or(Vec::is_empty)
            && payment.attempt_number.is_none_or(|n| n == 1)
            && payment.attempts.as_ref().is_none_or(Vec::is_empty)
    }
}

#[tokio::test]
#[ignore = "requires a known full-price test purchase from a dedicated Argentine QR application"]
async fn isolated_qr_accredited_readback() -> Result<()> {
    if std::env::var_os("CI").is_some()
        || required("COBRIZO_TEST_CONTEXT")? != "confirmed-dedicated-mla-qr-accreditation"
    {
        return Err("QR accreditation readback disabled");
    }
    private_purchase()?.read(&private_client()?).await
}

#[tokio::test]
#[ignore = "requires a known fully refunded test purchase and the original refund receipt"]
async fn isolated_qr_refunded_readback() -> Result<()> {
    if std::env::var_os("CI").is_some()
        || required("COBRIZO_TEST_CONTEXT")? != "confirmed-dedicated-mla-qr-full-refund"
    {
        return Err("QR refund readback disabled");
    }
    let sale = private_purchase()?.after_full_refund(required_id("COBRIZO_TEST_REFUND")?)?;
    sale.read(&private_client()?).await
}

fn private_purchase() -> Result<Purchase> {
    Purchase::new(
        super::private_order()?,
        required_id("COBRIZO_TEST_PAYMENT")?,
        &required("COBRIZO_TEST_CENTS")?,
        std::env::var_os("COBRIZO_TEST_QR_MODE").as_deref(),
    )
}

fn private_client() -> Result<Client> {
    Client::new(&required("COBRIZO_TEST_ACCESS_TOKEN")?)
        .map_err(|_| "test client initialization failed")
}

fn purchase(mode: Option<&str>) -> Result<Purchase> {
    Purchase::new(
        fixture(),
        "PAY5".parse().unwrap(),
        "2470",
        mode.map(OsStr::new),
    )
}

fn receipt() -> Value {
    json!({
        "id":"ORD4","type":"qr","user_id":1,"external_reference":"sample",
        "country_code":"ARG","currency":"ARS","integration_data":{"application_id":2},
        "processing_mode":"automatic","config":{"qr":{"external_pos_id":"POS3","mode":"dynamic"}},
        "items":[{"title":"Sample","unit_measure":"unit","quantity":2,"unit_price":"12.35"}],
        "status":"processed","status_detail":"processed","total_amount":"24.70","total_paid_amount":"24.7",
        "transactions":{"payments":[{"id":"PAY5","amount":"24.7","paid_amount":"24.70",
        "status":"processed","status_detail":"accredited"}]}
    })
}

async fn simulate(order: &Value) -> Result<()> {
    simulate_sale(&purchase(None)?, order).await
}

async fn simulate_sale(sale: &Purchase, order: &Value) -> Result<()> {
    let (client, listener) = common::listener();
    let replies = vec![
        (200, USER.to_owned()),
        (200, POS.to_owned()),
        (200, order.to_string()),
    ];
    let server = tokio::spawn(sequence::serve(listener, replies));
    let result = sale.read(&client).await;
    let requests = server.await.unwrap();
    assert_eq!(requests.len(), 3);
    for (request, path) in requests
        .iter()
        .zip(["/users/me", "/v2/pos/3", "/v1/orders/ORD4"])
    {
        assert_eq!(request.method, "GET");
        assert_eq!(request.target, path);
        assert!(request.body.is_empty());
        assert!(!request.headers.contains_key("x-idempotency-key"));
    }
    result
}

#[tokio::test]
async fn expired_qr_matches_identity_but_fails_accreditation() {
    let mut expired = receipt();
    expired["status"] = json!("expired");
    expired["status_detail"] = json!("expired");
    expired.as_object_mut().unwrap().remove("total_paid_amount");
    let payment = &mut expired["transactions"]["payments"][0];
    payment["status"] = json!("expired");
    payment["status_detail"] = json!("expired");
    payment.as_object_mut().unwrap().remove("paid_amount");

    assert_eq!(
        super::read_fixtures(&[USER, POS, &expired.to_string()]).await,
        Ok(())
    );
    assert_eq!(
        simulate(&expired).await,
        Err("QR accreditation not established")
    );
}

#[tokio::test]
async fn qr_approval_requires_payment_evidence_even_with_the_right_identity() {
    let mut paid = receipt();
    assert_eq!(simulate(&paid).await, Ok(()));
    paid["status_detail"] = json!("accredited");
    paid["transactions"]["payments"][0]["refunded_amount"] = json!("0.00");
    paid["transactions"]["payments"][0]["payment_method"] =
        json!({"installments": 1, "installment_amount": "24.70"});
    assert_eq!(simulate(&paid).await, Ok(()));
    let canceled = serde_json::from_str::<Value>(super::ORDER).unwrap();
    assert!(simulate(&canceled).await.is_err());
}

#[test]
fn qr_approval_requires_the_exact_expected_mode() {
    for (configured, expected) in [
        (None, "dynamic"),
        (Some("dynamic"), "dynamic"),
        (Some("static"), "static"),
        (Some("hybrid"), "hybrid"),
    ] {
        let sale = purchase(configured).unwrap();
        let mut body = receipt();
        for actual in ["dynamic", "static", "hybrid", "future", ""] {
            body["config"]["qr"]["mode"] = json!(actual);
            assert_eq!(
                sale.matches(&serde_json::from_value(body.clone()).unwrap(), "POS3"),
                actual == expected,
                "configured {configured:?}, received {actual:?}"
            );
        }
        body["config"]["qr"].as_object_mut().unwrap().remove("mode");
        assert!(!sale.matches(&serde_json::from_value(body).unwrap(), "POS3"));
    }
}

#[test]
fn qr_approval_rejects_ambiguous_expectations() {
    for mode in [
        "",
        " ",
        "STATIC",
        "dynamic ",
        " hybrid",
        "static,hybrid",
        "future",
    ] {
        assert!(purchase(Some(mode)).is_err(), "accepted {mode:?}");
    }
    for cents in ["0", "0001", "+1", "-1", "1.00", "18446744073709551616"] {
        assert!(Purchase::new(fixture(), "PAY5".parse().unwrap(), cents, None).is_err());
    }
    for payment in ["PAY", "ORD4", "PAY/5", "PAY5?name"] {
        assert!(Purchase::new(fixture(), payment.parse().unwrap(), "2470", None).is_err());
    }
}

#[test]
fn qr_approval_rejects_conflicting_identity_state_and_adjustments() {
    let valid = receipt();
    let tx = "/transactions";
    let p = "/transactions/payments/0";
    let row = &valid["transactions"]["payments"][0];
    let purchase = purchase(None).unwrap();
    let check = |body: Value| purchase.matches(&serde_json::from_value(body).unwrap(), "POS3");
    assert!(check(valid.clone()));
    for (path, key, value) in [
        ("", "id", json!("ORD6")),
        ("", "user_id", json!(99)),
        ("/integration_data", "application_id", json!(99)),
        ("", "external_reference", json!("other")),
        ("", "live_mode", json!(true)),
        ("", "country_code", json!("URY")),
        ("", "currency", json!("USD")),
        ("", "type", json!("point")),
        ("", "processing_mode", json!("manual")),
        ("/config/qr", "external_pos_id", json!("other")),
        ("/config/qr", "mode", json!("hybrid")),
        ("/config/qr", "mode", Value::Null),
        ("/config", "point", json!({})),
        ("", "status", json!("expired")),
        ("", "status_detail", json!("partially_refunded")),
        ("", "total_paid_amount", Value::Null),
        ("", "total_amount", json!("24.69")),
        ("", "total_paid_amount", json!("24.700")),
        ("", "marketplace_fee", json!("0.01")),
        ("", "discounts", json!({"payment_methods":[{}]})),
        ("", "splits", json!([{}])),
        ("", "items", Value::Null),
        ("/items/0", "currency_id", json!("USD")),
        ("/items/0", "unit_price", json!("12.34")),
        ("/items/0", "quantity", json!(u64::MAX)),
        (tx, "payments", json!([])),
        (tx, "payments", json!([row, row])),
        (tx, "refunds", json!([{"status":"processing"}])),
        (tx, "chargebacks", json!([{}])),
        (tx, "cash_outs", json!([{}])),
        (p, "id", json!("PAY6")),
        (p, "live_mode", json!(true)),
        (p, "status", json!("processing")),
        (p, "status_detail", json!("in_review")),
        (p, "status_detail", json!("partially_refunded")),
        (p, "amount", json!("24.69")),
        (p, "paid_amount", Value::Null),
        (p, "paid_amount", json!("24.69")),
        (p, "refunded_amount", json!("0.01")),
        (p, "confirmed_amount", json!("24.69")),
        (p, "installment_amount", json!("0.01")),
        (
            p,
            "payment_method",
            json!({"installments":1,"installment_amount":"0.01"}),
        ),
        (p, "payment_method", json!({"installments":0})),
        (p, "payment_method", json!({"installments":2})),
        (p, "tip_amount", json!("0.01")),
        (p, "taxes_amount", json!("0.01")),
        (p, "attempt_number", json!(2)),
        (p, "attempts", json!([{}])),
        (p, "discounts", json!({})),
        (p, "discounts", json!([{}])),
    ] {
        let mut changed = valid.clone();
        changed.pointer_mut(path).unwrap()[key] = value;
        assert!(!check(changed), "accepted {path}/{key}");
    }
}

fn fully_refunded() -> Value {
    let mut value = receipt();
    value["status"] = json!("refunded");
    value["status_detail"] = json!("refunded");
    let payment = &mut value["transactions"]["payments"][0];
    payment["status"] = json!("refunded");
    payment["status_detail"] = json!("refunded");
    payment["refunded_amount"] = json!("24.70");
    value["transactions"]["refunds"] = json!([{
        "id":"REF6", "transaction_id":"PAY5", "amount":"24.7", "status":"processed"
    }]);
    value
}

#[tokio::test]
async fn only_the_requested_qr_outcome_passes_three_read_only_lookups() -> Result<()> {
    let refunded = fully_refunded();
    assert!(simulate(&refunded).await.is_err());
    let check = purchase(None)?.after_full_refund("REF6".parse().unwrap())?;
    assert!(simulate_sale(&check, &receipt()).await.is_err());
    assert_eq!(simulate_sale(&check, &refunded).await, Ok(()));
    Ok(())
}

#[test]
fn qr_refund_requires_the_original_receipt_payment_and_totals() {
    let sale = purchase(None)
        .unwrap()
        .after_full_refund("REF6".parse().unwrap())
        .unwrap();
    let check = |body: Value| sale.matches(&serde_json::from_value(body).unwrap(), "POS3");
    let valid = fully_refunded();
    let row = &valid["transactions"]["refunds"][0];
    let tx = "/transactions";
    let p = "/transactions/payments/0";
    let r = "/transactions/refunds/0";
    assert!(check(valid.clone()));
    for (path, key, value) in [
        ("", "id", json!("ORD7")),
        ("", "status", json!("processed")),
        ("", "status_detail", json!("partially_refunded")),
        ("", "live_mode", json!(true)),
        ("", "splits", json!([{}])),
        ("/config/qr", "mode", json!("static")),
        ("/items/0", "quantity", json!(3)),
        (tx, "cash_outs", json!([{}])),
        (tx, "chargebacks", json!([{}])),
        (tx, "refunds", Value::Null),
        (tx, "refunds", json!([])),
        (tx, "refunds", json!([row, row])),
        (p, "id", json!("PAY7")),
        (p, "live_mode", json!(true)),
        (p, "status", json!("processed")),
        (p, "status_detail", json!("accredited")),
        (p, "paid_amount", json!("24.69")),
        (p, "refunded_amount", Value::Null),
        (p, "refunded_amount", json!("0.00")),
        (p, "refunded_amount", json!("24.69")),
        (p, "refunded_amount", json!("24.700")),
        (r, "items", json!([{"amount":"0.01"}])),
        (r, "id", Value::Null),
        (r, "id", json!("REF7")),
        (r, "transaction_id", json!("PAY7")),
        (r, "amount", json!("24.69")),
        (r, "amount", Value::Null),
        (r, "status", json!("processing")),
        (r, "status", json!("failed")),
        (r, "status", json!("unknown")),
    ] {
        let mut changed = valid.clone();
        changed.pointer_mut(path).unwrap()[key] = value;
        assert!(!check(changed), "accepted {path}/{key}");
    }
    for invalid in ["PAY5", "ORD4", "REF/6", "REF?6"] {
        assert!(
            purchase(None)
                .unwrap()
                .after_full_refund(invalid.parse().unwrap())
                .is_err()
        );
    }
}
