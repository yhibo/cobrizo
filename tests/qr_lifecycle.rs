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

#[tokio::test]
async fn expired_cart_matches_the_payment_found_by_order_search() {
    let (client, listener) = common::listener();
    let expired = json!({
        "id":"ORD2","type":"qr","external_reference":"cart_02","status":"expired",
        "country_code":"ARG","currency":"ARS","total_amount":"52.20",
        "description":"Stationery",
        "items":[
            {"title":"Notebook","unit_price":"12.35","quantity":2,"unit_measure":"unit"},
            {"title":"Pen","unit_price":"7.5","quantity":1,"unit_measure":"unit"},
            {"title":"Folder","unit_price":"20","quantity":1,"unit_measure":"unit"}
        ],
        "transactions":{"payments":[{
            "id":"PAY2","amount":"52.20","status":"expired","status_detail":"expired"
        }]}
    });
    let page = json!({"data":[expired]});
    let task = tokio::spawn(sequence::serve(
        listener,
        vec![(200, page.to_string()), (200, expired.to_string())],
    ));
    let search = cobrizo::order::Search {
        begin_date: Some("2026-01-01T01:00:00.000Z".into()),
        end_date: Some("2026-01-01T01:10:00.000Z".into()),
        external_reference: Some("cart_02".into()),
        limit: Some(2),
        ..Default::default()
    };
    let page = client.order().search(&search).await.unwrap();
    let Some([hit]) = page.data.as_deref() else {
        panic!("expected one search hit");
    };
    assert_eq!(hit.external_reference, search.external_reference);
    assert_eq!(hit.status.as_deref(), Some("expired"));
    let order = client.qr().get(&hit.id).await.unwrap();
    assert_eq!(order.id, hit.id);
    assert_eq!(order.external_reference, hit.external_reference);
    assert_eq!(order.status, "expired");
    assert_eq!(order.description.as_deref(), Some("Stationery"));
    let lines: Vec<_> = order
        .items
        .iter()
        .map(|item| {
            (
                item.title.as_str(),
                item.quantity,
                item.unit_price.to_minor_units(2).unwrap(),
            )
        })
        .collect();
    assert_eq!(
        lines,
        [("Notebook", 2, 1235), ("Pen", 1, 750), ("Folder", 1, 2000)]
    );
    let total = lines
        .iter()
        .map(|(_, n, cents)| u64::from(*n) * cents)
        .sum::<u64>();
    assert_eq!(order.total_amount.unwrap().to_minor_units(2), Some(total));
    let Some([found]) = hit
        .transactions
        .as_ref()
        .and_then(|t| t.payments.as_deref())
    else {
        panic!("expected a payment in the search hit");
    };
    let [payment] = order.transactions.payments.as_slice() else {
        panic!("expected a single payment on the order");
    };
    assert_eq!(found.id.as_ref(), Some(&payment.id));
    assert_eq!(found.status.as_deref(), Some("expired"));
    assert_eq!(payment.status, "expired");
    assert_eq!(payment.status_detail.as_deref(), Some("expired"));
    assert_eq!(payment.amount.to_minor_units(2), Some(total));
    let requests = task.await.unwrap();
    let [lookup, read] = requests.as_slice() else {
        panic!("only two reads expected")
    };
    let path = "/v1/orders?begin_date=2026-01-01T01%3A00%3A00.000Z\
        &end_date=2026-01-01T01%3A10%3A00.000Z&external_reference=cart_02&limit=2&offset=0";
    check_request(lookup, "GET", path, None);
    check_request(read, "GET", "/v1/orders/ORD2", None);
}
