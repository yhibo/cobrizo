//! Synthetic Argentine QR order lifecycle over a single loopback endpoint.

mod common;

use cobrizo::qr::{CreateOrder, Item, Mode, Order, Refund};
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
    snapshot_for_mode("dynamic", status, payment_detail)
}

fn snapshot_for_mode(mode: &str, status: &str, payment_detail: &str) -> String {
    json!({
        "id": "ORD1", "type": "qr", "external_reference": "sample_01",
        "country_code": "ARG", "currency": "ARS", "total_amount": "24.70",
        "status": status, "status_detail": status,
        "config": {"qr": {"external_pos_id": "POS01", "mode": mode}},
        "transactions": {"payments": [{
            "id": "PAY1", "amount": "24.70", "status": status, "status_detail": payment_detail
        }]}
    })
    .to_string()
}

#[track_caller]
fn check_order(order: &Order, status: &str, payment_detail: &str) {
    check_order_for_mode(order, "dynamic", status, payment_detail);
}

#[track_caller]
fn check_order_for_mode(order: &Order, mode: &str, status: &str, payment_detail: &str) {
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
    assert_eq!(qr.mode.as_deref(), Some(mode));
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
async fn two_open_static_reads_cannot_establish_a_decline_before_api_cancellation() {
    let (client, listener) = common::listener();
    let created = snapshot_for_mode("static", "created", "ready_to_process");
    let canceled = snapshot_for_mode("static", "canceled", "canceled_by_api");
    // The same GET is possible with or without a declined wallet attempt.
    // A separate merchant decision to cancel is simulated only on loopback.
    let server = tokio::spawn(sequence::serve(
        listener,
        vec![
            (200, created.clone()),
            (200, created),
            (200, canceled.clone()),
            (200, canceled),
        ],
    ));
    let qr = client.qr();
    let id = "ORD1".parse().unwrap();
    for _ in 0..2 {
        let open = qr.get(&id).await.unwrap();
        check_order_for_mode(&open, "static", "created", "ready_to_process");
        assert!(open.total_paid_amount.is_none());
        assert!(open.transactions.payments[0].paid_amount.is_none());
        assert!(open.transactions.refunds.is_empty());
    }
    let key = "cancel-static".parse().unwrap();
    let ack = qr.cancel(&id, &key).await.unwrap();
    check_order_for_mode(&ack, "static", "canceled", "canceled_by_api");
    let final_read = qr.get(&id).await.unwrap();
    check_order_for_mode(&final_read, "static", "canceled", "canceled_by_api");
    let requests = server.await.unwrap();
    let [first, second, cancel, last] = requests.as_slice() else {
        panic!("expected three reads and one cancellation");
    };
    for request in [first, second, last] {
        check_request(request, "GET", "/v1/orders/ORD1", None);
    }
    check_request(
        cancel,
        "POST",
        "/v1/orders/ORD1/cancel",
        Some("cancel-static"),
    );
    assert!(requests.iter().all(|request| request.body.is_empty()));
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
async fn qr_full_refund_reconciles_processing_by_id_without_reposting() {
    let (client, listener) = common::listener();
    let mut paid: Value = serde_json::from_str(&snapshot("processed", "accredited")).unwrap();
    paid["transactions"]["payments"][0]["paid_amount"] = json!("24.70");
    let record = |status: &str| {
        json!({
            "id": "REF1", "transaction_id": "PAY1", "amount": "24.70", "status": status
        })
    };
    // The QR refund reference shows a refunded order with a still-processing refund.
    let receipt = json!({
        "id": "ORD1", "status": "refunded", "status_detail": "refunded",
        "transactions": {"refunds": [record("processing")]}
    });
    let mut pending = paid.clone();
    pending["transactions"]["refunds"] = json!([record("processing")]);
    let mut settled: Value = serde_json::from_str(&snapshot("refunded", "refunded")).unwrap();
    settled["transactions"]["payments"][0]["paid_amount"] = json!("24.70");
    settled["transactions"]["payments"][0]["refunded_amount"] = json!("24.70");
    settled["transactions"]["refunds"] = json!([record("processed")]);
    let server = tokio::spawn(sequence::serve(
        listener,
        vec![
            (200, paid.to_string()),
            (201, receipt.to_string()),
            (200, pending.to_string()),
            (200, pending.to_string()),
            (200, settled.to_string()),
        ],
    ));

    let qr = client.qr();
    let id = "ORD1".parse().unwrap();
    let paid = qr.get(&id).await.unwrap();
    check_order(&paid, "processed", "accredited");
    assert!(paid.transactions.refunds.is_empty());
    let original = &paid.transactions.payments[0];
    assert_eq!(original.paid_amount.as_ref(), Some(&original.amount));

    let key = "refund-01".parse().unwrap();
    let ack = qr.refund(&id, &Refund::Full, &key).await.unwrap();
    assert_eq!(ack.id, id);
    assert_eq!(ack.status, "refunded");
    assert!(ack.transactions.payments.is_empty());
    let [accepted] = ack.transactions.refunds.as_slice() else {
        panic!("expected one refund acknowledgement");
    };
    assert_eq!(accepted.id.as_str(), "REF1");
    assert_eq!(accepted.transaction_id, original.id);
    assert_eq!(accepted.amount, original.amount);
    assert_eq!(accepted.status, "processing");

    for status in ["processing", "processing", "processed"] {
        let order = qr.get(&id).await.unwrap();
        let [refund] = order.transactions.refunds.as_slice() else {
            panic!("expected the acknowledged refund");
        };
        assert_eq!(refund.id, accepted.id);
        assert_eq!(refund.transaction_id, original.id);
        assert_eq!(refund.amount, accepted.amount);
        assert_eq!(refund.status, status);
        if status == "processing" {
            check_order(&order, "processed", "accredited");
            assert!(order.transactions.payments[0].refunded_amount.is_none());
        } else {
            check_order(&order, "refunded", "refunded");
            assert_eq!(
                order.transactions.payments[0].refunded_amount,
                original.paid_amount
            );
        }
    }

    let requests = server.await.unwrap();
    let [before, write, first, second, last] = requests.as_slice() else {
        panic!("expected four reads and one refund request");
    };
    check_request(write, "POST", "/v1/orders/ORD1/refund", Some("refund-01"));
    assert!(write.body.is_empty());
    for read in [before, first, second, last] {
        check_request(read, "GET", "/v1/orders/ORD1", None);
        assert!(read.body.is_empty());
    }
}

// An absent optional amount differs from a reported zero. Neither contradicts
// expiry, but any positive or unrepresentable amount requires reconciliation.
fn consistent_expiry(order: &Order) -> bool {
    let [payment] = order.transactions.payments.as_slice() else {
        return false;
    };
    !order.reports_live_mode()
        && order.status == "expired"
        && order.status_detail.as_deref() == Some("expired")
        && payment.status == "expired"
        && payment.status_detail.as_deref() == Some("expired")
        && order.transactions.refunds.is_empty()
        && [
            &order.total_paid_amount,
            &payment.paid_amount,
            &payment.refunded_amount,
        ]
        .into_iter()
        .all(|amount| {
            amount
                .as_ref()
                .is_none_or(|v| v.to_minor_units(2) == Some(0))
        })
}

#[tokio::test]
async fn hybrid_discount_survives_a_delayed_expiry_without_changing_the_payment_amount() {
    let (client, listener) = common::listener();
    let offer = |status, detail| {
        let mut row: Value = serde_json::from_str(&snapshot(status, detail)).unwrap();
        row["config"]["qr"]["mode"] = json!("hybrid");
        row["expiration_time"] = json!("PT30S");
        row["discounts"] = json!({"payment_methods":[
            {"type":"account_money","new_total_amount":"22.23"}
        ]});
        (200, row.to_string())
    };
    // Simulate a read after the requested lifetime and a later read of the same ID.
    let server = tokio::spawn(sequence::serve(
        listener,
        vec![
            offer("created", "ready_to_process"),
            offer("expired", "expired"),
        ],
    ));
    let id = "ORD1".parse().unwrap();
    for (status, detail, expired) in [
        ("created", "ready_to_process", false),
        ("expired", "expired", true),
    ] {
        let order = client.qr().get(&id).await.unwrap();
        assert_eq!(order.id, id);
        assert_eq!(order.status, status);
        assert_eq!(order.expiration_time.as_deref(), Some("PT30S"));
        assert_eq!(
            order.config.as_ref().unwrap().qr.mode.as_deref(),
            Some("hybrid")
        );
        let [payment] = order.transactions.payments.as_slice() else {
            panic!("expected the original payment");
        };
        assert_eq!(payment.id.as_str(), "PAY1");
        assert_eq!(payment.status, status);
        assert_eq!(payment.status_detail.as_deref(), Some(detail));
        assert_eq!(payment.amount.to_minor_units(2), Some(2470));
        assert_eq!(order.total_amount.as_ref(), Some(&payment.amount));
        let prices = &order.discounts.as_ref().unwrap().payment_methods;
        assert!(
            matches!(prices.as_slice(), [price] if price.kind == "account_money"
            && price.new_total_amount.to_minor_units(2) == Some(2223))
        );
        assert_eq!(consistent_expiry(&order), expired);
    }
    let requests = server.await.unwrap();
    assert_eq!(requests.len(), 2);
    for request in &requests {
        check_request(request, "GET", "/v1/orders/ORD1", None);
    }
}

#[tokio::test]
async fn expired_cart_matches_the_payment_found_by_order_search() {
    let (client, listener) = common::listener();
    let expired = json!({
        "id":"ORD2","type":"qr","external_reference":"cart_02","status":"expired",
        "country_code":"ARG","currency":"ARS","total_amount":"52.20","status_detail":"expired",
        "user_id":"820","integration_data":{"application_id":"821"},
        "config":{"qr":{"external_pos_id":"POS02","mode":"dynamic"}},
        "description":"Stationery",
        "items":[
            {"title":"Notebook","unit_price":"12.35","quantity":2,"unit_measure":"unit"},
            {"title":"Pen","unit_price":"7.5","quantity":1,"unit_measure":"unit"},
            {"title":"Folder","unit_price":"20","quantity":1,"unit_measure":"unit"}
        ],
        "transactions":{"payments":[{
            "id":"PAY2","paid_amount":"0","amount":"52.20","status":"expired","status_detail":"expired"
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
    assert!(consistent_expiry(&order));
    assert_eq!(order.user_id, hit.user_id);
    assert_eq!(order.total_amount, hit.total_amount);
    assert_eq!(order.currency, hit.currency);
    assert_eq!(order.country_code, hit.country_code);
    assert_eq!(order.status_detail, hit.status_detail);
    assert_eq!(order.status_detail.as_deref(), Some("expired"));
    assert_eq!(order.country_code.as_deref(), Some("ARG"));
    assert_eq!(order.currency.as_ref().unwrap().as_str(), "ARS");
    assert_eq!(order.user_id.as_ref().unwrap().as_str(), "820");
    let integration = order.integration_data.as_ref().unwrap();
    assert_eq!(integration.application_id.as_ref().unwrap().as_str(), "821");
    assert_eq!(
        integration.application_id,
        hit.integration_data.as_ref().unwrap().application_id
    );
    let qr = &order.config.as_ref().unwrap().qr;
    let original = hit.config.as_ref().unwrap().qr.as_ref().unwrap();
    assert_eq!(original.external_pos_id.as_ref(), Some(&qr.external_pos_id));
    assert_eq!(original.mode, qr.mode);
    assert_eq!(qr.external_pos_id, "POS02");
    assert_eq!(qr.mode.as_deref(), Some("dynamic"));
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
    assert_eq!(found.amount.as_ref(), Some(&payment.amount));
    assert_eq!(found.paid_amount, payment.paid_amount);
    assert_eq!(found.refunded_amount, payment.refunded_amount);
    assert_eq!(hit.total_paid_amount, order.total_paid_amount);
    assert!(
        hit.transactions
            .as_ref()
            .unwrap()
            .refunds
            .as_ref()
            .is_none_or(Vec::is_empty)
    );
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

#[test]
fn expired_status_does_not_override_payment_or_refund_evidence() {
    let mut order: Value = serde_json::from_str(&snapshot("expired", "expired")).unwrap();
    let consistent = |v: Value| consistent_expiry(&serde_json::from_value(v).unwrap());
    assert!(consistent(order.clone()));
    for (field, value) in [
        ("/status_detail", json!("created")),
        ("/transactions/payments/0/status_detail", Value::Null),
    ] {
        let mut changed = order.clone();
        *changed.pointer_mut(field).unwrap() = value;
        assert!(!consistent(changed), "{field}");
    }
    for field in ["", "/transactions/payments/0"] {
        let mut changed = order.clone();
        changed.pointer_mut(field).unwrap()["live_mode"] = json!(true);
        assert!(!consistent(changed), "{field}");
    }
    for field in [
        "/total_paid_amount",
        "/transactions/payments/0/paid_amount",
        "/transactions/payments/0/refunded_amount",
    ] {
        let mut changed = order.clone();
        let (parent, name) = field.rsplit_once('/').unwrap();
        for amount in ["0.01", "24.70", "0.001"] {
            changed.pointer_mut(parent).unwrap()[name] = json!(amount);
            assert!(!consistent(changed.clone()), "{field}={amount}");
        }
    }
    order["transactions"]["refunds"] = json!([{
        "id":"REF1","transaction_id":"PAY1","amount":"1.00","status":"processing"
    }]);
    assert!(!consistent(order));
}
