//! Checkout API on loopback. One automatic ARS sale, no notification ID.
//! Only the manifest is signed. A test receipt must corroborate the sale.
mod common;

use cobrizo::{
    Amount, Client, Id,
    order::OrderResponse,
    webhook::{Delivery, Notification},
};
use serde_json::{Value, json};
use std::time::{Duration, UNIX_EPOCH};

const ORDER: &str = "ORDTST00000000000000000000000001";
const PAYMENT: &str = "PAYTST1";
// Python hmac.digest with the public vector from docs/notifications.md,
// lowercase ORDER, request ID Req-7 and a fixed millisecond clock.
const SIGNATURE: &str =
    "ts=1742505638683,v1=5c434d5398ac898e41a69be148f6c5c9c8d6235dcd1d52080f55a07474dbc2bc";

fn notice() -> Value {
    json!({
        "type":"order", "action":"order.processed", "live_mode":false,
        "data":{"id":ORDER, "type":"online", "status":"processed", "status_detail":"accredited"}
    })
}

fn receipt() -> Value {
    json!({
        "id":ORDER, "type":"online", "processing_mode":"automatic", "live_mode":false,
        "user_id":42, "integration_data":{"application_id":43}, "external_reference":"sale-7",
        "country_code":"ARG", "currency":"ARS", "total_amount":"25.01", "total_paid_amount":"25.01",
        "status":"processed", "status_detail":"accredited",
        "transactions":{"refunds":[], "chargebacks":[], "payments":[{
            "id":PAYMENT, "live_mode":false, "amount":"25.01", "paid_amount":"25.01",
            "confirmed_amount":"25.01", "refunded_amount":"0",
            "status":"processed", "status_detail":"accredited"
        }]}
    })
}

// This fixture deliberately requires explicit test flags in addition to the
// isolated client and known seller. Omitted flags do not establish test mode.
fn matches_sale(order: &OrderResponse, stored: &Id) -> bool {
    let Some(tx) = order.transactions.as_ref() else {
        return false;
    };
    let Some([payment]) = tx.payments.as_deref() else {
        return false;
    };
    let cents = |amount: &Option<Amount>| amount.as_ref().and_then(|a| a.to_minor_units(2));
    &order.id == stored
        && order.live_mode == Some(false)
        && payment.live_mode == Some(false)
        && order.kind.as_deref() == Some("online")
        && order.processing_mode.as_deref() == Some("automatic")
        && order.user_id.as_ref().map(Id::as_str) == Some("42")
        && order
            .integration_data
            .as_ref()
            .and_then(|data| data.application_id.as_ref())
            .map(Id::as_str)
            == Some("43")
        && order.external_reference.as_deref() == Some("sale-7")
        && order.country_code.as_deref() == Some("ARG")
        && order.currency.as_ref().is_some_and(|c| c.as_str() == "ARS")
        && order.status.as_deref() == Some("processed")
        && order.status_detail.as_deref() == Some("accredited")
        && payment.id.as_ref().map(Id::as_str) == Some(PAYMENT)
        && payment.status == order.status
        && payment.status_detail == order.status_detail
        && [
            &order.total_amount,
            &order.total_paid_amount,
            &payment.amount,
            &payment.paid_amount,
            &payment.confirmed_amount,
        ]
        .into_iter()
        .all(|amount| cents(amount) == Some(2501))
        && cents(&payment.refunded_amount) == Some(0)
        && order.splits.as_ref().is_none_or(Vec::is_empty)
        && tx.cash_outs.as_ref().is_none_or(Vec::is_empty)
        && tx.refunds.as_ref().is_some_and(Vec::is_empty)
        && tx.chargebacks.as_ref().is_some_and(Vec::is_empty)
}

// Model only the first credit for this sale. A real receiver persists
// transitions and reconciles later events such as refunds independently.
async fn receive(
    client: &Client,
    credited: &mut bool,
    signature: &str,
    query_id: &str,
    body: &Value,
) -> bool {
    let now = UNIX_EPOCH + Duration::from_millis(1_742_505_638_683);
    let Ok(manifest) = Delivery::from_values(&[signature], &["Req-7"], &[query_id])
        .and_then(|d| d.verify_at(b"public-vector", now, Duration::from_secs(60)))
    else {
        return false;
    };
    let Ok(event) = Notification::parse(&serde_json::to_vec(body).unwrap()) else {
        return false;
    };
    if !manifest.matches_resource_id(ORDER)
        || event.resource_id != ORDER
        || event.topic != "order"
        || event.product.as_deref() != Some("online")
        || event.action.as_deref() != Some("order.processed")
        || event.live_mode != Some(false)
        || *credited
    {
        return false;
    }
    let stored = ORDER.parse().unwrap();
    let current = client.order().get(&stored).await.unwrap();
    *credited = matches_sale(&current, &stored);
    *credited
}

fn assert_lookup(request: common::Request) {
    assert_eq!(request.method, "GET");
    assert_eq!(request.target, format!("/v1/orders/{ORDER}"));
    assert_eq!(request.headers["authorization"], "Bearer fixture");
    assert!(!request.headers.contains_key("x-idempotency-key"));
    assert!(request.body.is_empty());
}

#[tokio::test]
async fn conflicting_routes_cannot_trigger_a_lookup_even_with_a_valid_signature() {
    let (client, mut requests) = common::mock(200, &receipt().to_string());
    let mut credited = false;
    for (path, value) in [
        ("/data/id", json!("ORDTST2")),
        ("/data/id", Value::Null),
        ("/data/type", json!("qr")),
        ("/type", json!("payment")),
        ("/action", json!("order.refunded")),
        ("/live_mode", json!(true)),
        ("/live_mode", Value::Null),
    ] {
        let mut changed = notice();
        *changed.pointer_mut(path).unwrap() = value;
        assert!(!receive(&client, &mut credited, SIGNATURE, ORDER, &changed).await);
    }
    assert!(!receive(&client, &mut credited, SIGNATURE, "ORDTST2", &notice()).await);
    // A genuine signature for a different resource cannot authorize this lookup.
    let other =
        "ts=1742505638683,v1=9f7945a773a7ef79c1296f378ebc52b6f650533a2b395c7f8e78f05c931613e7";
    assert!(!receive(&client, &mut credited, other, "ORD42", &notice()).await);
    assert!(!credited);
    assert!(matches!(
        requests.try_recv(),
        Err(tokio::sync::oneshot::error::TryRecvError::Empty)
    ));
}

#[tokio::test]
async fn a_processed_notice_can_precede_accreditation_and_be_delivered_twice() {
    let mut pending = receipt();
    pending["status"] = json!("processing");
    pending["status_detail"] = json!("in_process");
    // Keep both IDs and amounts intact to isolate the status checks.
    pending["transactions"]["payments"][0]["status"] = json!("processing");
    pending["transactions"]["payments"][0]["status_detail"] = json!("in_process");
    let mut credited = false;
    let body = notice();
    let (client, mut first) = common::mock(200, &pending.to_string());
    assert!(!receive(&client, &mut credited, SIGNATURE, ORDER, &body).await);
    assert!(!credited);
    assert_lookup(first.try_recv().unwrap());

    let (client, mut second) = common::mock(200, &receipt().to_string());
    let lowercase = ORDER.to_ascii_lowercase();
    assert!(receive(&client, &mut credited, SIGNATURE, &lowercase, &body).await);
    assert_lookup(second.try_recv().unwrap());
    // The listener has closed. No second read or second credit is allowed.
    assert!(!receive(&client, &mut credited, SIGNATURE, ORDER, &body).await);
    assert!(credited);
}

#[tokio::test]
async fn a_signed_notice_never_overrides_a_conflicting_authenticated_receipt() {
    for (path, value) in [
        ("/id", json!("ORDTST2")),
        ("/user_id", json!(41)),
        ("/integration_data/application_id", json!(44)),
        ("/type", json!("qr")),
        ("/processing_mode", json!("manual")),
        ("/external_reference", json!("sale-8")),
        ("/live_mode", json!(true)),
        ("/currency", json!("BRL")),
        ("/country_code", json!("BRA")),
        ("/status", json!("processing")),
        ("/status_detail", json!("partially_refunded")),
        ("/transactions/payments", json!([])),
        (
            "/transactions/payments/0/status_detail",
            json!("partially_refunded"),
        ),
        ("/total_amount", json!("25.02")),
        ("/total_paid_amount", json!("25.00")),
        ("/transactions/payments/0/id", json!("PAYTST2")),
        ("/transactions/payments/0/live_mode", json!(true)),
        ("/transactions/payments/0/status", json!("failed")),
        ("/transactions/payments/0/amount", json!("25.00")),
        ("/transactions/payments/0/paid_amount", json!("25.00")),
        ("/transactions/payments/0/confirmed_amount", json!("25.00")),
        ("/transactions/payments/0/refunded_amount", json!("0.01")),
        ("/transactions/refunds", json!([{"id":"REF1"}])),
    ] {
        let mut changed = receipt();
        *changed.pointer_mut(path).unwrap() = value;
        let (client, mut request) = common::mock(200, &changed.to_string());
        let mut credited = false;
        assert!(
            !receive(&client, &mut credited, SIGNATURE, ORDER, &notice()).await,
            "{path}"
        );
        assert!(!credited, "{path}");
        assert_lookup(request.try_recv().unwrap());
    }
}
