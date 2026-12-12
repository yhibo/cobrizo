//! Synthetic Argentine QR order lifecycle over a single loopback endpoint.

mod common;

use cobrizo::qr::{CreateOrder, Item, Mode, Order};
use cobrizo::{Error, Failure, IdempotencyKey};
use common::Request;
use serde_json::{Value, json};
#[path = "common/sequence.rs"]
mod sequence;

fn draft() -> CreateOrder {
    let item = Item::new("Sample", "12.35".parse().unwrap(), 2, "unit");
    CreateOrder::new("sample_01", "POS01", Mode::Dynamic, vec![item]).unwrap()
}

fn snapshot(status: &str, payment_detail: &str) -> String {
    json!({
        "id": "ORD1", "type": "qr", "external_reference": "sample_01",
        "country_code": "ARG", "currency": "ARS", "total_amount": "24.70",
        "status": status, "status_detail": status,
        "config": {"qr": {"external_pos_id": "POS01", "mode": "dynamic"}},
        "transactions": {"payments": [{
            "id": "PAY1", "amount": "24.70", "status": status, "status_detail": payment_detail
        }]}
    })
    .to_string()
}

#[track_caller]
fn check_order(order: &Order, status: &str, payment_detail: &str) {
    assert_eq!(order.id.as_str(), "ORD1");
    assert_eq!(order.kind.as_deref(), Some("qr"));
    assert_eq!(order.external_reference.as_deref(), Some("sample_01"));
    assert_eq!(order.country_code.as_deref(), Some("ARG"));
    assert_eq!(order.currency.as_ref().unwrap().as_str(), "ARS");
    assert_eq!(order.total_amount.as_ref().unwrap().as_str(), "24.70");
    assert_eq!(order.status, status);
    assert_eq!(order.status_detail.as_deref(), Some(status));
    let qr = &order.config.as_ref().unwrap().qr;
    assert_eq!(qr.external_pos_id, "POS01");
    assert_eq!(qr.mode.as_deref(), Some("dynamic"));
    let [payment] = order.transactions.payments.as_slice() else {
        panic!("expected a single payment for {status} order");
    };
    assert_eq!(payment.id.as_str(), "PAY1");
    assert_eq!(payment.amount.as_str(), "24.70");
    assert_eq!(payment.status, status);
    assert_eq!(payment.status_detail.as_deref(), Some(payment_detail));
}

#[track_caller]
fn check_request(request: &Request, method: &str, path: &str, key: Option<&str>) {
    assert_eq!(request.method, method);
    assert_eq!(request.target, path);
    assert_eq!(request.headers["authorization"], "Bearer fixture");
    assert_eq!(request.headers["accept"], "application/json");
    assert_eq!(
        request.headers["content-type"],
        "application/json; charset=UTF-8"
    );
    assert_eq!(
        request.headers.get("x-idempotency-key").map(String::as_str),
        key
    );
}

#[tokio::test]
async fn qr_create_replay_and_cancel_preserve_order_and_payment() {
    let (client, listener) = common::listener();
    let created = snapshot("created", "ready_to_process");
    let canceled = snapshot("canceled", "canceled_by_api");
    let server = tokio::spawn(sequence::serve(
        listener,
        vec![
            (201, created.clone()),
            (200, created.clone()),
            (201, created.clone()),
            (200, created),
            (200, canceled.clone()),
            (200, canceled),
        ],
    ));

    let qr = client.qr();
    let draft = draft();
    let create_key: IdempotencyKey = "create-01".parse().unwrap();
    let cancel_key: IdempotencyKey = "cancel-01".parse().unwrap();
    let order = qr.create(&draft, &create_key).await.unwrap();
    check_order(&order, "created", "ready_to_process");
    check_order(
        &qr.get(&order.id).await.unwrap(),
        "created",
        "ready_to_process",
    );
    let replay = qr.create(&draft, &create_key).await.unwrap();
    check_order(&replay, "created", "ready_to_process");
    check_order(
        &qr.get(&order.id).await.unwrap(),
        "created",
        "ready_to_process",
    );
    let canceled = qr.cancel(&order.id, &cancel_key).await.unwrap();
    check_order(&canceled, "canceled", "canceled_by_api");
    check_order(
        &qr.get(&order.id).await.unwrap(),
        "canceled",
        "canceled_by_api",
    );

    let requests = server.await.unwrap();
    let [
        first,
        after_create,
        repeat,
        after_repeat,
        cancel,
        after_cancel,
    ] = requests.as_slice()
    else {
        panic!("expected six requests");
    };
    for request in [first, repeat] {
        check_request(request, "POST", "/v1/orders", Some("create-01"));
    }
    assert_eq!(first.body, repeat.body, "replay changed the request bytes");
    let body: Value = serde_json::from_str(&first.body).unwrap();
    assert_eq!(
        body,
        json!({
            "type": "qr", "external_reference": "sample_01", "total_amount": "24.70",
            "config": {"qr": {"external_pos_id": "POS01", "mode": "dynamic"}},
            "items": [{"title": "Sample", "unit_price": "12.35", "quantity": 2, "unit_measure": "unit"}],
            "transactions": {"payments": [{"amount": "24.70"}]}
        })
    );
    for request in [after_create, after_repeat, after_cancel] {
        check_request(request, "GET", "/v1/orders/ORD1", None);
        assert!(request.body.is_empty());
    }
    check_request(cancel, "POST", "/v1/orders/ORD1/cancel", Some("cancel-01"));
    assert!(cancel.body.is_empty());
}

#[tokio::test]
async fn qr_create_preserves_conflict_for_reconciliation() {
    let (client, request) = common::mock(409, r#"{"error":"idempotency_key_already_used"}"#);
    let key = "create-01".parse().unwrap();
    let error = client.qr().create(&draft(), &key).await.unwrap_err();
    assert!(matches!(
        error,
        Error::Request {
            kind: Failure::Conflict,
            status: Some(409),
            indeterminate: true,
            ..
        }
    ));
    check_request(
        &request.await.unwrap(),
        "POST",
        "/v1/orders",
        Some("create-01"),
    );
}
