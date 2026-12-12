//! Behavioral regressions for the primary Go release.
mod common;
use cobrizo::{Error, Id, IdempotencyKey, order};
use serde_json::json;

fn id() -> Id {
    "101".parse().unwrap()
}
fn key() -> IdempotencyKey {
    "operation".parse().unwrap()
}

#[tokio::test]
async fn go_search_defaults_and_custom_filters() {
    let (c, rx) = common::mock(200, r#"{"results":[]}"#);
    let mut q = cobrizo::payment::Search::default();
    q.filters
        .insert("PAYMENT_TYPE_ID".into(), "credit_card".into());
    c.payment().search(&q).await.unwrap();
    let r = rx.await.unwrap();
    assert_eq!(r.method, "GET");
    assert!(r.body.is_empty());
    assert_eq!(r.headers["accept"], "application/json");
    assert_eq!(r.headers["content-type"], "application/json; charset=UTF-8");
    let pairs = url::form_urlencoded::parse(r.target.split_once('?').unwrap().1.as_bytes())
        .into_owned()
        .collect::<std::collections::BTreeMap<_, _>>();
    assert_eq!(pairs["limit"], "30");
    assert_eq!(pairs["offset"], "0");
    assert_eq!(pairs["payment_type_id"], "credit_card");
    q.filters.insert("access_token".into(), "forbidden".into());
    assert!(matches!(
        c.payment().search(&q).await,
        Err(Error::InvalidInput(_))
    ));
}
#[tokio::test]
async fn pre_approval_search_all() {
    let (c, rx) = common::mock(200, r#"{"results":[{"id":"sub1"}],"paging":{"total":1}}"#);
    let mut cursor = c.pre_approval().search_all(&Default::default());
    let sub = cursor.next().await.unwrap().unwrap();
    assert_eq!(sub.id.unwrap().as_str(), "sub1");
    assert!(cursor.next().await.unwrap().is_none());
    assert!(rx.await.unwrap().target.contains("limit=100"));
}
#[tokio::test]
async fn pre_approval_plan_search_all() {
    let (c, rx) = common::mock(200, r#"{"results":[{"id":"plan1"}],"paging":{"total":3}}"#);
    let mut cursor = c
        .pre_approval_plan()
        .search_all(&cobrizo::pre_approval_plan::Search {
            offset: Some(2),
            limit: Some(4),
            ..Default::default()
        });
    assert_eq!(cursor.next().await.unwrap().unwrap().id.as_str(), "plan1");
    assert!(cursor.next().await.unwrap().is_none());
    let r = rx.await.unwrap();
    assert!(r.target.contains("limit=4") && r.target.contains("offset=2"));
}
#[tokio::test]
async fn payment_capture_amount() {
    let (c, rx) = common::mock(200, r#"{"id":101,"captured":true}"#);
    let data = c
        .payment()
        .capture_amount(&id(), &"42.50".parse().unwrap(), &key())
        .await
        .unwrap();
    assert_eq!(data.captured, Some(true));
    assert!(
        rx.await
            .unwrap()
            .body
            .contains(r#""transaction_amount":42.50"#)
    );
}
#[tokio::test]
async fn disbursement_bare_list_and_total() {
    let (c, _) = common::mock(200, r#"[{"id":101,"amount":9.05}]"#);
    let r = c
        .disbursement_refund()
        .list_all(&id())
        .await
        .unwrap()
        .refunds
        .unwrap();
    assert_eq!(r[0].amount.as_ref().unwrap().as_str(), "9.05");
    let (c, rx) = common::mock(201, r#"{"id":101}"#);
    c.disbursement_refund()
        .total(&id(), &"202".parse().unwrap(), &key())
        .await
        .unwrap();
    assert_eq!(rx.await.unwrap().body, "{}");
}
#[test]
fn go_order_shipment_split_and_point_wire() {
    let wire = json!({"type":"point","config":{"notification_url":"https://example.invalid/notify","point":{"terminal_id":"device","ticket_number":"7"},"payment_method":{"default_type":"credit_card","default_id":"visa","installments_cost":"seller","default_installments":3,"installments":{"available":{"type":"all"}}},"online":{"auto_return_url":"https://example.invalid/return","differential_pricing":{"id":7}},"location":{"state_id":"AR-B"},"split_rules":{"amount_type":"fixed"}},"splits":[{"receiver_id":"owner","receiver_type":"owner","amount":"70"}],"shipment":{"width":0,"height":2.5,"express_shipment":false,"pick_up_on_seller":false},"items":[{"id":"one","title":"Item","currency_id":"ARS","warranty":false}],"additional_info":{"payer.ip_address":"192.0.2.1","sub_merchant":{"id":"42"}}});
    let order: order::Create = serde_json::from_value(wire.clone()).unwrap();
    assert_eq!(serde_json::to_value(order).unwrap(), wire);
    let wire = json!({"payments":[{"expiration_time":"PT30M","automatic_payments":{"subscription":{"id":"sub"}},"stored_credential":{"first_payment":false},"payment_method":{"financial_institution":"bank"}}],"cash_outs":[{"amount":"12.00","additional_info":{"external_cashier_id":42}}]});
    let body: order::CreateTransaction = serde_json::from_value(wire.clone()).unwrap();
    assert_eq!(serde_json::to_value(body).unwrap(), wire);
}
#[test]
fn go_order_response_accepts_legacy_types() {
    for warranty in [json!(false), json!("legacy")] {
        let raw = json!({"id":"order","shipment":{"width":0,"height":2.5},"config":{"location":{"state_id":"AR-B"}},"items":[{"warranty":warranty}],"transactions":{"refunds":[{"items":[{"id":"item","e2e_id":"x","amount":"7.00"}]}]}});
        let order: order::OrderResponse = serde_json::from_value(raw.clone()).unwrap();
        assert_eq!(serde_json::to_value(order).unwrap(), raw);
    }
}
