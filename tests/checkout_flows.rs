//! Synthetic Checkout API flows. The caller decides how to reconcile uncertain writes.
mod common;
#[path = "common/sequence.rs"]
mod sequence;

use cobrizo::{
    Amount, Error, Failure, Id, IdempotencyKey, Options, ReadRetry, order, payment, payment_refund,
};
use common::Request;
use serde_json::{Value, json};
use std::time::Duration;

fn key(intent: &str) -> IdempotencyKey {
    intent.parse().unwrap()
}

#[track_caller]
fn check(request: &Request, method: &str, path: &str, intent: Option<&str>, body: Option<Value>) {
    assert_eq!(request.method, method);
    let split = |target: &str| {
        let (route, query) = target.split_once('?').unwrap_or((target, ""));
        let mut pairs: Vec<_> = query.split('&').collect();
        pairs.sort_unstable();
        (route.to_owned(), pairs.join("&"))
    };
    assert_eq!(split(&request.target), split(path));
    assert_eq!(request.headers["authorization"], "Bearer fixture");
    assert_eq!(
        request.headers.get("x-idempotency-key").map(String::as_str),
        intent,
        "unexpected write key for {method} {path}"
    );
    if let Some(expected) = body {
        assert_eq!(
            serde_json::from_str::<Value>(&request.body).unwrap(),
            expected
        );
    } else {
        assert!(request.body.is_empty(), "{method} {path} must be bodyless");
    }
}

#[track_caller]
fn read(request: &Request, path: &str) {
    check(request, "GET", path, None, None);
}

#[track_caller]
fn uncertain(error: Error, expected: Failure, status: u16) {
    assert!(error.is_indeterminate(), "{error:?}");
    let Error::Request {
        kind,
        status: received,
        ..
    } = error
    else {
        panic!("expected a request error");
    };
    assert_eq!(kind, expected);
    assert_eq!(received, Some(status));
}

#[track_caller]
fn single<T>(items: Option<&[T]>) -> &T {
    let Some([item]) = items else {
        panic!("expected exactly one record");
    };
    item
}

#[track_caller]
fn order_payment(order: &order::OrderResponse) -> &order::PaymentResponse {
    single(order.transactions.as_ref().unwrap().payments.as_deref())
}

fn card_payment() -> Value {
    json!({
        "amount": "85.90",
        "payment_method": {
            "id": "visa", "type": "credit_card", "installments": 1, "token": "fixture"
        }
    })
}

fn cents(amount: &Option<Amount>) -> Option<u64> {
    amount.as_ref()?.to_minor_units(2)
}

#[tokio::test]
async fn active_card_token_preserves_the_reported_environment() {
    // Exercise the server response model on loopback. A browser token is
    // separate, and no follow-up operation should depend on status alone.
    for (mode, expected) in [
        (Some(json!(false)), Some(false)),
        (Some(json!(true)), Some(true)),
        (Some(Value::Null), None),
        (None, None),
    ] {
        let mut body = json!({"id":"fixture-token","status":"active"});
        if let Some(value) = mode {
            body["live_mode"] = value;
        }
        let (client, request) = common::mock(200, &body.to_string());
        let token = client
            .card_token()
            .get(&"fixture-token".parse().unwrap())
            .await
            .unwrap();
        assert_eq!(token.status.as_deref(), Some("active"));
        assert_eq!(token.live_mode, expected);
        assert!(!format!("{token:?}").contains("fixture-token"));
        read(&request.await.unwrap(), "/v1/card_tokens/fixture-token");
    }
    for invalid in [json!("false"), json!(0)] {
        let body = json!({"id":"fixture-token","live_mode":invalid});
        assert!(serde_json::from_value::<cobrizo::card_token::CardTokenResponse>(body).is_err());
    }
}

#[track_caller]
fn check_online_order(receipt: &order::OrderResponse, draft: &order::Create, id: &str) {
    assert_eq!(receipt.id.as_str(), id);
    assert_eq!(receipt.kind.as_deref(), Some("online"));
    assert_eq!(receipt.processing_mode, draft.processing_mode);
    assert_eq!(receipt.external_reference, draft.external_reference);
    assert_eq!(receipt.country_code.as_deref(), Some("ARG"));
    assert_eq!(receipt.currency.as_ref().unwrap().as_str(), "ARS");
    assert_eq!(receipt.user_id.as_ref().map(Id::as_str), Some("1001"));
    let integration = receipt.integration_data.as_ref().unwrap();
    assert_eq!(
        integration.application_id.as_ref().map(Id::as_str),
        Some("1002")
    );
    assert_eq!(cents(&receipt.total_amount), cents(&draft.total_amount));
}

#[tokio::test]
async fn manual_order_readback_adds_an_item_without_reporting_a_payment() {
    let body = json!({
        "type":"online","processing_mode":"manual","external_reference":"manual-11",
        "total_amount":"2501.00","payer":{"email":"buyer@example.invalid"},
        "config":{"location":{"state_id":"AR-B"}}
    });
    let checkout = "https://checkout.example.invalid/start?order_id=ORDTST11&pref_id=fixture-11";
    let mut receipt = json!({
        "id":"ORDTST11","type":"online","processing_mode":"manual","external_reference":"manual-11",
        "user_id":"1001","integration_data":{"application_id":"1002"},"country_code":"ARG",
        "currency":"ARS","total_amount":"2501","status":"created","checkout_url":checkout
    });
    let created = receipt.to_string();
    receipt["items"] = json!([{"title":"Test order","quantity":1,"unit_price":"2501.00"}]);
    let (client, listener) = common::listener();
    let server = tokio::spawn(sequence::serve(
        listener,
        vec![(201, created), (200, receipt.to_string())],
    ));

    let orders = client.order();
    let draft: order::Create = serde_json::from_value(body.clone()).unwrap();
    assert!(draft.items.is_none() && draft.transactions.is_none());
    assert_eq!(cents(&draft.total_amount), Some(250_100));
    let opened = orders.create(&draft, &key("manual-open")).await.unwrap();
    let current = orders.get(&opened.id).await.unwrap();
    for order in [&opened, &current] {
        check_online_order(order, &draft, "ORDTST11");
        assert_eq!(order.status.as_deref(), Some("created"));
        assert!(order.checkout_url.as_deref() == Some(checkout));
        assert!(!format!("{order:?}").contains("checkout.example.invalid"));
    }
    assert!(current.total_paid_amount.is_none());
    assert!(current.status_detail.is_none());
    assert!(current.transactions.is_none());
    assert!(current.payer.is_none());
    assert!(current.config.as_ref().is_none_or(|c| c.location.is_none()));
    let item = single(current.items.as_deref());
    assert!(item.id.is_none());
    assert!(item.title.as_deref().is_some_and(|s| !s.trim().is_empty()));
    assert_eq!(item.quantity, Some(1));
    assert_eq!(cents(&item.unit_price), cents(&current.total_amount));

    let requests = server.await.unwrap();
    let [create, get] = requests.as_slice() else {
        panic!("expected only creation and one read");
    };
    check(
        create,
        "POST",
        "/v1/orders",
        Some("manual-open"),
        Some(body),
    );
    read(get, "/v1/orders/ORDTST11");
}

#[tokio::test]
async fn manual_order_adds_a_transaction_before_processing() {
    let (client, listener) = common::listener();
    let processed = json!({
        "id":"ORD1", "type":"online", "processing_mode":"manual",
        "external_reference":"sale_01", "total_amount":"85.90", "total_paid_amount":"85.90",
        "status":"processed", "status_detail":"accredited",
        "transactions":{"payments":[{
            "id":"PAY1", "paid_amount":"85.90", "status":"processed", "status_detail":"accredited"
        }]}
    })
    .to_string();
    let server = tokio::spawn(sequence::serve(
        listener,
        vec![
            (
                201,
                r#"{"id":"ORD1","status":"created","processing_mode":"manual"}"#.into(),
            ),
            (
                201,
                r#"{"payments":[{"id":"PAY1","amount":"85.90","status":"created"}]}"#.into(),
            ),
            (200, processed.clone()),
            (200, processed),
        ],
    ));

    let orders = client.order();
    let body = json!({
        "type":"online", "processing_mode":"manual", "external_reference":"sale_01",
        "total_amount":"85.90", "payer":{"email":"buyer@example.invalid"}
    });
    let draft: order::Create = serde_json::from_value(body.clone()).unwrap();
    let created = orders.create(&draft, &key("open")).await.unwrap();
    assert_eq!(created.status.as_deref(), Some("created"));
    assert_eq!(created.processing_mode, draft.processing_mode);

    let added = json!({"payments":[card_payment()]});
    let input: order::CreateTransaction = serde_json::from_value(added.clone()).unwrap();
    let receipt = orders
        .create_transaction(&created.id, &input, &key("add"))
        .await
        .unwrap();
    let payment = single(receipt.payments.as_deref());
    assert_eq!(payment.status.as_deref(), Some("created"));
    assert_eq!(payment.amount, draft.total_amount);
    let processed = orders.process(&created.id, &key("process")).await.unwrap();
    assert_eq!(processed.id, created.id);
    assert_eq!(processed.status.as_deref(), Some("processed"));
    let current = orders.get(&processed.id).await.unwrap();
    assert_eq!(current.id, created.id);
    assert_eq!(current.external_reference, draft.external_reference);
    assert_eq!(current.total_paid_amount, draft.total_amount);
    let paid = order_payment(&current);
    assert_eq!(paid.id.as_ref().unwrap(), payment.id.as_ref().unwrap());
    assert_eq!(paid.status_detail.as_deref(), Some("accredited"));
    assert_eq!(paid.paid_amount, payment.amount);

    let requests = server.await.unwrap();
    let [open, add, process, get] = requests.as_slice() else {
        panic!("expected four requests");
    };
    check(open, "POST", "/v1/orders", Some("open"), Some(body));
    check(
        add,
        "POST",
        "/v1/orders/ORD1/transactions",
        Some("add"),
        Some(added),
    );
    check(
        process,
        "POST",
        "/v1/orders/ORD1/process",
        Some("process"),
        None,
    );
    read(get, "/v1/orders/ORD1");
}

#[tokio::test]
async fn online_order_retries_only_the_capture_readback_then_refunds_one_transaction() {
    let (client, listener) = common::listener();
    let client = client
        .with_options(Options {
            read_retry: Some(ReadRetry {
                max_retries: 1,
                initial_delay: Duration::ZERO,
                ..Default::default()
            }),
            ..Default::default()
        })
        .unwrap();
    let reservation = json!({
        "id":"ORD2", "status":"action_required", "status_detail":"waiting_capture",
        "capture_mode":"manual", "transactions":{"payments":[{"id":"PAY2","amount":"85.90"}]}
    });
    let paid = json!({
        "id":"ORD2", "type":"online", "external_reference":"sale_02",
        "status":"processed", "status_detail":"accredited", "total_paid_amount":"85.90",
        "transactions":{"payments":[{
            "id":"PAY2", "paid_amount":"85.90", "status":"processed", "status_detail":"accredited"
        }]}
    });
    let refund = json!({
        "id":"ORD2", "status":"processed", "status_detail":"partially_refunded",
        "transactions":{"refunds":[{
            "id":"REF2", "transaction_id":"PAY2", "amount":"10.40", "status":"processed"
        }]}
    });
    let mut after = paid.clone();
    after["status_detail"] = json!("partially_refunded");
    after["transactions"]["payments"][0]["status_detail"] = json!("partially_refunded");
    after["transactions"]["payments"][0]["refunded_amount"] = json!("10.40");
    after["transactions"]["refunds"] = refund["transactions"]["refunds"].clone();
    let server = tokio::spawn(sequence::serve(
        listener,
        vec![
            (201, reservation.to_string()),
            (503, "{}".into()), // POST capture
            (503, "{}".into()), // GET fails once
            (200, paid.to_string()),
            (201, refund.to_string()),
            (200, after.to_string()),
        ],
    ));

    let orders = client.order();
    let body = json!({
        "type":"online", "processing_mode":"automatic", "capture_mode":"manual",
        "external_reference":"sale_02", "total_amount":"85.90",
        "payer":{"email":"buyer@example.invalid"}, "transactions":{"payments":[card_payment()]}
    });
    let draft: order::Create = serde_json::from_value(body.clone()).unwrap();
    let held = orders.create(&draft, &key("reserve")).await.unwrap();
    assert_eq!(held.status.as_deref(), Some("action_required"));
    assert_eq!(held.status_detail.as_deref(), Some("waiting_capture"));
    assert_eq!(held.capture_mode, draft.capture_mode);
    let error = orders.capture(&held.id, &key("capture")).await.unwrap_err();
    uncertain(error, Failure::Server, 503);

    let current = orders.get(&held.id).await.unwrap();
    assert_eq!(current.id, held.id);
    assert_eq!(current.external_reference, draft.external_reference);
    assert_eq!(current.status.as_deref(), Some("processed"));
    assert_eq!(current.total_paid_amount, draft.total_amount);
    let payment = order_payment(&current);
    let payment_id = payment.id.as_ref().unwrap();
    assert_eq!(order_payment(&held).id.as_ref(), Some(payment_id));
    assert_eq!(payment.status_detail.as_deref(), Some("accredited"));
    assert_eq!(payment.paid_amount, draft.total_amount);
    let partial = order::Refund {
        transactions: Some(vec![order::TransactionRefundRequest {
            id: Some(payment_id.clone()),
            amount: Some("10.40".parse().unwrap()),
        }]),
        ..Default::default()
    };
    let receipt = orders
        .refund(&current.id, &partial, &key("return"))
        .await
        .unwrap();
    assert_eq!(receipt.id, current.id);
    let transactions = receipt.transactions.unwrap();
    let returned = single(transactions.refunds.as_deref());
    assert_eq!(
        returned.transaction_id.as_deref(),
        Some(payment_id.as_str())
    );
    assert_eq!(returned.amount.as_ref().unwrap().as_str(), "10.40");

    let final_order = orders.get(&receipt.id).await.unwrap();
    assert_eq!(
        final_order.status_detail.as_deref(),
        Some("partially_refunded")
    );
    assert_eq!(final_order.id, current.id);
    let transactions = final_order.transactions.as_ref().unwrap();
    let confirmed = single(transactions.refunds.as_deref());
    assert_eq!(
        confirmed.id.as_ref().unwrap(),
        returned.id.as_ref().unwrap()
    );
    assert_eq!(confirmed.transaction_id, returned.transaction_id);
    assert_eq!(confirmed.amount, returned.amount);
    assert_eq!(confirmed.status.as_deref(), Some("processed"));
    let payment = order_payment(&final_order);
    assert_eq!(payment.id.as_ref(), Some(payment_id));
    assert_eq!(payment.refunded_amount, confirmed.amount);

    let requests = server.await.unwrap();
    let [reserve, capture, first, retry, refund, last] = requests.as_slice() else {
        panic!("expected six requests");
    };
    check(reserve, "POST", "/v1/orders", Some("reserve"), Some(body));
    check(
        capture,
        "POST",
        "/v1/orders/ORD2/capture",
        Some("capture"),
        None,
    );
    for request in [first, retry, last] {
        read(request, "/v1/orders/ORD2");
    }
    let expected = json!({"transactions":[{"id":"PAY2","amount":"10.40"}]});
    check(
        refund,
        "POST",
        "/v1/orders/ORD2/refund",
        Some("return"),
        Some(expected),
    );
}

#[tokio::test]
async fn short_order_refund_receipts_preserve_each_identifier_without_payment_rows() {
    // Synthetic counterparts of the partial and total receipts in the Java
    // 3.8.0 and PHP 3.17.0 SDKs. The POST response omits the payment balance.
    for (sale, payment, refund, reference, amount, total) in [
        ("ORD71", "PAY71", "REF71", "0071", "3.70", false),
        ("ORD72", "PAY72", "REF72", "0072", "48.00", true),
        ("sale73", "pay_73", "ref_73", "return-73", "6.25", false),
        ("sale74", "pay_74", "ref_74", "return-74", "59.90", true),
    ] {
        let (status, detail) = if total {
            ("refunded", "refunded")
        } else {
            ("processed", "partially_refunded")
        };
        let response = json!({
            "id":sale, "status":status, "status_detail":detail,
            "transactions":{"refunds":[{
                "id":refund, "transaction_id":payment, "reference_id":reference,
                "amount":amount, "status":"processed"
            }]}
        });
        let (client, request) = common::mock(201, &response.to_string());
        let orders = client.order();
        let id = sale.parse().unwrap();
        let intent = key(&format!("return-{sale}"));
        let expected = (!total).then(|| json!({"transactions":[{"id":payment,"amount":amount}]}));
        let receipt = if let Some(body) = &expected {
            let partial = serde_json::from_value(body.clone()).unwrap();
            orders.refund(&id, &partial, &intent).await.unwrap()
        } else {
            orders.refund_total(&id, &intent).await.unwrap()
        };
        check(
            &request.await.unwrap(),
            "POST",
            &format!("/v1/orders/{sale}/refund"),
            Some(intent.as_str()),
            expected,
        );
        assert_eq!(receipt.id, id);
        assert_eq!(receipt.status.as_deref(), Some(status));
        assert_eq!(receipt.status_detail.as_deref(), Some(detail));
        assert!(receipt.total_paid_amount.is_none());
        let tx = receipt.transactions.unwrap();
        assert!(tx.payments.is_none());
        let row = single(tx.refunds.as_deref());
        assert_eq!(row.id.as_ref().map(Id::as_str), Some(refund));
        assert_eq!(row.transaction_id.as_deref(), Some(payment));
        assert_eq!(row.reference_id.as_deref(), Some(reference));
        assert_eq!(row.amount.as_ref().map(Amount::as_str), Some(amount));
        assert_eq!(row.status.as_deref(), Some("processed"));
    }
}

fn manual_card_readback(status: &str, detail: &str, paid: &str) -> Value {
    json!({
        "id":"ORDTST13","type":"online","external_reference":"card-13",
        "processing_mode":"automatic","capture_mode":"manual",
        "user_id":"1001","integration_data":{"application_id":"1002"},
        "country_code":"ARG","currency":"ARS","total_amount":"85.90","total_paid_amount":paid,
        "status":status,"status_detail":detail,
        "transactions":{"payments":[{
            "id":"PAY13","amount":"85.90","paid_amount":paid,"refunded_amount":"0","live_mode":false,
            "status":status,"status_detail":detail,
            "payment_method":{"id":"visa","type":"credit_card","installments":1}
        }]}
    })
}

fn partial_card_readback() -> Value {
    let mut receipt = manual_card_readback("processed", "partially_refunded", "85.90");
    receipt["transactions"]["payments"][0]["refunded_amount"] = json!("10.4");
    receipt["transactions"]["refunds"] = json!([{
        "id":"REF13","transaction_id":"PAY13","amount":"10.40","status":"processed"
    }]);
    receipt
}

#[track_caller]
fn check_manual_card(order: &order::OrderResponse, draft: &order::Create) {
    check_online_order(order, draft, "ORDTST13");
    assert!(!order.reports_live_mode());
    assert_eq!(order.capture_mode, draft.capture_mode);
    let payment = order_payment(order);
    assert_eq!(payment.id.as_ref().map(Id::as_str), Some("PAY13"));
    assert_eq!(payment.status, order.status);
    assert_eq!(payment.status_detail, order.status_detail);
    assert_eq!(cents(&payment.amount), Some(8590));
    assert_eq!(cents(&payment.paid_amount), cents(&order.total_paid_amount));
    let method = payment.payment_method.as_ref().unwrap();
    assert_eq!(method.id.as_ref().map(Id::as_str), Some("visa"));
    assert_eq!(method.kind.as_deref(), Some("credit_card"));
    assert_eq!(method.installments, Some(1));
}

// The simulated shop has one payment and no earlier refunds. After verifying
// the sale, it needs a unique reversal before recording a provider refund ID.
fn linked_card_refund<'a>(
    current: &'a order::OrderResponse,
    payment_id: &Id,
    amount: u64,
) -> Option<&'a Id> {
    let tx = current.transactions.as_ref()?;
    let [payment] = tx.payments.as_deref()? else {
        return None;
    };
    let [refund] = tx.refunds.as_deref()? else {
        return None;
    };
    let refund_id = refund.id.as_ref()?;
    if current.reports_live_mode()
        || current.status.as_deref() != Some("processed")
        || current.status_detail.as_deref() != Some("partially_refunded")
        || payment.status != current.status
        || payment.status_detail != current.status_detail
        || payment.id.as_ref() != Some(payment_id)
        || refund_id == payment_id
        || refund_id == &current.id
        || refund.transaction_id.as_deref() != Some(payment_id.as_str())
        || refund.status.as_deref() != Some("processed")
        || cents(&payment.refunded_amount) != Some(amount)
        || cents(&refund.amount) != Some(amount)
    {
        return None;
    }
    Some(refund_id)
}

#[tokio::test]
async fn manual_capture_waits_for_accreditation_then_reconciles_a_partial_refund_conflict() {
    let hold = manual_card_readback("action_required", "waiting_capture", "0");
    // HTTP 200 on capture can still require a later lookup.
    // https://www.mercadopago.com.ar/developers/en/reference/online-payments/checkout-api/capture-order/post
    let pending = json!({
        "id":"ORDTST13","status":"processing","status_detail":"in_process",
        "transactions":{"payments":[{
            "id":"PAY13","amount":"85.90","status":"processing","status_detail":"in_process"
        }]}
    });
    let paid = manual_card_readback("processed", "accredited", "85.90");
    let mut summary = manual_card_readback("processed", "partially_refunded", "85.90");
    summary["transactions"]["payments"][0]["refunded_amount"] = json!("10.40");
    let (client, listener) = common::listener();
    let server = tokio::spawn(sequence::serve(
        listener,
        vec![
            (201, hold.to_string()),
            (200, pending.to_string()),
            (200, paid.to_string()),
            (
                409,
                r#"{"errors":[{"code":"idempotency_key_already_used"}]}"#.into(),
            ),
            (200, summary.to_string()),
            (200, partial_card_readback().to_string()),
        ],
    ));

    let orders = client.order();
    let mut visa = card_payment();
    visa["payment_method"]["token"] = json!("fixturecardtoken".repeat(2));
    let body = json!({
        "type":"online","processing_mode":"automatic","capture_mode":"manual",
        "external_reference":"card-13","total_amount":"85.90",
        "payer":{"email":"buyer@example.invalid"},"transactions":{"payments":[visa]}
    });
    let draft: order::Create = serde_json::from_value(body.clone()).unwrap();
    let held = orders.create(&draft, &key("reserve-13")).await.unwrap();
    check_manual_card(&held, &draft);
    assert_eq!(held.status.as_deref(), Some("action_required"));
    assert_eq!(held.status_detail.as_deref(), Some("waiting_capture"));
    assert_eq!(cents(&held.total_paid_amount), Some(0));
    let payment_id = order_payment(&held).id.as_ref().unwrap();

    let accepted = orders.capture(&held.id, &key("capture-13")).await.unwrap();
    assert_eq!(accepted.id, held.id);
    assert!(!accepted.reports_live_mode());
    assert_eq!(accepted.status.as_deref(), Some("processing"));
    assert_eq!(accepted.status_detail.as_deref(), Some("in_process"));
    assert!(accepted.total_paid_amount.is_none());
    let card = order_payment(&accepted);
    assert_eq!(card.id.as_ref(), Some(payment_id));
    assert_eq!(cents(&card.amount), Some(8590));
    assert_eq!(card.status, accepted.status);
    assert_eq!(card.status_detail, accepted.status_detail);
    assert!(card.paid_amount.is_none());

    let paid = orders.get(&held.id).await.unwrap();
    check_manual_card(&paid, &draft);
    assert_eq!(paid.status.as_deref(), Some("processed"));
    assert_eq!(paid.status_detail.as_deref(), Some("accredited"));
    assert_eq!(cents(&paid.total_paid_amount), Some(8590));
    assert_eq!(cents(&order_payment(&paid).refunded_amount), Some(0));
    assert!(paid.transactions.as_ref().unwrap().refunds.is_none());

    let partial = order::Refund {
        transactions: Some(vec![order::TransactionRefundRequest {
            id: Some(payment_id.clone()),
            amount: Some("10.40".parse().unwrap()),
        }]),
        ..Default::default()
    };
    let error = orders
        .refund(&held.id, &partial, &key("partial-13"))
        .await
        .unwrap_err();
    uncertain(error, Failure::Conflict, 409);

    // A conflict and an aggregate balance still leave the reversal unidentified.
    // The timing of the two reads is synthetic.
    let summary = orders.get(&held.id).await.unwrap();
    check_manual_card(&summary, &draft);
    assert_eq!(summary.status_detail.as_deref(), Some("partially_refunded"));
    assert_eq!(cents(&order_payment(&summary).refunded_amount), Some(1040));
    assert!(linked_card_refund(&summary, payment_id, 1040).is_none());
    let current = orders.get(&held.id).await.unwrap();
    check_manual_card(&current, &draft);
    assert_eq!(cents(&current.total_paid_amount), Some(8590));
    assert_eq!(
        linked_card_refund(&current, payment_id, 1040).map(Id::as_str),
        Some("REF13")
    );

    let requests = server.await.unwrap();
    let [reserve, capture, paid, refund, summary, current] = requests.as_slice() else {
        panic!("expected one write per intent and three lookups");
    };
    check(
        reserve,
        "POST",
        "/v1/orders",
        Some("reserve-13"),
        Some(body),
    );
    check(
        capture,
        "POST",
        "/v1/orders/ORDTST13/capture",
        Some("capture-13"),
        None,
    );
    check(
        refund,
        "POST",
        "/v1/orders/ORDTST13/refund",
        Some("partial-13"),
        Some(json!({"transactions":[{"id":"PAY13","amount":"10.40"}]})),
    );
    for request in [paid, summary, current] {
        read(request, "/v1/orders/ORDTST13");
    }
}

#[test]
fn manual_capture_partial_refund_requires_a_unique_link_to_the_payment() {
    let payment_id = "PAY13".parse().unwrap();
    let original = partial_card_readback();
    let refund = &original["transactions"]["refunds"][0];
    for (path, value) in [
        ("/transactions/refunds/0/transaction_id", json!("PAY14")),
        ("/transactions/refunds/0/id", Value::Null),
        ("/transactions/refunds/0/id", json!("ORDTST13")),
        ("/transactions/refunds/0/id", json!("PAY13")),
        ("/transactions/refunds/0/status", json!("processing")),
        ("/transactions/refunds/0/amount", json!("10.41")),
        ("/transactions/refunds", json!([refund, refund])),
        ("/transactions/payments/0/id", json!("PAY14")),
        ("/transactions/payments/0/live_mode", json!(true)),
        ("/transactions/payments/0/status", json!("processing")),
        ("/transactions/payments/0/refunded_amount", json!("10.39")),
        (
            "/transactions/payments/0/status_detail",
            json!("accredited"),
        ),
        ("/status", json!("refunded")),
        ("/status_detail", json!("accredited")),
    ] {
        let mut changed = original.clone();
        *changed.pointer_mut(path).unwrap() = value.clone();
        let current = serde_json::from_value(changed).unwrap();
        assert!(
            linked_card_refund(&current, &payment_id, 1040).is_none(),
            "{path} = {value}"
        );
    }
}

fn authorization() -> payment::Create {
    payment::Create {
        external_reference: Some("sale_03".into()),
        transaction_amount: Some("92.50".parse().unwrap()),
        capture: Some(false),
        payment_method_id: Some("visa".into()),
        installments: Some(1),
        token: Some("fixture".into()),
        payer: Some(payment::PayerRequest {
            email: Some("buyer@example.invalid".into()),
            ..Default::default()
        }),
        ..Default::default()
    }
}

#[track_caller]
fn check_authorization(request: &Request) {
    // Parse the literal to preserve the trailing zero and JSON number type.
    let expected = r#"{
        "external_reference":"sale_03", "transaction_amount":92.50, "capture":false,
        "payment_method_id":"visa", "installments":1, "token":"fixture",
        "payer":{"email":"buyer@example.invalid"}
    }"#;
    let body = serde_json::from_str(expected).unwrap();
    check(
        request,
        "POST",
        "/v1/payments",
        Some("authorize"),
        Some(body),
    );
}

#[tokio::test]
async fn approved_payment_search_preserves_conflicting_or_missing_mode() {
    // The order ID and payment ID belong to different API resources.
    // Matching seller, reference, amount and status cannot establish test mode.
    let mut row = json!({
        "id": 301, "collector_id": 42, "external_reference": "sale_03",
        "transaction_amount": 92.50, "status": "approved"
    });
    for mode in [Some(true), None, Some(false)] {
        if let Some(value) = mode {
            row["live_mode"] = json!(value);
        } else {
            row.as_object_mut().unwrap().remove("live_mode");
        }
        let page = json!({"paging":{"total":1,"limit":2,"offset":0},"results":[row]});
        let (client, server) = common::mock(200, &page.to_string());
        let result = client
            .payment()
            .search(&payment::Search {
                external_reference: Some("sale_03".into()),
                range: Some("date_created".into()),
                begin_date: Some("2026-01-01T00:00:00.000Z".into()),
                end_date: Some("2026-01-01T00:40:00.000Z".into()),
                limit: Some(2),
                offset: Some(0),
                ..Default::default()
            })
            .await
            .unwrap();
        let hit = single(result.results.as_deref());
        assert_eq!(hit.status.as_deref(), Some("approved"));
        assert_eq!(hit.live_mode, mode);
        assert_eq!(hit.collector_id.as_ref().unwrap().as_str(), "42");
        assert_eq!(hit.external_reference.as_deref(), Some("sale_03"));
        assert_eq!(
            hit.transaction_amount.as_ref().unwrap().to_minor_units(2),
            Some(9250)
        );
        read(
            &server.await.unwrap(),
            concat!(
                "/v1/payments/search?external_reference=sale_03&range=date_created&limit=2&offset=0",
                "&begin_date=2026-01-01T00%3A00%3A00.000Z&end_date=2026-01-01T00%3A40%3A00.000Z"
            ),
        );
    }
}

#[tokio::test]
async fn payment_conflict_uses_reference_and_direct_read_before_canceling_a_hold() {
    let (client, listener) = common::listener();
    let held = r#"{"id":9007199254740993,"external_reference":"sale_03","collector_id":42,
        "currency_id":"ARS","live_mode":false,"transaction_amount":92.50,
        "captured":false,"status":"authorized","status_detail":"pending_capture"}"#;
    let page = format!(r#"{{"paging":{{"total":1,"limit":2,"offset":0}},"results":[{held}]}}"#);
    let server = tokio::spawn(sequence::serve(
        listener,
        vec![
            (409, r#"{"error":"idempotency_key_already_used"}"#.into()),
            (200, page),
            (200, held.into()),
            (
                200,
                r#"{"id":9007199254740993,"status":"cancelled","captured":false}"#.into(),
            ),
        ],
    ));

    let payments = client.payment();
    let draft = authorization();
    let error = payments
        .create(&draft, &key("authorize"))
        .await
        .unwrap_err();
    uncertain(error, Failure::Conflict, 409);

    let page = payments
        .search(&payment::Search {
            external_reference: draft.external_reference.clone(),
            limit: Some(2),
            offset: Some(0),
            ..Default::default()
        })
        .await
        .unwrap();
    assert_eq!(page.paging.unwrap().total, Some(1));
    let candidate = single(page.results.as_deref());
    assert_eq!(candidate.external_reference, draft.external_reference);
    assert_eq!(candidate.transaction_amount, draft.transaction_amount);
    assert_eq!(candidate.collector_id.as_ref().unwrap().as_str(), "42");
    assert_eq!(candidate.currency_id.as_ref().unwrap().as_str(), "ARS");
    assert_eq!(candidate.live_mode, Some(false));
    assert_eq!(candidate.status.as_deref(), Some("authorized"));
    assert_eq!(candidate.captured, Some(false));
    assert_eq!(candidate.status_detail.as_deref(), Some("pending_capture"));
    let id = candidate.id.as_ref().unwrap();
    let current = payments.get(id).await.unwrap();
    assert_eq!(&current.id, id);
    assert_eq!(current.external_reference, candidate.external_reference);
    assert_eq!(current.transaction_amount, candidate.transaction_amount);
    assert_eq!(current.collector_id, Some(42));
    assert_eq!(current.currency_id, candidate.currency_id);
    assert_eq!(current.live_mode, candidate.live_mode);
    assert_eq!(current.status, candidate.status);
    assert_eq!(current.status_detail, candidate.status_detail);
    assert_eq!(current.captured, candidate.captured);
    let cancelled = payments.cancel(&current.id, &key("release")).await.unwrap();
    assert_eq!(cancelled.id, current.id);
    assert_eq!(cancelled.status.as_deref(), Some("cancelled"));
    assert_eq!(cancelled.captured, Some(false));

    let requests = server.await.unwrap();
    let [create, search, get, cancel] = requests.as_slice() else {
        panic!("expected four requests");
    };
    check_authorization(create);
    read(
        search,
        "/v1/payments/search?external_reference=sale_03&limit=2&offset=0",
    );
    read(get, "/v1/payments/9007199254740993");
    check(
        cancel,
        "PUT",
        "/v1/payments/9007199254740993",
        Some("release"),
        Some(json!({"status":"cancelled"})),
    );
}

#[tokio::test]
async fn payment_partial_capture_and_incomplete_refund_receipt_reconcile_by_id() {
    let (client, listener) = common::listener();
    let refund = r#"{"id":801,"payment_id":301,"amount":3.20,"status":"approved"}"#;
    let final_payment = format!(
        r#"{{"id":301,"captured":true,"status":"approved",
        "status_detail":"partially_refunded","transaction_amount":80.40,
        "transaction_amount_refunded":3.20,"refunds":[{refund}]}}"#
    );
    let server = tokio::spawn(sequence::serve(
        listener,
        vec![
            (
                201,
                r#"{"id":301,"status":"authorized","captured":false,"transaction_amount":92.50}"#
                    .into(),
            ),
            (
                200,
                r#"{"id":301,"status":"approved","captured":true,"transaction_amount":80.40}"#
                    .into(),
            ),
            (201, r#"{"payment_id":301,"amount":3.20}"#.into()),
            (200, format!("[{refund}]")),
            (200, refund.into()),
            (200, final_payment),
        ],
    ));

    let payments = client.payment();
    let refunds = client.payment_refund();
    let draft = authorization();
    let held = payments.create(&draft, &key("authorize")).await.unwrap();
    assert_eq!(held.status.as_deref(), Some("authorized"));
    assert_eq!(held.captured, Some(false));
    assert_eq!(held.transaction_amount, draft.transaction_amount);
    let amount = "80.40".parse().unwrap();
    let paid = payments
        .capture_amount(&held.id, &amount, &key("settle"))
        .await
        .unwrap();
    assert_eq!(paid.id, held.id);
    assert_eq!(paid.captured, Some(true));
    assert_eq!(paid.status.as_deref(), Some("approved"));
    assert_eq!(paid.transaction_amount.as_ref(), Some(&amount));

    let partial = payment_refund::Create {
        amount: "3.20".parse().unwrap(),
    };
    let error = refunds
        .create(&paid.id, &partial, &key("partial"))
        .await
        .unwrap_err();
    uncertain(error, Failure::Decode, 201);

    let list = refunds.list(&paid.id).await.unwrap();
    let entry = single(Some(list.as_slice()));
    assert_eq!(entry.payment_id, Some(301));
    assert_eq!(entry.amount.as_ref(), Some(&partial.amount));
    let confirmed = refunds.get(&paid.id, &entry.id).await.unwrap();
    assert_eq!(confirmed.id, entry.id);
    assert_eq!(confirmed.payment_id, entry.payment_id);
    assert_eq!(confirmed.amount, entry.amount);
    assert_eq!(confirmed.status.as_deref(), Some("approved"));
    let current = payments.get(&paid.id).await.unwrap();
    assert_eq!(current.id, paid.id);
    assert_eq!(current.status.as_deref(), Some("approved"));
    assert_eq!(current.status_detail.as_deref(), Some("partially_refunded"));
    assert_eq!(current.transaction_amount, paid.transaction_amount);
    assert_eq!(current.transaction_amount_refunded, confirmed.amount);
    let nested = single(current.refunds.as_deref());
    assert_eq!(nested.id.as_ref(), Some(&confirmed.id));
    assert_eq!(nested.amount, confirmed.amount);

    let requests = server.await.unwrap();
    let [create, capture, refund, list, detail, current] = requests.as_slice() else {
        panic!("expected six requests");
    };
    check_authorization(create);
    check(
        capture,
        "PUT",
        "/v1/payments/301",
        Some("settle"),
        Some(serde_json::from_str(r#"{"capture":true,"transaction_amount":80.40}"#).unwrap()),
    );
    check(
        refund,
        "POST",
        "/v1/payments/301/refunds",
        Some("partial"),
        Some(serde_json::from_str(r#"{"amount":3.20}"#).unwrap()),
    );
    read(list, "/v1/payments/301/refunds");
    read(detail, "/v1/payments/301/refunds/801");
    read(current, "/v1/payments/301");
}

#[tokio::test]
async fn successful_http_status_still_exposes_a_rejected_payment() {
    let (client, request) = common::mock(
        201,
        r#"{"id":302,"status":"rejected","status_detail":"cc_rejected_insufficient_amount","captured":false}"#,
    );
    let declined = client
        .payment()
        .create(&authorization(), &key("authorize"))
        .await
        .unwrap();
    assert_eq!(declined.status.as_deref(), Some("rejected"));
    assert_eq!(
        declined.status_detail.as_deref(),
        Some("cc_rejected_insufficient_amount")
    );
    assert_eq!(declined.captured, Some(false));
    check_authorization(&request.await.unwrap());
}

#[tokio::test]
async fn ticket_orders_return_instructions_while_the_sale_is_unpaid() {
    let input = json!({
        "type":"online","processing_mode":"automatic","external_reference":"ticket-9",
        "total_amount":"500.00","config":{"location":{"state_id":"AR-B"}},
        "payer":{"email":"buyer@example.invalid","first_name":"Test","last_name":"Fixture",
            "identification":{"type":"DNI","number":"00000000"}},
        "transactions":{"payments":[{"amount":"500.00","expiration_time":"P3D",
            "payment_method":{"id":"rapipago","type":"ticket"}}]}
    });
    let receipt = json!({
        "id":"ORDTST9","type":"online","external_reference":"ticket-9","country_code":"ARG",
        "status":"action_required","status_detail":"waiting_payment","total_amount":"500.00",
        "total_paid_amount":"0.00",
        "transactions":{"payments":[{"id":"PAY9","amount":"500.00",
            "status":"action_required","status_detail":"waiting_payment",
            "payment_method":{"id":"rapipago","type":"ticket","barcode_content":"fixture-code",
                "ticket_url":"https://ticket.example.invalid/9","reference":"fixture-ref"}}]}
    });
    // Rapipago can return the payment before the voucher is ready. Even
    // the first GET may have no instructions. Only poll the existing ID.
    let processing = json!({
        "id":"ORDTST9","type":"online","external_reference":"ticket-9","country_code":"ARG",
        "status":"processing","total_amount":"500.00","total_paid_amount":"0",
        "transactions":{"payments":[{"id":"PAY9","amount":"500.00",
            "payment_method":{"id":"rapipago","type":"ticket"}}]}
    });
    let (client, listener) = common::listener();
    let server = tokio::spawn(sequence::serve(
        listener,
        vec![
            (201, processing.to_string()),
            (200, processing.to_string()),
            (200, receipt.to_string()),
        ],
    ));
    let draft: order::Create = serde_json::from_value(input.clone()).unwrap();
    let opened = client
        .order()
        .create(&draft, &key("ticket-order"))
        .await
        .unwrap();
    let early = client.order().get(&opened.id).await.unwrap();
    for pending in [&opened, &early] {
        assert_eq!(pending.id, opened.id);
        assert_eq!(pending.status.as_deref(), Some("processing"));
        let method = order_payment(pending).payment_method.as_ref().unwrap();
        assert!(method.ticket_url.is_none());
        assert!(method.barcode_content.is_none());
    }
    let readback = client.order().get(&opened.id).await.unwrap();
    assert_eq!(opened.id, readback.id);
    assert_eq!(readback.external_reference, draft.external_reference);
    assert_eq!(readback.status.as_deref(), Some("action_required"));
    assert_eq!(readback.status_detail.as_deref(), Some("waiting_payment"));
    assert_eq!(
        readback
            .total_paid_amount
            .as_ref()
            .unwrap()
            .to_minor_units(2),
        Some(0)
    );
    let leg = order_payment(&readback);
    assert_eq!(leg.id, order_payment(&opened).id);
    assert_eq!(leg.amount, draft.total_amount);
    assert_eq!(leg.status, readback.status);
    assert_eq!(leg.status_detail.as_deref(), Some("waiting_payment"));
    let method = leg.payment_method.as_ref().unwrap();
    assert_eq!(method.kind.as_deref(), Some("ticket"));
    assert_eq!(method.id.as_ref().unwrap().as_str(), "rapipago");
    assert_eq!(
        method.ticket_url.as_deref(),
        Some("https://ticket.example.invalid/9")
    );
    assert_eq!(method.barcode_content.as_deref(), Some("fixture-code"));
    assert!(!format!("{method:?}").contains("fixture-code"));
    let requests = server.await.unwrap();
    check(
        &requests[0],
        "POST",
        "/v1/orders",
        Some("ticket-order"),
        Some(input),
    );
    read(&requests[1], "/v1/orders/ORDTST9");
    read(&requests[2], "/v1/orders/ORDTST9");
}

fn pagofacil_receipt(phase: &str, canceled: bool) -> String {
    let (status, order_detail, payment_detail) = if canceled {
        ("canceled", "canceled", "canceled_transaction")
    } else {
        ("action_required", "waiting_payment", "waiting_payment")
    };
    // Vary the instructions independently of the order and payment IDs.
    json!({
        "id":"ORDTST12","type":"online","processing_mode":"automatic","external_reference":"ticket-12",
        "user_id":"1001","integration_data":{"application_id":"1002"},"country_code":"ARG",
        "currency":"ARS","total_amount":"2632.5","total_paid_amount":"0",
        "status":status,"status_detail":order_detail,
        "transactions":{"payments":[{"id":"PAY12","amount":"2632.50",
            "status":status,"status_detail":payment_detail,
            "payment_method":{"type":"ticket","id":"pagofacil",
                "ticket_url":format!("https://ticket.example.invalid/12?fixture={phase}"),
                "barcode_content":format!("fixture-barcode-{phase}")}}]}
    }).to_string()
}

// Merchant policy for this verified sale. Retained instructions alone cannot
// authorize the app to offer the voucher after cancellation.
fn ticket_for_display(order: &order::OrderResponse) -> Option<&str> {
    let [payment] = order.transactions.as_ref()?.payments.as_deref()? else {
        return None;
    };
    let waiting = |status: &Option<String>, detail: &Option<String>| {
        status.as_deref() == Some("action_required") && detail.as_deref() == Some("waiting_payment")
    };
    if !waiting(&order.status, &order.status_detail)
        || !waiting(&payment.status, &payment.status_detail)
        || cents(&order.total_paid_amount) != Some(0)
    {
        return None;
    }
    payment.payment_method.as_ref()?.ticket_url.as_deref()
}

#[track_caller]
fn check_pagofacil(receipt: &order::OrderResponse, draft: &order::Create) {
    check_online_order(receipt, draft, "ORDTST12");
    assert_eq!(cents(&receipt.total_paid_amount), Some(0));
    let payment = order_payment(receipt);
    assert_eq!(payment.id.as_ref().map(Id::as_str), Some("PAY12"));
    assert_eq!(cents(&payment.amount), Some(263_250));
    assert!(payment.paid_amount.is_none());
    let method = payment.payment_method.as_ref().unwrap();
    assert_eq!(method.kind.as_deref(), Some("ticket"));
    assert_eq!(method.id.as_ref().map(Id::as_str), Some("pagofacil"));
    assert!(method.ticket_url.as_deref().is_some_and(|s| {
        url::Url::parse(s).is_ok_and(|url| {
            url.scheme() == "https" && url.host_str() == Some("ticket.example.invalid")
        })
    }));
    assert!(
        method
            .barcode_content
            .as_deref()
            .is_some_and(|s| !s.trim().is_empty())
    );
    let debug = format!("{receipt:?} {payment:?} {method:?}");
    assert!(!debug.contains("ticket.example.invalid"));
    assert!(!debug.contains("fixture-barcode"));
}

#[tokio::test]
async fn pagofacil_cancel_withholds_the_retained_unpaid_voucher() {
    let body = json!({
        "type":"online","processing_mode":"automatic","external_reference":"ticket-12",
        "total_amount":"2632.50","config":{"location":{"state_id":"AR-B"}},
        "payer":{"email":"buyer@example.invalid","first_name":"Test","last_name":"Fixture",
            "identification":{"type":"DNI","number":"00000000"}},
        "transactions":{"payments":[{"amount":"2632.50","expiration_time":"P3D",
            "payment_method":{"id":"pagofacil","type":"ticket"}}]}
    });
    let (client, listener) = common::listener();
    let server = tokio::spawn(sequence::serve(
        listener,
        vec![
            (201, pagofacil_receipt("created", false)),
            (200, pagofacil_receipt("before", false)),
            (200, pagofacil_receipt("cancel", true)),
            (200, pagofacil_receipt("after", true)),
        ],
    ));

    let orders = client.order();
    let draft: order::Create = serde_json::from_value(body.clone()).unwrap();
    assert_eq!(cents(&draft.total_amount), Some(263_250));
    let opened = orders.create(&draft, &key("voucher-open")).await.unwrap();
    let before = orders.get(&opened.id).await.unwrap();
    for order in [&opened, &before] {
        check_pagofacil(order, &draft);
        assert!(ticket_for_display(order).is_some());
    }
    let canceled = orders
        .cancel(&before.id, &key("voucher-cancel"))
        .await
        .unwrap();
    let after = orders.get(&opened.id).await.unwrap();
    for order in [&canceled, &after] {
        check_pagofacil(order, &draft);
        assert_eq!(order.status.as_deref(), Some("canceled"));
        assert_eq!(order.status_detail.as_deref(), Some("canceled"));
        let payment = order_payment(order);
        assert_eq!(payment.status.as_deref(), Some("canceled"));
        assert_eq!(
            payment.status_detail.as_deref(),
            Some("canceled_transaction")
        );
        assert!(ticket_for_display(order).is_none());
    }

    let requests = server.await.unwrap();
    let [create, first, cancel, last] = requests.as_slice() else {
        panic!("expected creation, lookup, one cancellation and reconciliation");
    };
    check(
        create,
        "POST",
        "/v1/orders",
        Some("voucher-open"),
        Some(body),
    );
    read(first, "/v1/orders/ORDTST12");
    check(
        cancel,
        "POST",
        "/v1/orders/ORDTST12/cancel",
        Some("voucher-cancel"),
        None,
    );
    assert!(!cancel.headers.contains_key("x-allow-cancelable-status"));
    read(last, "/v1/orders/ORDTST12");
}

#[test]
fn retained_ticket_requires_both_waiting_states_and_zero_paid() {
    let receipt = pagofacil_receipt("before", false);
    for (path, value) in [
        ("/status", "canceled"),
        ("/status_detail", "waiting_capture"),
        ("/transactions/payments/0/status", "canceled"),
        (
            "/transactions/payments/0/status_detail",
            "canceled_transaction",
        ),
        ("/total_paid_amount", "0.01"),
    ] {
        let mut fixture: Value = serde_json::from_str(&receipt).unwrap();
        *fixture.pointer_mut(path).unwrap() = json!(value);
        let order = serde_json::from_value(fixture).unwrap();
        assert!(ticket_for_display(&order).is_none(), "check {path}");
    }
}

#[tokio::test]
async fn payments_api_ticket_uses_a_numeric_price_and_a_pending_receipt() {
    let draft = json!({"payment_method_id":"rapipago","transaction_amount":500,
        "payer":{"email":"buyer@example.invalid"},"external_reference":"ticket-10",
        "description":"Test notebook"});
    let receipt = json!({"id":810,"status":"pending","status_detail":"pending_waiting_payment",
        "transaction_amount":500,"currency_id":"ARS","live_mode":false,
        "external_reference":"ticket-10","transaction_details":{
            "external_resource_url":"https://ticket.example.invalid/10"}});
    let (client, listener) = common::listener();
    let server = tokio::spawn(sequence::serve(
        listener,
        vec![(201, receipt.to_string()), (200, receipt.to_string())],
    ));
    let input: payment::Create = serde_json::from_value(draft.clone()).unwrap();
    let created = client
        .payment()
        .create(&input, &key("payment-ticket"))
        .await
        .unwrap();
    let current = client.payment().get(&created.id).await.unwrap();
    assert_eq!(current.id, created.id);
    assert_eq!(current.live_mode, Some(false));
    assert_eq!(current.external_reference, input.external_reference);
    assert_eq!(current.status.as_deref(), Some("pending"));
    assert_eq!(
        current.status_detail.as_deref(),
        Some("pending_waiting_payment")
    );
    assert_eq!(
        current.transaction_amount.unwrap().to_minor_units(2),
        Some(50_000)
    );
    assert_eq!(
        current
            .transaction_details
            .unwrap()
            .external_resource_url
            .as_deref(),
        Some("https://ticket.example.invalid/10")
    );
    let requests = server.await.unwrap();
    check(
        &requests[0],
        "POST",
        "/v1/payments",
        Some("payment-ticket"),
        Some(draft),
    );
    read(&requests[1], "/v1/payments/810");
}
