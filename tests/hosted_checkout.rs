//! Hosted Checkout Pro on loopback. The merchant owns the sale record and
//! fulfillment policy. These synthetic sales allow only one full ARS payment.
mod common;
#[path = "common/sequence.rs"]
mod sequence;

use cobrizo::{
    Amount, Id, NumberAmount, order, payment, preference,
    webhook::{Delivery, Notification},
};
use serde_json::{Value, json};
use std::{
    collections::HashSet,
    time::{Duration, UNIX_EPOCH},
};

const REFERENCE: &str = "sale-100";
const CENTS: u64 = 250_100;
const SELLER: u64 = 1001;
const APP: &str = "1002";

// Independently signed with Python hmac.digest as described in docs/notifications.md.
const PAYMENT: &str =
    "ts=1742505638683,v1=1121e5301b48d810da2008b4a46994b426cc36dce19a7bd8ff3fc79b228f36c5";
const ORDER: &str =
    "ts=1742505638683,v1=45390e10e9566271986f871c2e8970b957adebed9b579325455ff4284364d04d";

fn verified_id(signature: &str, query_id: &str, body: &[u8], expected_topic: &str) -> Option<Id> {
    let received = UNIX_EPOCH + Duration::from_millis(1_742_505_638_683);
    let manifest = Delivery::from_values(&[signature], &["Req-7"], &[query_id])
        .ok()?
        .verify_at(b"public-vector", received, Duration::from_secs(60))
        .ok()?;
    let notice = Notification::parse(body).ok()?;
    // The signed manifest does not authenticate the body or pick our API client.
    if notice.topic != expected_topic || !manifest.matches_resource_id(&notice.resource_id) {
        return None;
    }
    notice.resource_id.parse().ok()
}

fn approved(payment: &payment::PaymentResponse, id: &Id) -> bool {
    let cents = |n: &NumberAmount| n.to_minor_units(2);
    payment.id == *id
        && payment.live_mode == Some(false)
        && payment.status.as_deref() == Some("approved")
        && payment.captured == Some(true)
        && payment.collector_id == Some(SELLER)
        && payment.external_reference.as_deref() == Some(REFERENCE)
        && payment.currency_id.as_ref().map(|c| c.as_str()) == Some("ARS")
        && payment.transaction_amount.as_ref().and_then(cents) == Some(CENTS)
        && payment.transaction_amount_refunded.as_ref().and_then(cents) == Some(0)
}

fn receipt() -> Value {
    json!({"id":701,"status":"approved","captured":true,"live_mode":false,
        "collector_id":SELLER,"external_reference":REFERENCE,"currency_id":"ARS",
        "transaction_amount":2501,"transaction_amount_refunded":0,
        "order":{"type":"mercadopago","id":"501"}})
}

fn assert_read(request: &common::Request, path: &str) {
    assert_eq!(request.method, "GET");
    assert_eq!(request.target, path);
    assert!(!request.headers.contains_key("x-idempotency-key"));
    assert!(request.body.is_empty());
}

#[tokio::test]
async fn preference_payment_and_merchant_order_gate_one_fulfillment() {
    let (client, listener) = common::listener();
    let mut pending = receipt();
    pending["status"] = json!("pending");
    let merchant = json!({"id":501,"preference_id":"pref-101","application_id":APP,
        "site_id":"MLA","status":"closed","canceled":false,"external_reference":REFERENCE,
        "collector":{"id":SELLER},"total_amount":2501,"paid_amount":2501,"refunded_amount":0,
        "payments":[{"id":701,"transaction_amount":2501,"currency_id":"ARS","status":"approved"}]});
    let created = json!({"id":"pref-101","collector_id":SELLER,"client_id":APP,
        "external_reference":REFERENCE,"site_id":"MLA",
        "init_point":"https://checkout.example.invalid/start?pref_id=pref-101",
        "sandbox_init_point":"https://legacy.example.invalid/start?pref_id=pref-101"});
    let task = tokio::spawn(sequence::serve(
        listener,
        vec![
            (201, created.to_string()),
            (200, pending.to_string()),
            (200, receipt().to_string()),
            (200, merchant.to_string()),
            (200, receipt().to_string()),
            (200, merchant.to_string()),
        ],
    ));

    let urls = preference::BackUrls {
        success: Some("https://example.invalid/done".into()),
        pending: Some("https://example.invalid/wait".into()),
        failure: Some("https://example.invalid/failed".into()),
    };
    let create = preference::Create {
        items: Some(vec![preference::Items {
            id: Some("NOTE-A5".parse().unwrap()),
            title: Some("Notebook".into()),
            quantity: Some(2),
            currency_id: Some("ARS".parse().unwrap()),
            unit_price: Some("1250.50".parse().unwrap()),
            ..Default::default()
        }]),
        auto_return: Some("approved".into()),
        back_urls: Some(urls),
        external_reference: Some(REFERENCE.into()),
        notification_url: Some("https://example.invalid/notifications".into()),
        ..Default::default()
    };
    let pref = client
        .preference()
        .create(&create, &"local-pref".parse().unwrap())
        .await
        .unwrap();
    assert_eq!(pref.client_id.as_deref(), Some(APP));
    assert_eq!(pref.collector_id, Some(SELLER));
    assert_eq!(pref.external_reference, create.external_reference);
    assert_eq!(pref.site_id.as_deref(), Some("MLA"));
    assert_eq!(pref.id.as_str(), "pref-101");
    assert_eq!(
        pref.init_point.as_deref(),
        Some("https://checkout.example.invalid/start?pref_id=pref-101")
    );
    assert!(!format!("{pref:?}").contains("checkout.example.invalid"));

    // Browser redirects never enter this path. A duplicate delivery may arrive
    // after a pending transition. In production persist an atomic unique sale key.
    let body = br#"{"type":"payment","data":{"id":701},"status":"approved"}"#;
    assert!(verified_id(PAYMENT, "702", body, "payment").is_none());
    assert!(
        verified_id(
            PAYMENT,
            "701",
            br#"{"type":"payment","data":{"id":702}}"#,
            "payment"
        )
        .is_none()
    );
    assert!(verified_id(PAYMENT, "701", body, "order").is_none());
    let mut fulfilled = HashSet::new();
    for attempt in 0..3 {
        let id = verified_id(PAYMENT, "701", body, "payment").unwrap();
        let payment = client.payment().get(&id).await.unwrap();
        if !approved(&payment, &id) {
            assert_eq!(attempt, 0);
            assert!(fulfilled.is_empty());
            continue;
        }
        let order_id = payment.order.as_ref().unwrap().id.as_ref().unwrap();
        let mo = client.merchant_order().get(order_id).await.unwrap();
        assert_eq!(mo.id, *order_id);
        assert_eq!(mo.application_id.as_deref(), Some(APP));
        assert_eq!(mo.preference_id.as_deref(), Some(pref.id.as_str()));
        assert_eq!(mo.collector.unwrap().id, Some(SELLER));
        assert_eq!(mo.external_reference.as_deref(), Some(REFERENCE));
        assert_eq!(mo.status.as_deref(), Some("closed"));
        assert_eq!(mo.cancelled, Some(false));
        assert_eq!(mo.refunded_amount.unwrap().to_minor_units(2), Some(0));
        assert_eq!(mo.total_amount.unwrap().to_minor_units(2), Some(CENTS));
        assert_eq!(mo.paid_amount.unwrap().to_minor_units(2), Some(CENTS));
        let [part] = mo.payments.as_deref().unwrap() else {
            panic!("expected one payment")
        };
        assert_eq!(part.id, Some(id.as_str().parse().unwrap()));
        assert_eq!(part.status.as_deref(), Some("approved"));
        assert_eq!(part.currency_id.as_ref().unwrap().as_str(), "ARS");
        assert_eq!(
            part.transaction_amount.as_ref().unwrap().to_minor_units(2),
            Some(CENTS)
        );
        assert_eq!(fulfilled.insert(REFERENCE), attempt == 1);
    }
    assert_eq!(fulfilled.len(), 1);
    let requests = task.await.unwrap();
    assert_eq!(requests[0].method, "POST");
    assert_eq!(requests[0].target, "/checkout/preferences");
    assert_eq!(requests[0].headers["x-idempotency-key"], "local-pref");
    let sent: Value = serde_json::from_str(&requests[0].body).unwrap();
    assert_eq!(sent["items"][0]["unit_price"].to_string(), "1250.50");
    assert_eq!(sent["items"][0]["id"], "NOTE-A5");
    assert_eq!(sent["items"][0]["quantity"], 2);
    assert_eq!(sent["back_urls"]["success"], "https://example.invalid/done");
    assert_eq!(sent["auto_return"], "approved");
    assert_eq!(
        sent["notification_url"],
        "https://example.invalid/notifications"
    );
    for i in [1, 2, 4] {
        assert_read(&requests[i], "/v1/payments/701");
    }
    for i in [3, 5] {
        assert_read(&requests[i], "/merchant_orders/501");
    }
}

#[test]
fn approved_status_alone_does_not_release_an_order() {
    let id = "701".parse().unwrap();
    for (field, bad) in [
        ("id", json!(702)),
        ("live_mode", json!(true)),
        ("captured", json!(false)),
        ("external_reference", json!("another")),
        ("collector_id", json!(1009)),
        ("currency_id", json!("BRL")),
        ("transaction_amount", json!(2500)),
        ("transaction_amount_refunded", json!(1)),
        ("transaction_amount_refunded", Value::Null),
        ("status", json!("rejected")),
        ("status", json!("refunded")),
        ("status", json!("future")),
    ] {
        let mut data = receipt();
        data[field] = bad;
        assert!(
            !approved(&serde_json::from_value(data).unwrap(), &id),
            "{field}"
        );
    }
}

#[tokio::test]
async fn hosted_order_exposes_the_redirect_then_reads_back_the_bound_sale() {
    let checkout = "https://checkout.example.invalid/start?order_id=ORDTST42";
    let created = json!({
        "id":"ORDTST42","type":"online","processing_mode":"manual",
        "status":"created","status_detail":"created","country_code":"ARG","currency":"ARS",
        "total_amount":"2501.00","total_paid_amount":"0.00","external_reference":REFERENCE,
        "checkout_url":checkout,"client_token":"private-fixture","user_id":SELLER,
        "integration_data":{"application_id":APP}
    });
    let mut settled = created.clone();
    let fields = settled.as_object_mut().unwrap();
    fields.remove("checkout_url");
    fields.remove("client_token");
    settled["status"] = json!("processed");
    settled["status_detail"] = json!("accredited");
    settled["total_paid_amount"] = json!("2501.0");
    settled["transactions"] = json!({"payments":[{
        "id":"PAY42","amount":"2501.00","paid_amount":"2501.00","refunded_amount":"0",
        "status":"processed","status_detail":"accredited"
    }],"refunds":[],"chargebacks":[]});
    let (client, listener) = common::listener();
    let task = tokio::spawn(sequence::serve(
        listener,
        vec![(201, created.to_string()), (200, settled.to_string())],
    ));
    let request = order::Create {
        kind: Some("online".into()),
        processing_mode: Some("manual".into()),
        total_amount: Some("2501.00".parse().unwrap()),
        external_reference: Some(REFERENCE.into()),
        items: Some(vec![order::Item {
            title: Some("Notebook".into()),
            unit_price: Some("1250.50".parse().unwrap()),
            quantity: Some(2),
            ..Default::default()
        }]),
        ..Default::default()
    };
    let opened = client
        .order()
        .create(&request, &"local-hosted".parse().unwrap())
        .await
        .unwrap();
    assert_eq!(opened.status.as_deref(), Some("created"));
    assert_eq!(opened.checkout_url.as_deref(), Some(checkout));
    assert_eq!(
        opened.total_paid_amount.as_ref().unwrap().to_minor_units(2),
        Some(0)
    );
    assert!(opened.client_token.is_some());
    let debug = format!("{opened:?}");
    assert!(!debug.contains(checkout) && !debug.contains("private-fixture"));

    let body = br#"{"type":"order","data":{"id":"ORDTST42","type":"online"}}"#;
    let id = verified_id(ORDER, "ORDTST42", body, "order").unwrap();
    assert_eq!(id, opened.id);
    let current = client.order().get(&opened.id).await.unwrap();
    assert_eq!(current.id, opened.id);
    assert!(current.checkout_url.is_none() && current.client_token.is_none());
    assert_eq!(current.kind.as_deref(), Some("online"));
    assert_eq!(current.external_reference, request.external_reference);
    assert_eq!(current.currency.unwrap().as_str(), "ARS");
    assert_eq!(current.user_id.unwrap().as_str(), SELLER.to_string());
    assert_eq!(
        current
            .integration_data
            .unwrap()
            .application_id
            .unwrap()
            .as_str(),
        APP
    );
    assert_eq!(current.status.as_deref(), Some("processed"));
    assert_eq!(current.status_detail.as_deref(), Some("accredited"));
    assert_eq!(current.total_amount.unwrap().to_minor_units(2), Some(CENTS));
    assert_eq!(
        current.total_paid_amount.unwrap().to_minor_units(2),
        Some(CENTS)
    );
    let tx = current.transactions.unwrap();
    assert!(tx.refunds.unwrap().is_empty());
    assert!(tx.chargebacks.unwrap().is_empty());
    let [payment] = tx.payments.as_deref().unwrap() else {
        panic!("expected a single payment")
    };
    assert_eq!(payment.status.as_deref(), Some("processed"));
    assert_eq!(
        payment.paid_amount.as_ref().unwrap().to_minor_units(2),
        Some(CENTS)
    );
    assert_eq!(
        payment.refunded_amount.as_ref().unwrap().to_minor_units(2),
        Some(0)
    );
    let requests = task.await.unwrap();
    assert_eq!(requests[0].method, "POST");
    assert_eq!(requests[0].target, "/v1/orders");
    assert_eq!(requests[0].headers["x-idempotency-key"], "local-hosted");
    assert_eq!(
        serde_json::from_str::<Value>(&requests[0].body).unwrap(),
        json!({
            "type":"online","processing_mode":"manual","total_amount":"2501.00",
            "external_reference":REFERENCE,"items":[{"title":"Notebook","quantity":2,"unit_price":"1250.50"}]
        })
    );
    assert_read(&requests[1], "/v1/orders/ORDTST42");
}

#[tokio::test]
async fn malformed_order_receipt_needs_reconciliation() {
    let (client, request) = common::mock(201, r#"{"checkout_url":"https://example.invalid"}"#);
    let input = order::Create {
        kind: Some("online".into()),
        processing_mode: Some("manual".into()),
        description: Some("Notebook".into()),
        external_reference: Some(REFERENCE.into()),
        total_amount: Some("2501.00".parse::<Amount>().unwrap()),
        ..Default::default()
    };
    let error = client
        .order()
        .create(&input, &"local-once".parse().unwrap())
        .await
        .unwrap_err();
    assert!(error.is_indeterminate());
    assert_eq!(
        request.await.unwrap().headers["x-idempotency-key"],
        "local-once"
    );
}
