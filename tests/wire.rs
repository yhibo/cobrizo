//! SDK entry-point characterization against synthetic HTTP fixtures.
mod common;
use cobrizo::{Id, IdempotencyKey};
use serde_json::{Value, json};

fn id() -> Id {
    "A/42".parse().unwrap()
}
fn second() -> Id {
    "B#17".parse().unwrap()
}
fn key() -> IdempotencyKey {
    "replay-1".parse().unwrap()
}
fn check(r: common::Request, method: &str, path: &str, body: Value) {
    assert_eq!(method, r.method);
    let (target, query) = r.target.split_once('?').unwrap_or((&r.target, ""));
    assert_eq!(target, path.split('?').next().unwrap());
    if target == "/oauth/token" {
        assert!(!r.headers.contains_key("authorization"));
    } else {
        assert_eq!(r.headers["authorization"], "Bearer fixture");
    }
    assert_eq!(
        r.headers.get("x-idempotency-key").map(String::as_str),
        (method != "GET").then_some("replay-1")
    );
    let pairs = |q: &str| {
        let mut v = url::form_urlencoded::parse(q.as_bytes())
            .into_owned()
            .collect::<Vec<_>>();
        v.sort();
        v
    };
    assert_eq!(
        pairs(query),
        pairs(path.split_once('?').map_or("", |(_, q)| q))
    );
    if body == Value::Null {
        assert!(r.body.is_empty());
    } else {
        assert_eq!(serde_json::from_str::<Value>(&r.body).unwrap(), body);
    }
}

#[tokio::test]
async fn card_token_create() {
    let input: cobrizo::card_token::Create =
        serde_json::from_value(json!({"card_id": "fixture"})).unwrap();
    let (client, rx) = common::mock(200, r#"{"id":"77","status":"future_state"}"#);
    let result = client.card_token().create(&input, &key()).await.unwrap();
    assert_eq!(result.id.as_str(), "77");
    check(
        rx.await.unwrap(),
        "POST",
        "/v1/card_tokens",
        json!({"card_id": "fixture"}),
    );
}

#[tokio::test]
async fn card_token_get() {
    let (client, rx) = common::mock(200, r#"{"id":"77","status":"future_state"}"#);
    let result = client.card_token().get(&id()).await.unwrap();
    assert_eq!(result.id.as_str(), "77");
    check(
        rx.await.unwrap(),
        "GET",
        "/v1/card_tokens/A%2F42",
        json!(null),
    );
}

#[tokio::test]
async fn customer_card_create() {
    let input: cobrizo::customer_card::Create =
        serde_json::from_value(json!({"token": "opaque"})).unwrap();
    let (client, rx) = common::mock(200, r#"{"id":"77","status":"future_state"}"#);
    let result = client
        .customer_card()
        .create(&id(), &input, &key())
        .await
        .unwrap();
    assert_eq!(result.id.as_str(), "77");
    check(
        rx.await.unwrap(),
        "POST",
        "/v1/customers/A%2F42/cards",
        json!({"token": "opaque"}),
    );
}

#[tokio::test]
async fn customer_card_get() {
    let (client, rx) = common::mock(200, r#"{"id":"77","status":"future_state"}"#);
    let result = client.customer_card().get(&id(), &second()).await.unwrap();
    assert_eq!(result.id.as_str(), "77");
    check(
        rx.await.unwrap(),
        "GET",
        "/v1/customers/A%2F42/cards/B%2317",
        json!(null),
    );
}

#[tokio::test]
async fn customer_card_remove() {
    let (client, rx) = common::mock(200, r#"{"id":"77","status":"future_state"}"#);
    let result = client
        .customer_card()
        .remove(&id(), &second(), &key())
        .await
        .unwrap();
    assert_eq!(result.id.as_str(), "77");
    check(
        rx.await.unwrap(),
        "DELETE",
        "/v1/customers/A%2F42/cards/B%2317",
        json!(null),
    );
}

#[tokio::test]
async fn customer_card_update() {
    let input: cobrizo::customer_card::Update =
        serde_json::from_value(json!({"expiration_year": 2032})).unwrap();
    let (client, rx) = common::mock(200, r#"{"id":"77","status":"future_state"}"#);
    let result = client
        .customer_card()
        .update(&id(), &second(), &input, &key())
        .await
        .unwrap();
    assert_eq!(result.id.as_str(), "77");
    check(
        rx.await.unwrap(),
        "PUT",
        "/v1/customers/A%2F42/cards/B%2317",
        json!({"expiration_year": 2032}),
    );
}

#[tokio::test]
async fn customer_card_list() {
    let (client, rx) = common::mock(200, r#"[{"id":"77","status":"future_state"}]"#);
    let result = client.customer_card().list(&id()).await.unwrap();
    assert_eq!(result.len(), 1);
    check(
        rx.await.unwrap(),
        "GET",
        "/v1/customers/A%2F42/cards",
        json!(null),
    );
}

#[tokio::test]
async fn customer_create() {
    let input: cobrizo::customer::Create =
        serde_json::from_value(json!({"email": "buyer@example.invalid"})).unwrap();
    let (client, rx) = common::mock(200, r#"{"id":"77","status":"future_state"}"#);
    let result = client.customer().create(&input, &key()).await.unwrap();
    assert_eq!(result.id.as_str(), "77");
    check(
        rx.await.unwrap(),
        "POST",
        "/v1/customers",
        json!({"email": "buyer@example.invalid"}),
    );
}

#[tokio::test]
async fn customer_get() {
    let (client, rx) = common::mock(200, r#"{"id":"77","status":"future_state"}"#);
    let result = client.customer().get(&id()).await.unwrap();
    assert_eq!(result.id.as_str(), "77");
    check(
        rx.await.unwrap(),
        "GET",
        "/v1/customers/A%2F42",
        json!(null),
    );
}

#[tokio::test]
async fn customer_remove() {
    let (client, rx) = common::mock(200, r#"{"id":"77","status":"future_state"}"#);
    let result = client.customer().remove(&id(), &key()).await.unwrap();
    assert_eq!(result.id.as_str(), "77");
    check(
        rx.await.unwrap(),
        "DELETE",
        "/v1/customers/A%2F42",
        json!(null),
    );
}

#[tokio::test]
async fn customer_update() {
    let input: cobrizo::customer::Update =
        serde_json::from_value(json!({"first_name": null})).unwrap();
    let (client, rx) = common::mock(200, r#"{"id":"77","status":"future_state"}"#);
    let result = client
        .customer()
        .update(&id(), &input, &key())
        .await
        .unwrap();
    assert_eq!(result.id.as_str(), "77");
    check(
        rx.await.unwrap(),
        "PUT",
        "/v1/customers/A%2F42",
        json!({"first_name": null}),
    );
}

#[tokio::test]
async fn customer_search() {
    let input: cobrizo::customer::Search =
        serde_json::from_value(json!({"offset": 1, "limit": 7})).unwrap();
    let (client, rx) = common::mock(
        200,
        r#"{"results":[{"id":77}],"paging":{"total":2,"offset":1,"limit":7}}"#,
    );
    let result = client.customer().search(&input).await.unwrap();
    assert!(result.results.is_some());
    check(
        rx.await.unwrap(),
        "GET",
        "/v1/customers/search?offset=1&limit=7",
        json!(null),
    );
}

#[tokio::test]
async fn customer_create_card() {
    let input: cobrizo::customer::CreateCard =
        serde_json::from_value(json!({"token": "opaque"})).unwrap();
    let (client, rx) = common::mock(200, r#"{"id":"77","status":"future_state"}"#);
    let result = client
        .customer()
        .create_card(&id(), &input, &key())
        .await
        .unwrap();
    assert_eq!(result.id.as_str(), "77");
    check(
        rx.await.unwrap(),
        "POST",
        "/v1/customers/A%2F42/cards",
        json!({"token": "opaque"}),
    );
}

#[tokio::test]
async fn customer_get_card() {
    let (client, rx) = common::mock(200, r#"{"id":"77","status":"future_state"}"#);
    let result = client.customer().get_card(&id(), &second()).await.unwrap();
    assert_eq!(result.id.as_str(), "77");
    check(
        rx.await.unwrap(),
        "GET",
        "/v1/customers/A%2F42/cards/B%2317",
        json!(null),
    );
}

#[tokio::test]
async fn customer_remove_card() {
    let (client, rx) = common::mock(200, r#"{"id":"77","status":"future_state"}"#);
    let result = client
        .customer()
        .remove_card(&id(), &second(), &key())
        .await
        .unwrap();
    assert_eq!(result.id.as_str(), "77");
    check(
        rx.await.unwrap(),
        "DELETE",
        "/v1/customers/A%2F42/cards/B%2317",
        json!(null),
    );
}

#[tokio::test]
async fn customer_list_cards() {
    let (client, rx) = common::mock(200, r#"[{"id":"77","status":"future_state"}]"#);
    let result = client.customer().list_cards(&id()).await.unwrap();
    assert_eq!(result.len(), 1);
    check(
        rx.await.unwrap(),
        "GET",
        "/v1/customers/A%2F42/cards",
        json!(null),
    );
}

#[tokio::test]
async fn customer_search_all() {
    let input: cobrizo::customer::Search =
        serde_json::from_value(json!({"offset": 1, "limit": 7})).unwrap();
    let (client, rx) = common::mock(
        200,
        r#"{"results":[{"id":77}],"paging":{"total":2,"offset":1,"limit":7}}"#,
    );
    let result = client.customer().search_all(&input).next().await.unwrap();
    assert!(result.is_some());
    check(
        rx.await.unwrap(),
        "GET",
        "/v1/customers/search?offset=1&limit=7",
        json!(null),
    );
}

#[tokio::test]
async fn advanced_payment_create() {
    let input: cobrizo::advanced_payment::Create =
        serde_json::from_value(json!({"description": "case"})).unwrap();
    let (client, rx) = common::mock(200, r#"{"id":"77","status":"future_state"}"#);
    let result = client
        .advanced_payment()
        .create(&input, &key())
        .await
        .unwrap();
    assert_eq!(result.id.as_str(), "77");
    check(
        rx.await.unwrap(),
        "POST",
        "/v1/advanced_payments",
        json!({"description": "case"}),
    );
}

#[tokio::test]
async fn advanced_payment_get() {
    let (client, rx) = common::mock(200, r#"{"id":"77","status":"future_state"}"#);
    let result = client.advanced_payment().get(&id()).await.unwrap();
    assert_eq!(result.id.as_str(), "77");
    check(
        rx.await.unwrap(),
        "GET",
        "/v1/advanced_payments/A%2F42",
        json!(null),
    );
}

#[tokio::test]
async fn advanced_payment_search() {
    let input: cobrizo::advanced_payment::Search =
        serde_json::from_value(json!({"offset": 1, "limit": 7})).unwrap();
    let (client, rx) = common::mock(
        200,
        r#"{"results":[{"id":77}],"paging":{"total":2,"offset":1,"limit":7}}"#,
    );
    let result = client.advanced_payment().search(&input).await.unwrap();
    assert!(result.results.is_some());
    check(
        rx.await.unwrap(),
        "GET",
        "/v1/advanced_payments/search?offset=1&limit=7",
        json!(null),
    );
}

#[tokio::test]
async fn advanced_payment_update() {
    let input: cobrizo::advanced_payment::Update =
        serde_json::from_value(json!({"status": "cancelled"})).unwrap();
    let (client, rx) = common::mock(200, r#"{"id":"77","status":"future_state"}"#);
    let result = client
        .advanced_payment()
        .update(&id(), &input, &key())
        .await
        .unwrap();
    assert_eq!(result.id.as_str(), "77");
    check(
        rx.await.unwrap(),
        "PUT",
        "/v1/advanced_payments/A%2F42",
        json!({"status": "cancelled"}),
    );
}

#[tokio::test]
async fn advanced_payment_cancel() {
    let (client, rx) = common::mock(200, r#"{"id":"77","status":"future_state"}"#);
    let result = client
        .advanced_payment()
        .cancel(&id(), &key())
        .await
        .unwrap();
    assert_eq!(result.id.as_str(), "77");
    check(
        rx.await.unwrap(),
        "PUT",
        "/v1/advanced_payments/A%2F42",
        json!({"status": "cancelled"}),
    );
}

#[tokio::test]
async fn advanced_payment_capture() {
    let (client, rx) = common::mock(200, r#"{"id":"77","status":"future_state"}"#);
    let result = client
        .advanced_payment()
        .capture(&id(), &key())
        .await
        .unwrap();
    assert_eq!(result.id.as_str(), "77");
    check(
        rx.await.unwrap(),
        "PUT",
        "/v1/advanced_payments/A%2F42",
        json!({"capture": true}),
    );
}

#[tokio::test]
async fn advanced_payment_update_release_date() {
    let (client, rx) = common::mock(200, r#"{"id":"77","status":"future_state"}"#);
    let result = client
        .advanced_payment()
        .update_release_date(&id(), "2026-01-01T00:00:00Z", &key())
        .await
        .unwrap();
    assert_eq!(result.id.as_str(), "77");
    check(
        rx.await.unwrap(),
        "POST",
        "/v1/advanced_payments/A%2F42/disburses",
        json!({"money_release_date": "2026-01-01T00:00:00Z"}),
    );
}

#[tokio::test]
async fn chargeback_get() {
    let (client, rx) = common::mock(200, r#"{"id":"77","status":"future_state"}"#);
    let result = client.chargeback().get(&id()).await.unwrap();
    assert_eq!(result.id.as_str(), "77");
    check(
        rx.await.unwrap(),
        "GET",
        "/v1/chargebacks/A%2F42",
        json!(null),
    );
}

#[tokio::test]
async fn chargeback_search() {
    let input: cobrizo::chargeback::Search =
        serde_json::from_value(json!({"offset": 1, "limit": 7})).unwrap();
    let (client, rx) = common::mock(
        200,
        r#"{"results":[{"id":77}],"paging":{"total":2,"offset":1,"limit":7}}"#,
    );
    let result = client.chargeback().search(&input).await.unwrap();
    assert!(result.results.is_some());
    check(
        rx.await.unwrap(),
        "GET",
        "/v1/chargebacks/search?offset=1&limit=7",
        json!(null),
    );
}

#[tokio::test]
async fn disbursement_refund_list_all() {
    let (client, rx) = common::mock(200, r#"{"refunds":[{"id":77}]}"#);
    let result = client.disbursement_refund().list_all(&id()).await.unwrap();
    assert!(result.refunds.is_some());
    check(
        rx.await.unwrap(),
        "GET",
        "/v1/advanced_payments/A%2F42/refunds",
        json!(null),
    );
}

#[tokio::test]
async fn disbursement_refund_create_all() {
    let input: cobrizo::disbursement_refund::CreateAll =
        serde_json::from_value(json!({"amount": 2.75})).unwrap();
    let (client, rx) = common::mock(200, r#"{"id":"77","status":"future_state"}"#);
    let result = client
        .disbursement_refund()
        .create_all(&id(), &input, &key())
        .await
        .unwrap();
    assert_eq!(result.id.as_str(), "77");
    check(
        rx.await.unwrap(),
        "POST",
        "/v1/advanced_payments/A%2F42/refunds",
        json!({"amount": 2.75}),
    );
}

#[tokio::test]
async fn disbursement_refund_create() {
    let input: cobrizo::disbursement_refund::Create =
        serde_json::from_value(json!({"amount": 2.75})).unwrap();
    let (client, rx) = common::mock(200, r#"{"id":"77","status":"future_state"}"#);
    let result = client
        .disbursement_refund()
        .create(&id(), &second(), &input, &key())
        .await
        .unwrap();
    assert_eq!(result.id.as_str(), "77");
    check(
        rx.await.unwrap(),
        "POST",
        "/v1/advanced_payments/A%2F42/disbursements/B%2317/refunds",
        json!({"amount": 2.75}),
    );
}

#[tokio::test]
async fn invoice_get() {
    let (client, rx) = common::mock(200, r#"{"id":"77","status":"future_state"}"#);
    let result = client.invoice().get(&id()).await.unwrap();
    assert_eq!(result.id.as_str(), "77");
    check(
        rx.await.unwrap(),
        "GET",
        "/authorized_payments/A%2F42",
        json!(null),
    );
}

#[tokio::test]
async fn invoice_search() {
    let input: cobrizo::invoice::Search =
        serde_json::from_value(json!({"payer_id": 42, "offset": 1, "limit": 7})).unwrap();
    let (client, rx) = common::mock(
        200,
        r#"{"results":[{"id":77}],"paging":{"total":2,"offset":1,"limit":7}}"#,
    );
    let result = client.invoice().search(&input).await.unwrap();
    assert!(result.results.is_some());
    check(
        rx.await.unwrap(),
        "GET",
        "/authorized_payments/search?payer_id=42&offset=1&limit=7",
        json!(null),
    );
}

#[tokio::test]
async fn identification_type_list() {
    let (client, rx) = common::mock(200, r#"[{"id":"77","status":"future_state"}]"#);
    let result = client.identification_type().list().await.unwrap();
    assert_eq!(result.len(), 1);
    check(
        rx.await.unwrap(),
        "GET",
        "/v1/identification_types",
        json!(null),
    );
}

#[tokio::test]
async fn payment_refund_get() {
    let (client, rx) = common::mock(200, r#"{"id":"77","status":"future_state"}"#);
    let result = client.payment_refund().get(&id(), &second()).await.unwrap();
    assert_eq!(result.id.as_str(), "77");
    check(
        rx.await.unwrap(),
        "GET",
        "/v1/payments/A%2F42/refunds/B%2317",
        json!(null),
    );
}

#[tokio::test]
async fn payment_refund_create() {
    let input: cobrizo::payment_refund::Create =
        serde_json::from_value(json!({"amount": 3.55})).unwrap();
    let (client, rx) = common::mock(200, r#"{"id":"77","status":"future_state"}"#);
    let result = client
        .payment_refund()
        .create(&id(), &input, &key())
        .await
        .unwrap();
    assert_eq!(result.id.as_str(), "77");
    check(
        rx.await.unwrap(),
        "POST",
        "/v1/payments/A%2F42/refunds",
        json!({"amount": 3.55}),
    );
}

#[tokio::test]
async fn payment_refund_total() {
    let (client, rx) = common::mock(200, r#"{"id":"77","status":"future_state"}"#);
    let result = client.payment_refund().total(&id(), &key()).await.unwrap();
    assert_eq!(result.id.as_str(), "77");
    check(
        rx.await.unwrap(),
        "POST",
        "/v1/payments/A%2F42/refunds",
        json!(null),
    );
}

#[tokio::test]
async fn payment_refund_list() {
    let (client, rx) = common::mock(200, r#"[{"id":"77","status":"future_state"}]"#);
    let result = client.payment_refund().list(&id()).await.unwrap();
    assert_eq!(result.len(), 1);
    check(
        rx.await.unwrap(),
        "GET",
        "/v1/payments/A%2F42/refunds",
        json!(null),
    );
}

#[tokio::test]
async fn payment_method_get() {
    let (client, rx) = common::mock(200, r#"[{"id":"77","status":"future_state"}]"#);
    let result = client.payment_method().get().await.unwrap();
    assert_eq!(result.len(), 1);
    check(rx.await.unwrap(), "GET", "/v1/payment_methods", json!(null));
}

#[tokio::test]
async fn payment_search() {
    let input: cobrizo::payment::Search =
        serde_json::from_value(json!({"offset": 1, "limit": 7})).unwrap();
    let (client, rx) = common::mock(
        200,
        r#"{"results":[{"id":77}],"paging":{"total":2,"offset":1,"limit":7}}"#,
    );
    let result = client.payment().search(&input).await.unwrap();
    assert!(result.results.is_some());
    check(
        rx.await.unwrap(),
        "GET",
        "/v1/payments/search?offset=1&limit=7",
        json!(null),
    );
}

#[tokio::test]
async fn payment_cancel() {
    let (client, rx) = common::mock(200, r#"{"id":"77","status":"future_state"}"#);
    let result = client.payment().cancel(&id(), &key()).await.unwrap();
    assert_eq!(result.id.as_str(), "77");
    check(
        rx.await.unwrap(),
        "PUT",
        "/v1/payments/A%2F42",
        json!({"status": "cancelled"}),
    );
}

#[tokio::test]
async fn payment_capture() {
    let (client, rx) = common::mock(200, r#"{"id":"77","status":"future_state"}"#);
    let result = client
        .payment()
        .capture(&id(), Some(&"10.5".parse().unwrap()), &key())
        .await
        .unwrap();
    assert_eq!(result.id.as_str(), "77");
    check(
        rx.await.unwrap(),
        "PUT",
        "/v1/payments/A%2F42",
        json!({"capture": true, "transaction_amount": 10.5}),
    );
}

#[tokio::test]
async fn payment_create() {
    let input: cobrizo::payment::Create =
        serde_json::from_value(json!({"transaction_amount": 10.75, "description": "case"}))
            .unwrap();
    let (client, rx) = common::mock(200, r#"{"id":"77","status":"future_state"}"#);
    let result = client.payment().create(&input, &key()).await.unwrap();
    assert_eq!(result.id.as_str(), "77");
    check(
        rx.await.unwrap(),
        "POST",
        "/v1/payments",
        json!({"transaction_amount": 10.75, "description": "case"}),
    );
}

#[tokio::test]
async fn payment_get() {
    let (client, rx) = common::mock(200, r#"{"id":"77","status":"future_state"}"#);
    let result = client.payment().get(&id()).await.unwrap();
    assert_eq!(result.id.as_str(), "77");
    check(rx.await.unwrap(), "GET", "/v1/payments/A%2F42", json!(null));
}

#[tokio::test]
async fn payment_update() {
    let input: cobrizo::payment::Update =
        serde_json::from_value(json!({"description": null})).unwrap();
    let (client, rx) = common::mock(200, r#"{"id":"77","status":"future_state"}"#);
    let result = client
        .payment()
        .update(&id(), &input, &key())
        .await
        .unwrap();
    assert_eq!(result.id.as_str(), "77");
    check(
        rx.await.unwrap(),
        "PUT",
        "/v1/payments/A%2F42",
        json!({"description": null}),
    );
}

#[tokio::test]
async fn payment_search_all() {
    let input: cobrizo::payment::Search =
        serde_json::from_value(json!({"offset": 1, "limit": 7})).unwrap();
    let (client, rx) = common::mock(
        200,
        r#"{"results":[{"id":77}],"paging":{"total":2,"offset":1,"limit":7}}"#,
    );
    let result = client.payment().search_all(&input).next().await.unwrap();
    assert!(result.is_some());
    check(
        rx.await.unwrap(),
        "GET",
        "/v1/payments/search?offset=1&limit=7",
        json!(null),
    );
}

#[tokio::test]
async fn pre_approval_create() {
    let input: cobrizo::pre_approval::Create =
        serde_json::from_value(json!({"reason": "plan"})).unwrap();
    let (client, rx) = common::mock(200, r#"{"id":"77","status":"future_state"}"#);
    let result = client.pre_approval().create(&input, &key()).await.unwrap();
    assert_eq!(result.id.as_str(), "77");
    check(
        rx.await.unwrap(),
        "POST",
        "/preapproval",
        json!({"reason": "plan"}),
    );
}

#[tokio::test]
async fn pre_approval_get() {
    let (client, rx) = common::mock(200, r#"{"id":"77","status":"future_state"}"#);
    let result = client.pre_approval().get(&id()).await.unwrap();
    assert_eq!(result.id.as_str(), "77");
    check(rx.await.unwrap(), "GET", "/preapproval/A%2F42", json!(null));
}

#[tokio::test]
async fn pre_approval_search() {
    let input: cobrizo::pre_approval::Search =
        serde_json::from_value(json!({"offset": 1, "limit": 7})).unwrap();
    let (client, rx) = common::mock(
        200,
        r#"{"results":[{"id":77}],"paging":{"total":2,"offset":1,"limit":7}}"#,
    );
    let result = client.pre_approval().search(&input).await.unwrap();
    assert!(result.results.is_some());
    check(
        rx.await.unwrap(),
        "GET",
        "/preapproval/search?offset=1&limit=7",
        json!(null),
    );
}

#[tokio::test]
async fn pre_approval_update() {
    let input: cobrizo::pre_approval::Update =
        serde_json::from_value(json!({"status": "paused"})).unwrap();
    let (client, rx) = common::mock(200, r#"{"id":"77","status":"future_state"}"#);
    let result = client
        .pre_approval()
        .update(&id(), &input, &key())
        .await
        .unwrap();
    assert_eq!(result.id.as_str(), "77");
    check(
        rx.await.unwrap(),
        "PUT",
        "/preapproval/A%2F42",
        json!({"status": "paused"}),
    );
}

#[tokio::test]
async fn pre_approval_plan_create() {
    let input: cobrizo::pre_approval_plan::Create =
        serde_json::from_value(json!({"reason": "plan"})).unwrap();
    let (client, rx) = common::mock(200, r#"{"id":"77","status":"future_state"}"#);
    let result = client
        .pre_approval_plan()
        .create(&input, &key())
        .await
        .unwrap();
    assert_eq!(result.id.as_str(), "77");
    check(
        rx.await.unwrap(),
        "POST",
        "/preapproval_plan",
        json!({"reason": "plan"}),
    );
}

#[tokio::test]
async fn pre_approval_plan_get() {
    let (client, rx) = common::mock(200, r#"{"id":"77","status":"future_state"}"#);
    let result = client.pre_approval_plan().get(&id()).await.unwrap();
    assert_eq!(result.id.as_str(), "77");
    check(
        rx.await.unwrap(),
        "GET",
        "/preapproval_plan/A%2F42",
        json!(null),
    );
}

#[tokio::test]
async fn pre_approval_plan_update() {
    let input: cobrizo::pre_approval_plan::Update =
        serde_json::from_value(json!({"status": "active"})).unwrap();
    let (client, rx) = common::mock(200, r#"{"id":"77","status":"future_state"}"#);
    let result = client
        .pre_approval_plan()
        .update(&id(), &input, &key())
        .await
        .unwrap();
    assert_eq!(result.id.as_str(), "77");
    check(
        rx.await.unwrap(),
        "PUT",
        "/preapproval_plan/A%2F42",
        json!({"status": "active"}),
    );
}

#[tokio::test]
async fn pre_approval_plan_search() {
    let input: cobrizo::pre_approval_plan::Search =
        serde_json::from_value(json!({"offset": 1, "limit": 7})).unwrap();
    let (client, rx) = common::mock(
        200,
        r#"{"results":[{"id":77}],"paging":{"total":2,"offset":1,"limit":7}}"#,
    );
    let result = client.pre_approval_plan().search(&input).await.unwrap();
    assert!(result.results.is_some());
    check(
        rx.await.unwrap(),
        "GET",
        "/preapproval_plan/search?offset=1&limit=7",
        json!(null),
    );
}

#[tokio::test]
async fn point_create_payment_intent() {
    let input: cobrizo::point::CreatePaymentIntent =
        serde_json::from_value(json!({"amount": 2500})).unwrap();
    let (client, rx) = common::mock(200, r#"{"id":"77","status":"future_state"}"#);
    let result = client
        .point()
        .create_payment_intent(&id(), &input, &key())
        .await
        .unwrap();
    assert_eq!(result.id.as_str(), "77");
    check(
        rx.await.unwrap(),
        "POST",
        "/point/integration-api/devices/A%2F42/payment-intents",
        json!({"amount": 2500}),
    );
}

#[tokio::test]
async fn point_search_payment_intent() {
    let (client, rx) = common::mock(200, r#"{"id":"77","status":"future_state"}"#);
    let result = client.point().search_payment_intent(&id()).await.unwrap();
    assert_eq!(result.id.as_str(), "77");
    check(
        rx.await.unwrap(),
        "GET",
        "/point/integration-api/payment-intents/A%2F42",
        json!(null),
    );
}

#[tokio::test]
async fn point_cancel_payment_intent() {
    let (client, rx) = common::mock(200, r#"{"id":"77","status":"future_state"}"#);
    let result = client
        .point()
        .cancel_payment_intent(&id(), &second(), &key())
        .await
        .unwrap();
    assert_eq!(result.id.as_str(), "77");
    check(
        rx.await.unwrap(),
        "DELETE",
        "/point/integration-api/devices/A%2F42/payment-intents/B%2317",
        json!(null),
    );
}

#[tokio::test]
async fn point_get_payment_intent_list() {
    let input: cobrizo::point::IntentSearch =
        serde_json::from_value(json!({"offset": 1, "limit": 7})).unwrap();
    let (client, rx) = common::mock(200, r#"{"events":[{"status":"OPEN"}]}"#);
    let result = client
        .point()
        .get_payment_intent_list(&input)
        .await
        .unwrap();
    assert!(result.events.is_some());
    check(
        rx.await.unwrap(),
        "GET",
        "/point/integration-api/payment-intents/events?offset=1&limit=7",
        json!(null),
    );
}

#[tokio::test]
async fn point_get_payment_intent_status() {
    let (client, rx) = common::mock(200, r#"{"id":"77","status":"future_state"}"#);
    let result = client
        .point()
        .get_payment_intent_status(&id())
        .await
        .unwrap();
    assert_eq!(result.status.as_deref(), Some("future_state"));
    check(
        rx.await.unwrap(),
        "GET",
        "/point/integration-api/payment-intents/A%2F42/events",
        json!(null),
    );
}

#[tokio::test]
async fn point_get_devices() {
    let input: cobrizo::point::DeviceSearch =
        serde_json::from_value(json!({"offset": 1, "limit": 7})).unwrap();
    let (client, rx) = common::mock(200, r#"{"devices":[{"id":"device"}]}"#);
    let result = client.point().get_devices(&input).await.unwrap();
    assert!(result.devices.is_some());
    check(
        rx.await.unwrap(),
        "GET",
        "/point/integration-api/devices?offset=1&limit=7",
        json!(null),
    );
}

#[tokio::test]
async fn point_change_device_operating_mode() {
    let input: cobrizo::point::ChangeDeviceOperatingMode =
        serde_json::from_value(json!({"operating_mode": "PDV"})).unwrap();
    let (client, rx) = common::mock(200, r#"{"operating_mode":"PDV"}"#);
    let result = client
        .point()
        .change_device_operating_mode(&id(), &input, &key())
        .await
        .unwrap();
    assert_eq!(result.operating_mode, "PDV");
    check(
        rx.await.unwrap(),
        "PATCH",
        "/point/integration-api/devices/A%2F42",
        json!({"operating_mode": "PDV"}),
    );
}

#[tokio::test]
async fn preference_get() {
    let (client, rx) = common::mock(200, r#"{"id":"77","status":"future_state"}"#);
    let result = client.preference().get(&id()).await.unwrap();
    assert_eq!(result.id.as_str(), "77");
    check(
        rx.await.unwrap(),
        "GET",
        "/checkout/preferences/A%2F42",
        json!(null),
    );
}

#[tokio::test]
async fn preference_create() {
    let input: cobrizo::preference::Create = serde_json::from_value(
        json!({"items": [{"title": "test", "unit_price": 10.25, "quantity": 2}]}),
    )
    .unwrap();
    let (client, rx) = common::mock(200, r#"{"id":"77","status":"future_state"}"#);
    let result = client.preference().create(&input, &key()).await.unwrap();
    assert_eq!(result.id.as_str(), "77");
    check(
        rx.await.unwrap(),
        "POST",
        "/checkout/preferences",
        json!({"items": [{"title": "test", "unit_price": 10.25, "quantity": 2}]}),
    );
}

#[tokio::test]
async fn preference_update() {
    let input: cobrizo::preference::Update =
        serde_json::from_value(json!({"external_reference": "test"})).unwrap();
    let (client, rx) = common::mock(200, r#"{"id":"77","status":"future_state"}"#);
    let result = client
        .preference()
        .update(&id(), &input, &key())
        .await
        .unwrap();
    assert_eq!(result.id.as_str(), "77");
    check(
        rx.await.unwrap(),
        "PUT",
        "/checkout/preferences/A%2F42",
        json!({"external_reference": "test"}),
    );
}

#[tokio::test]
async fn preference_search() {
    let input: cobrizo::preference::Search =
        serde_json::from_value(json!({"offset": 1, "limit": 7})).unwrap();
    let (client, rx) = common::mock(200, r#"{"elements":[{"id":"77"}],"total":1}"#);
    let result = client.preference().search(&input).await.unwrap();
    assert!(result.elements.is_some());
    check(
        rx.await.unwrap(),
        "GET",
        "/checkout/preferences/search?offset=1&limit=7",
        json!(null),
    );
}

#[tokio::test]
async fn oauth_create() {
    let input: cobrizo::oauth::Create=serde_json::from_value(json!({"client_id": "1", "code": "synthetic", "redirect_uri": "https://example.invalid/cb", "client_secret": "opaque"})).unwrap();
    let (client, rx) = common::mock(200, r#"{"access_token":"opaque","live_mode":false}"#);
    let result = client.oauth().create(&input, &key()).await.unwrap();
    assert_eq!(result.access_token, "opaque");
    assert!(!format!("{result:?}").contains("opaque"));
    check(
        rx.await.unwrap(),
        "POST",
        "/oauth/token",
        json!({"client_id": "1", "code": "synthetic", "redirect_uri": "https://example.invalid/cb", "client_secret": "opaque", "grant_type": "authorization_code"}),
    );
}

#[tokio::test]
async fn oauth_refresh() {
    let input: cobrizo::oauth::Refresh = serde_json::from_value(
        json!({"client_id": "1", "client_secret": "opaque", "refresh_token": "synthetic"}),
    )
    .unwrap();
    let (client, rx) = common::mock(200, r#"{"access_token":"opaque","live_mode":false}"#);
    let result = client.oauth().refresh(&input, &key()).await.unwrap();
    assert_eq!(result.access_token, "opaque");
    assert!(!format!("{result:?}").contains("opaque"));
    check(
        rx.await.unwrap(),
        "POST",
        "/oauth/token",
        json!({"client_id": "1", "client_secret": "opaque", "refresh_token": "synthetic", "grant_type": "refresh_token"}),
    );
}

#[tokio::test]
async fn oauth_get_authorization_url() {
    let request = cobrizo::oauth::Authorization {
        client_id: Some("123".into()),
        state: Some("a+b /".into()),
        redirect_uri: Some("https://example.invalid/cb".into()),
        ..Default::default()
    };
    let built = request.url().unwrap();
    let url = url::Url::parse(built.as_str()).unwrap();
    assert_eq!(
        url.origin().ascii_serialization(),
        "https://auth.mercadopago.com"
    );
    assert_eq!(url.path(), "/authorization");
    let query = url
        .query_pairs()
        .into_owned()
        .collect::<std::collections::HashMap<_, _>>();
    assert_eq!(query["state"], "a+b /");
    assert_eq!(query["platform_id"], "mp");
    assert_eq!(query["response_type"], "code");
    assert!(!format!("{built:?}").contains("example.invalid"));
}

#[tokio::test]
async fn merchant_order_create() {
    let input: cobrizo::merchant_order::Create =
        serde_json::from_value(json!({"external_reference": "test"})).unwrap();
    let (client, rx) = common::mock(200, r#"{"id":"77","status":"future_state"}"#);
    let result = client
        .merchant_order()
        .create(&input, &key())
        .await
        .unwrap();
    assert_eq!(result.id.as_str(), "77");
    check(
        rx.await.unwrap(),
        "POST",
        "/merchant_orders",
        json!({"external_reference": "test"}),
    );
}

#[tokio::test]
async fn merchant_order_get() {
    let (client, rx) = common::mock(200, r#"{"id":"77","status":"future_state"}"#);
    let result = client.merchant_order().get(&id()).await.unwrap();
    assert_eq!(result.id.as_str(), "77");
    check(
        rx.await.unwrap(),
        "GET",
        "/merchant_orders/A%2F42",
        json!(null),
    );
}

#[tokio::test]
async fn merchant_order_update() {
    let input: cobrizo::merchant_order::Update =
        serde_json::from_value(json!({"external_reference": "test"})).unwrap();
    let (client, rx) = common::mock(200, r#"{"id":"77","status":"future_state"}"#);
    let result = client
        .merchant_order()
        .update(&id(), &input, &key())
        .await
        .unwrap();
    assert_eq!(result.id.as_str(), "77");
    check(
        rx.await.unwrap(),
        "PUT",
        "/merchant_orders/A%2F42",
        json!({"external_reference": "test"}),
    );
}

#[tokio::test]
async fn merchant_order_search() {
    let input: cobrizo::merchant_order::Search =
        serde_json::from_value(json!({"offset": 1, "limit": 7})).unwrap();
    let (client, rx) = common::mock(200, r#"{"elements":[{"id":"77"}],"total":1}"#);
    let result = client.merchant_order().search(&input).await.unwrap();
    assert!(result.elements.is_some());
    check(
        rx.await.unwrap(),
        "GET",
        "/merchant_orders/search?offset=1&limit=7",
        json!(null),
    );
}

#[tokio::test]
async fn user_get() {
    let (client, rx) = common::mock(200, r#"{"id":77,"site_id":"MLA","tags":["test_user"]}"#);
    let result = client.user().get().await.unwrap();
    assert_eq!(result.id.as_str(), "77");
    check(rx.await.unwrap(), "GET", "/users/me", json!(null));
}

#[tokio::test]
async fn order_create() {
    let input: cobrizo::order::Create=serde_json::from_value(json!({"type": "online", "total_amount": "1.25", "transactions": {"payments": [{"amount": "1.25"}]}})).unwrap();
    let (client, rx) = common::mock(200, r#"{"id":"77","status":"future_state"}"#);
    let result = client.order().create(&input, &key()).await.unwrap();
    assert_eq!(result.id.as_str(), "77");
    check(
        rx.await.unwrap(),
        "POST",
        "/v1/orders",
        json!({"type": "online", "total_amount": "1.25", "transactions": {"payments": [{"amount": "1.25"}]}}),
    );
}

#[tokio::test]
async fn order_get() {
    let (client, rx) = common::mock(200, r#"{"id":"77","status":"future_state"}"#);
    let result = client.order().get(&id()).await.unwrap();
    assert_eq!(result.id.as_str(), "77");
    check(rx.await.unwrap(), "GET", "/v1/orders/A%2F42", json!(null));
}

#[tokio::test]
async fn order_process() {
    let (client, rx) = common::mock(200, r#"{"id":"77","status":"future_state"}"#);
    let result = client.order().process(&id(), &key()).await.unwrap();
    assert_eq!(result.id.as_str(), "77");
    check(
        rx.await.unwrap(),
        "POST",
        "/v1/orders/A%2F42/process",
        json!(null),
    );
}

#[tokio::test]
async fn order_capture() {
    let (client, rx) = common::mock(200, r#"{"id":"77","status":"future_state"}"#);
    let result = client.order().capture(&id(), &key()).await.unwrap();
    assert_eq!(result.id.as_str(), "77");
    check(
        rx.await.unwrap(),
        "POST",
        "/v1/orders/A%2F42/capture",
        json!(null),
    );
}

#[tokio::test]
async fn order_events() {
    let input: cobrizo::order::Events =
        serde_json::from_value(json!({"status": "processed"})).unwrap();
    let (client, rx) = common::mock(204, r#""#);
    client.order().events(&id(), &input, &key()).await.unwrap();
    check(
        rx.await.unwrap(),
        "POST",
        "/v1/orders/A%2F42/events",
        json!({"status": "processed"}),
    );
}

#[tokio::test]
async fn order_cancel() {
    let (client, rx) = common::mock(200, r#"{"id":"77","status":"future_state"}"#);
    let result = client.order().cancel(&id(), &key()).await.unwrap();
    assert_eq!(result.id.as_str(), "77");
    check(
        rx.await.unwrap(),
        "POST",
        "/v1/orders/A%2F42/cancel",
        json!(null),
    );
}

#[tokio::test]
async fn order_refund() {
    let input: cobrizo::order::Refund =
        serde_json::from_value(json!({"transactions": [{"id": "PAY", "amount": "3.25"}]})).unwrap();
    let (client, rx) = common::mock(200, r#"{"id":"77","status":"future_state"}"#);
    let result = client.order().refund(&id(), &input, &key()).await.unwrap();
    assert_eq!(result.id.as_str(), "77");
    check(
        rx.await.unwrap(),
        "POST",
        "/v1/orders/A%2F42/refund",
        json!({"transactions": [{"id": "PAY", "amount": "3.25"}]}),
    );
}

#[tokio::test]
async fn order_search() {
    let input: cobrizo::order::Search =
        serde_json::from_value(json!({"offset": 1, "limit": 7})).unwrap();
    let (client, rx) = common::mock(200, r#"{"data":[{"id":"77"}],"paging":{"total":"1"}}"#);
    let result = client.order().search(&input).await.unwrap();
    assert!(result.data.is_some());
    check(
        rx.await.unwrap(),
        "GET",
        "/v1/orders?offset=1&limit=7",
        json!(null),
    );
}

#[tokio::test]
async fn order_create_transaction() {
    let input: cobrizo::order::CreateTransaction =
        serde_json::from_value(json!({"payments": [{"amount": "30.00"}]})).unwrap();
    let (client, rx) = common::mock(
        200,
        r#"{"payments":[{"id":"77","amount":"30.00"}],"cash_outs":[{"id":"C1","amount":"20.00"}],"refunds":[{"id":"R1","status":"pending"}],"chargebacks":[{"id":"CB1","status":"opened"}]}"#,
    );
    let result = client
        .order()
        .create_transaction(&id(), &input, &key())
        .await
        .unwrap();
    assert_eq!(
        result.payments.unwrap()[0]
            .amount
            .as_ref()
            .unwrap()
            .as_str(),
        "30.00"
    );
    assert_eq!(
        result.cash_outs.unwrap()[0]
            .amount
            .as_ref()
            .unwrap()
            .as_str(),
        "20.00"
    );
    assert_eq!(
        result.refunds.unwrap()[0].status.as_deref(),
        Some("pending")
    );
    assert_eq!(
        result.chargebacks.unwrap()[0].id.as_ref().unwrap().as_str(),
        "CB1"
    );
    check(
        rx.await.unwrap(),
        "POST",
        "/v1/orders/A%2F42/transactions",
        json!({"payments": [{"amount": "30.00"}]}),
    );
}

#[tokio::test]
async fn order_update_transaction() {
    let input: cobrizo::order::UpdateTransaction =
        serde_json::from_value(json!({"amount": "4.95"})).unwrap();
    let (client, rx) = common::mock(
        200,
        r#"{"id":"B#17","amount":"4.95","status":"processed","payment_method":{"id":"visa"}}"#,
    );
    let result = client
        .order()
        .update_transaction(&id(), &second(), &input, &key())
        .await
        .unwrap();
    assert!(result.payment_method.is_some());
    assert_eq!(result.id.unwrap().as_str(), "B#17");
    assert_eq!(result.amount.unwrap().as_str(), "4.95");
    assert_eq!(result.status.as_deref(), Some("processed"));
    check(
        rx.await.unwrap(),
        "PUT",
        "/v1/orders/A%2F42/transactions/B%2317",
        json!({"amount": "4.95"}),
    );
}

#[tokio::test]
async fn order_delete_transaction() {
    let (client, rx) = common::mock(204, r#""#);
    client
        .order()
        .delete_transaction(&id(), &second(), &key())
        .await
        .unwrap();
    check(
        rx.await.unwrap(),
        "DELETE",
        "/v1/orders/A%2F42/transactions/B%2317",
        json!(null),
    );
}
