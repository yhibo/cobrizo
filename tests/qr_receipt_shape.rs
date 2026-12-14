//! Synthetic Argentine QR receipts. Verify named fields along the payment and refund paths.

use cobrizo::qr::{Order, Register};
use serde_json::{Value, from_str, json};

// Reproduce Serde's positional struct layout, including every optional slot.
// Missing optional fields become null. The object and list carry the same evidence.
fn positional(object: &Value, fields: &str) -> Value {
    Value::Array(
        fields
            .split_whitespace()
            .map(|key| object[key].clone())
            .collect(),
    )
}

#[test]
fn register_requires_named_ownership_fields() {
    let body = json!({"id":3, "user_id":1, "external_id":"POS3", "future":true});
    let register: Register = from_str(&body.to_string()).unwrap();
    assert_eq!(register.id.as_str(), "3");
    assert_eq!(register.user_id.unwrap().as_str(), "1");
    assert_eq!(register.external_id.as_deref(), Some("POS3"));

    let list = positional(
        &body,
        "id name status user_id store_id external_store_id external_id
         date_created date_last_updated config qr_response",
    );
    assert!(from_str::<Register>(&list.to_string()).is_err());
}

#[test]
fn qr_evidence_requires_objects_even_when_all_positional_values_match() {
    let body = json!({
        "id":"ORD4", "live_mode":false, "type":"qr", "external_reference":"sample",
        "user_id":1, "country_code":"ARG", "currency":"ARS", "items":[], "future":true,
        "status":"processed", "status_detail":"partially_refunded",
        "total_amount":"24.70", "total_paid_amount":"24.70",
        "integration_data":{"application_id":2, "future":true},
        "config":{"qr":{"external_pos_id":"POS3", "mode":"dynamic", "future":true}, "future":true},
        "transactions":{
            "payments":[{
                "id":"PAY5", "live_mode":false, "status":"processed", "status_detail":"accredited",
                "amount":"24.70", "paid_amount":"24.70", "refunded_amount":"5.00",
                "discounts":[], "future":true
            }],
            "refunds":[{
                "id":"REF6", "transaction_id":"PAY5", "amount":"5.00", "status":"processed",
                "future":true
            }],
            "future":true
        }
    });
    let order: Order = from_str(&body.to_string()).unwrap();
    assert_eq!(order.live_mode, Some(false));
    assert_eq!(order.config.unwrap().qr.external_pos_id, "POS3");
    let payment = &order.transactions.payments[0];
    assert_eq!(payment.live_mode, Some(false));
    assert_eq!(order.transactions.refunds[0].transaction_id, payment.id);

    for (path, fields) in [
        (
            "",
            "id live_mode status status_detail type external_reference user_id country_code
             currency description processing_mode integration_data marketplace_fee items
             discounts total_amount total_paid_amount created_date last_updated_date
             expiration_time config transactions type_response",
        ),
        (
            "/integration_data",
            "application_id platform_id integrator_id sponsor",
        ),
        ("/config", "qr"),
        ("/config/qr", "external_pos_id mode"),
        ("/transactions", "payments refunds"),
        (
            "/transactions/payments/0",
            "id live_mode status status_detail amount paid_amount refunded_amount
             payment_method discounts reference_id",
        ),
        (
            "/transactions/refunds/0",
            "id transaction_id amount status reference_id",
        ),
    ] {
        let mut changed = body.clone();
        let record = changed.pointer_mut(path).unwrap();
        *record = positional(record, fields);
        assert!(
            from_str::<Order>(&changed.to_string()).is_err(),
            "accepted positional record at ${path}"
        );
    }
}

#[test]
fn qr_data_must_come_from_a_named_field() {
    let order = |payload: Value| {
        let body = json!({"id":"ORD4","status":"created","type_response":payload});
        from_str::<Order>(&body.to_string())
    };
    let register = |payload: Value| {
        let body = json!({"id":3,"qr_response":payload});
        from_str::<Register>(&body.to_string())
    };
    let dynamic = order(json!({"qr_data":"synthetic","future":true})).unwrap();
    assert_eq!(dynamic.qr_data(), Some("synthetic"));
    let reusable = register(json!({"qr_code":"synthetic","future":true})).unwrap();
    assert_eq!(
        reusable.qr_response.unwrap().qr_code.as_deref(),
        Some("synthetic")
    );
    assert!(order(json!(["synthetic"])).is_err());
    assert!(register(json!([null, null, null, null, "synthetic"])).is_err());
}
