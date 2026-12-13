//! Synthetic Checkout Pro cancellation on loopback. The caller reconciles writes.
//! <https://www.mercadopago.com.ar/developers/es/reference/online-payments/checkout-pro/cancel-order/post>
//! <https://www.mercadopago.com.ar/developers/es/reference/online-payments/checkout-pro/get-order/get>
mod common;
#[path = "common/sequence.rs"]
mod sequence;

use cobrizo::{Amount, Error, Failure, Id, order};
use serde_json::{Value, json};

fn created() -> Value {
    json!({
        "id":"ORDTST72","type":"online","processing_mode":"manual",
        "external_reference":"sale-72","user_id":"1001","integration_data":{"application_id":"1002"},
        "country_code":"ARG","currency":"ARS","total_amount":"2501.00",
        "status":"created","checkout_url":"https://checkout.example.invalid/start?order_id=ORDTST72"
    })
}

// One offline payment attempt awaiting the buyer. No payment is made in this flow.
fn waiting() -> Value {
    let mut receipt = created();
    receipt.as_object_mut().unwrap().remove("checkout_url");
    receipt["status"] = json!("action_required");
    receipt["status_detail"] = json!("waiting_payment");
    receipt["total_paid_amount"] = json!("0");
    receipt["transactions"] = json!({"payments":[{
        "id":"PAY72","amount":"2501.00","confirmed_amount":"0",
        "payment_method":{"type":"ticket","id":"rapipago"},"paid_amount":"0.00","refunded_amount":"0.00",
        "status":"action_required","status_detail":"waiting_payment"
    }]});
    receipt
}

fn cents(amount: &Option<Amount>) -> Option<u64> {
    amount.as_ref()?.to_minor_units(2)
}

fn same_sale(receipt: &order::OrderResponse, id: &Id, reference: &str) -> bool {
    &receipt.id == id
        && !receipt.reports_live_mode()
        && receipt.kind.as_deref() == Some("online")
        && receipt.processing_mode.as_deref() == Some("manual")
        && receipt.external_reference.as_deref() == Some(reference)
        && receipt.country_code.as_deref() == Some("ARG")
        && receipt
            .currency
            .as_ref()
            .is_some_and(|c| c.as_str() == "ARS")
        && cents(&receipt.total_amount) == Some(250_100)
        && receipt.user_id.as_ref().map(Id::as_str) == Some("1001")
        && receipt
            .integration_data
            .as_ref()
            .and_then(|d| d.application_id.as_ref())
            .map(Id::as_str)
            == Some("1002")
}

fn same_unpaid_ticket(
    receipt: &order::OrderResponse,
    id: &Id,
    status: &str,
    order_detail: &str,
    ticket_detail: &str,
) -> bool {
    let Some(tx) = receipt.transactions.as_ref() else {
        return false;
    };
    let Some([ticket]) = tx.payments.as_deref() else {
        return false;
    };
    same_sale(receipt, id, "sale-72")
        && receipt.status.as_deref() == Some(status)
        && receipt.status_detail.as_deref() == Some(order_detail)
        && cents(&receipt.total_paid_amount) == Some(0)
        && receipt.splits.as_ref().is_none_or(Vec::is_empty)
        && tx.refunds.as_ref().is_none_or(Vec::is_empty)
        && tx.chargebacks.as_ref().is_none_or(Vec::is_empty)
        && tx.cash_outs.as_ref().is_none_or(Vec::is_empty)
        && ticket.id.as_ref().map(Id::as_str) == Some("PAY72")
        && ticket.payment_method.as_ref().is_some_and(|method| {
            method.kind.as_deref() == Some("ticket")
                && method.id.as_ref().map(Id::as_str) == Some("rapipago")
        })
        && ticket.status.as_deref() == Some(status)
        && ticket.status_detail.as_deref() == Some(ticket_detail)
        && cents(&ticket.amount) == Some(250_100)
        && cents(&ticket.paid_amount) == Some(0)
        && ticket
            .confirmed_amount
            .as_ref()
            .is_none_or(|amount| amount.to_minor_units(2) == Some(0))
        && ticket
            .refunded_amount
            .as_ref()
            .is_none_or(|amount| amount.to_minor_units(2) == Some(0))
}

// Caller policy for this sale. None means the read did not authorize a write.
async fn cancel_if_waiting(
    orders: order::Api<'_>,
    id: &Id,
) -> Result<Option<order::OrderResponse>, Error> {
    let current = orders.get(id).await?;
    if !same_unpaid_ticket(
        &current,
        id,
        "action_required",
        "waiting_payment",
        "waiting_payment",
    ) {
        return Ok(None);
    }
    orders
        .cancel(id, &"local-cancel-72".parse().unwrap())
        .await
        .map(Some)
}

fn assert_read(request: &common::Request, id: &str) {
    assert_eq!(request.method, "GET");
    assert_eq!(request.target, format!("/v1/orders/{id}"));
    assert!(request.body.is_empty());
    assert!(!request.headers.contains_key("x-idempotency-key"));
}

async fn exercise_cancellation(cancel_status: u16) {
    let mut canceled = waiting();
    canceled["status"] = json!("canceled");
    canceled["status_detail"] = json!("canceled_transaction");
    canceled["transactions"]["payments"][0]["status"] = json!("canceled");
    canceled["transactions"]["payments"][0]["status_detail"] = json!("canceled_transaction");
    let response = match cancel_status {
        // The POST example has less information than a fresh GET.
        200 => {
            let mut reply = canceled.clone();
            let fields = reply.as_object_mut().unwrap();
            fields.remove("currency");
            fields.remove("total_paid_amount");
            reply["transactions"]["payments"][0]
                .as_object_mut()
                .unwrap()
                .remove("paid_amount");
            reply.to_string()
        }
        503 => "{}".into(),
        _ => unreachable!(),
    };
    // GET documents a different order detail from POST /cancel.
    canceled["status_detail"] = json!("canceled");
    let (client, listener) = common::listener();
    let server = tokio::spawn(sequence::serve(
        listener,
        vec![
            (201, created().to_string()),
            (200, waiting().to_string()),
            (cancel_status, response),
            (200, canceled.to_string()),
        ],
    ));

    let draft = order::Create {
        kind: Some("online".into()),
        processing_mode: Some("manual".into()),
        external_reference: Some("sale-72".into()),
        total_amount: Some("2501.00".parse().unwrap()),
        items: Some(vec![order::Item {
            title: Some("Notebook".into()),
            quantity: Some(2),
            unit_price: Some("1250.50".parse().unwrap()),
            ..Default::default()
        }]),
        ..Default::default()
    };
    let orders = client.order();
    let opened = orders
        .create(&draft, &"local-open-72".parse().unwrap())
        .await
        .unwrap();
    assert!(same_sale(&opened, &"ORDTST72".parse().unwrap(), "sale-72"));
    assert_eq!(opened.status.as_deref(), Some("created"));
    assert!(opened.checkout_url.is_some());
    let outcome = cancel_if_waiting(orders, &opened.id).await;
    if cancel_status == 200 {
        let receipt = outcome.unwrap().expect("expected a cancellation");
        assert!(!receipt.reports_live_mode());
        assert_eq!(receipt.id, opened.id);
        assert_eq!(receipt.status.as_deref(), Some("canceled"));
        assert_eq!(
            receipt.status_detail.as_deref(),
            Some("canceled_transaction")
        );
        assert!(receipt.currency.is_none() && receipt.total_paid_amount.is_none());
        let payments = receipt.transactions.unwrap().payments.unwrap();
        let [ticket] = payments.as_slice() else {
            panic!("expected one ticket")
        };
        assert_eq!(ticket.id.as_ref().map(Id::as_str), Some("PAY72"));
        assert_eq!(ticket.status.as_deref(), Some("canceled"));
        assert!(ticket.paid_amount.is_none());
    } else {
        let error = outcome.unwrap_err();
        assert!(error.is_indeterminate());
        assert!(matches!(
            error,
            Error::Request {
                kind: Failure::Server,
                status: Some(503),
                ..
            }
        ));
    }
    // Read the original ID even when the acknowledgement is partial or lost.
    let after = orders.get(&opened.id).await.unwrap();
    assert!(same_unpaid_ticket(
        &after,
        &opened.id,
        "canceled",
        "canceled",
        "canceled_transaction"
    ));

    assert_exchange(
        &server.await.unwrap(),
        "ORDTST72",
        "local-open-72",
        "local-cancel-72",
        json!({
            "type":"online","processing_mode":"manual","external_reference":"sale-72",
            "total_amount":"2501.00","items":[{"title":"Notebook","quantity":2,"unit_price":"1250.50"}]
        }),
    );
}

fn assert_exchange(
    requests: &[common::Request],
    id: &str,
    create_key: &str,
    cancel_key: &str,
    body: Value,
) {
    let [create, first_read, cancel, last_read] = requests else {
        panic!("expected creation, lookup, one cancellation and reconciliation")
    };
    for request in requests {
        assert_eq!(request.headers["authorization"], "Bearer fixture");
        assert!(!request.headers.contains_key("x-allow-cancelable-status"));
    }
    assert_eq!(create.method, "POST");
    assert_eq!(create.target, "/v1/orders");
    assert_eq!(create.headers["x-idempotency-key"], create_key);
    assert_eq!(serde_json::from_str::<Value>(&create.body).unwrap(), body);
    assert_read(first_read, id);
    assert_eq!(cancel.method, "POST");
    assert_eq!(cancel.target, format!("/v1/orders/{id}/cancel"));
    assert_eq!(cancel.headers["x-idempotency-key"], cancel_key);
    assert_ne!(
        create.headers["x-idempotency-key"],
        cancel.headers["x-idempotency-key"]
    );
    assert!(cancel.body.is_empty());
    assert_read(last_read, id);
}

#[tokio::test]
async fn hosted_cancel_confirms_the_order_and_unpaid_ticket() {
    exercise_cancellation(200).await;
}

fn same_cart(receipt: &order::OrderResponse, id: &Id) -> bool {
    let Some([case, pencil]) = receipt.items.as_deref() else {
        return false;
    };
    same_sale(receipt, id, "sale-84")
        && case.title.as_deref() == Some("Pencil case")
        && case.quantity == Some(1)
        && cents(&case.unit_price) == Some(200_000)
        && pencil.title.as_deref() == Some("Pencil")
        && pencil.quantity == Some(2)
        && cents(&pencil.unit_price) == Some(25_050)
}

// This host and path are specific to the synthetic fixture.
fn has_bound_link(receipt: &order::OrderResponse) -> bool {
    let Some(link) = receipt
        .checkout_url
        .as_deref()
        .and_then(|s| url::Url::parse(s).ok())
    else {
        return false;
    };
    let mut ids = link.query_pairs().filter(|(k, _)| k == "order_id");
    link.scheme() == "https"
        && link.host_str() == Some("checkout.example.invalid")
        && link.path() == "/start"
        && ids.next().is_some_and(|(_, v)| v == receipt.id.as_str())
        && ids.next().is_none()
}

fn no_activity(receipt: &order::OrderResponse) -> bool {
    receipt
        .total_paid_amount
        .as_ref()
        .is_none_or(|amount| amount.to_minor_units(2) == Some(0))
        && receipt.splits.as_ref().is_none_or(Vec::is_empty)
        && receipt.transactions.as_ref().is_none_or(|tx| {
            tx.payments.as_ref().is_none_or(Vec::is_empty)
                && tx.cash_outs.as_ref().is_none_or(Vec::is_empty)
                && tx.refunds.as_ref().is_none_or(Vec::is_empty)
                && tx.chargebacks.as_ref().is_none_or(Vec::is_empty)
        })
}

// Merchant policy for offering checkout before the first payment attempt.
fn can_start_checkout(receipt: &order::OrderResponse, id: &Id) -> bool {
    same_cart(receipt, id)
        && receipt.status.as_deref() == Some("created")
        && receipt
            .status_detail
            .as_deref()
            .is_none_or(|d| d == "created")
        && no_activity(receipt)
        && has_bound_link(receipt)
}

#[tokio::test]
async fn hosted_cancel_before_payment_withholds_the_retained_checkout_link() {
    let checkout = "https://checkout.example.invalid/start?order_id=ORDTST84&pref_id=pref-84";
    let body = json!({
        "type":"online","processing_mode":"manual","external_reference":"sale-84",
        "total_amount":"2501.00","items":[
            {"title":"Pencil case","quantity":1,"unit_price":"2000.00"},
            {"title":"Pencil","quantity":2,"unit_price":"250.50"}
        ]
    });
    let mut receipt = body.clone();
    receipt["id"] = json!("ORDTST84");
    receipt["status"] = json!("created");
    receipt["country_code"] = json!("ARG");
    receipt["currency"] = json!("ARS");
    receipt["user_id"] = json!("1001");
    receipt["integration_data"] = json!({"application_id":"1002"});
    receipt["checkout_url"] = json!(checkout);
    let created = receipt.to_string();
    // These synthetic values deliberately vary. Identity is checked by order ID.
    receipt["checkout_url"] =
        json!("https://checkout.example.invalid/start?pref_id=pref-read&order_id=ORDTST84");
    let before_cancel = receipt.to_string();
    receipt["checkout_url"] =
        json!("https://checkout.example.invalid/start?order_id=ORDTST84&pref_id=pref-after");
    receipt["status"] = json!("canceled");
    let (client, listener) = common::listener();
    let server = tokio::spawn(sequence::serve(
        listener,
        vec![
            (201, created),
            (200, before_cancel),
            (
                200,
                json!({"id":"ORDTST84","status":"canceled"}).to_string(),
            ),
            (200, receipt.to_string()),
        ],
    ));

    let orders = client.order();
    let draft: order::Create = serde_json::from_value(body.clone()).unwrap();
    let opened = orders
        .create(&draft, &"local-open-84".parse().unwrap())
        .await
        .unwrap();
    let id = "ORDTST84".parse().unwrap();
    assert!(can_start_checkout(&opened, &id));
    assert_eq!(opened.checkout_url.as_deref(), Some(checkout));
    let before = orders.get(&opened.id).await.unwrap();
    assert!(can_start_checkout(&before, &opened.id));
    assert!(before.total_paid_amount.is_none() && before.status_detail.is_none());
    let ack = orders
        .cancel(&opened.id, &"local-cancel-84".parse().unwrap())
        .await
        .unwrap();
    assert!(!ack.reports_live_mode());
    assert_eq!(ack.id, opened.id);
    assert_eq!(ack.status.as_deref(), Some("canceled"));
    let after = orders.get(&opened.id).await.unwrap();
    assert!(same_cart(&after, &opened.id));
    assert_eq!(after.status.as_deref(), Some("canceled"));
    assert!(no_activity(&after));
    assert!(has_bound_link(&after));
    // The application must withhold the retained link. We never follow it.
    assert!(!can_start_checkout(&after, &opened.id));

    assert_exchange(
        &server.await.unwrap(),
        "ORDTST84",
        "local-open-84",
        "local-cancel-84",
        body,
    );
}

#[tokio::test]
async fn hosted_cancel_reconciles_an_uncertain_write_without_replaying_it() {
    exercise_cancellation(503).await;
}

#[tokio::test]
async fn hosted_cancel_rejects_a_mismatched_or_paid_order_before_writing() {
    let id = "ORDTST72".parse().unwrap();
    for (path, value) in [
        ("/live_mode", json!(true)),
        ("/transactions/payments/0/live_mode", json!(true)),
        ("/id", json!("ORDTST73")),
        ("/user_id", json!("1003")),
        ("/integration_data/application_id", json!("1004")),
        ("/external_reference", json!("sale-73")),
        ("/currency", json!("BRL")),
        ("/country_code", json!("BRA")),
        ("/type", json!("qr")),
        ("/processing_mode", json!("automatic")),
        ("/total_amount", json!("2501.01")),
        ("/status", json!("processed")),
        ("/status_detail", json!("waiting_capture")),
        ("/total_paid_amount", Value::Null),
        ("/total_paid_amount", json!("0.01")),
        ("/transactions/payments/0/id", json!("PAY73")),
        ("/transactions/payments/0/status", json!("processed")),
        ("/transactions/payments/0/amount", json!("2501.01")),
        ("/transactions/payments/0/paid_amount", json!("2501.00")),
        ("/transactions/payments/0/confirmed_amount", json!("0.01")),
        (
            "/transactions/payments/0/payment_method/type",
            json!("credit_card"),
        ),
        (
            "/transactions/payments/0/payment_method/id",
            json!("pagofacil"),
        ),
        ("/transactions/payments/0/payment_method", Value::Null),
        ("/transactions/payments/0/refunded_amount", json!("0.01")),
        ("/transactions/payments/0/refunded_amount", json!("0.001")),
    ] {
        let mut changed = waiting();
        changed["live_mode"] = json!(false);
        changed["transactions"]["payments"][0]["live_mode"] = json!(false);
        *changed.pointer_mut(path).unwrap() = value;
        let (client, request) = common::mock(200, &changed.to_string());
        let outcome = cancel_if_waiting(client.order(), &id).await.unwrap();
        assert!(outcome.is_none(), "{path}");
        assert_read(&request.await.unwrap(), "ORDTST72");
    }
}
