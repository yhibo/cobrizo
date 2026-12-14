//! Synthetic Argentine QR receipts. Verify named fields along the payment and refund paths.

use cobrizo::{
    order::OrderResponse,
    qr::{Order, Register},
};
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

#[test]
fn general_order_requires_named_qr_and_financial_records() {
    let body = json!({
        "id":"ORD1", "type_response":{"qr_data":"synthetic","future":true},
        "transactions":{
            "refunds":[{
                "id":"R1", "transaction_id":"P1", "reference_id":"ref", "amount":"5.00",
                "status":"processed", "items":[{"id":"I1","e2e_id":"E1","amount":"5.00"}],
                "e2e_id":"E2","future":true
            }],
            "cash_outs":[{"id":"C1","status":"processed","amount":"3.00"}],
            "chargebacks":[{"id":"CB1","transaction_id":"P1","status":"opened"}]
        }
    });
    let decoded: OrderResponse = from_str(&body.to_string()).unwrap();
    assert_eq!(
        decoded.type_response.unwrap().qr_data.as_deref(),
        Some("synthetic")
    );
    let transactions = decoded.transactions.unwrap();
    let refund = transactions.refunds.unwrap().remove(0);
    assert_eq!(refund.transaction_id.as_deref(), Some("P1"));
    assert_eq!(refund.items.unwrap()[0].e2e_id.as_deref(), Some("E1"));
    assert_eq!(transactions.cash_outs.unwrap().len(), 1);
    assert_eq!(transactions.chargebacks.unwrap().len(), 1);

    for (path, fields) in [
        ("/type_response", "qr_data"),
        (
            "/transactions/refunds/0",
            "id transaction_id reference_id amount status items e2e_id",
        ),
        ("/transactions/refunds/0/items/0", "id e2e_id amount"),
        (
            "/transactions/cash_outs/0",
            "reference_id id amount status status_detail additional_info",
        ),
        (
            "/transactions/chargebacks/0",
            "id transaction_id case_id status references",
        ),
    ] {
        let mut changed = body.clone();
        let record = changed.pointer_mut(path).unwrap();
        *record = positional(record, fields);
        assert!(
            from_str::<OrderResponse>(&changed.to_string()).is_err(),
            "accepted positional record at ${path}"
        );
    }
}

fn discounted_order(applied: Value) -> Value {
    json!({
        "id":"ORD2","type":"qr","status":"processed",
        "discounts":{"payment_methods":[
            {"type":"account_money","new_total_amount":"9.50","future":true}
        ]},
        "transactions":{"payments":[{
            "id":"P2","status":"processed","amount":"10.00","paid_amount":"9.50",
            "payment_method":{"type":"account_money","id":"wallet","future":true},
            "discounts":applied
        }]}
    })
}

#[test]
fn both_clients_preserve_discount_objects_and_lists() {
    let entry = json!({"type":"account_money","future":true});
    for (applied, expected) in [
        (entry.clone(), vec!["account_money"]),
        (json!([entry]), vec!["account_money"]),
        (
            json!([entry, {"type":"future"}]),
            vec!["account_money", "future"],
        ),
        (json!([]), vec![]),
        (Value::Null, vec![]),
    ] {
        let body = discounted_order(applied).to_string();
        let qr: Order = from_str(&body).unwrap();
        let general: OrderResponse = from_str(&body).unwrap();
        let payment = general.transactions.unwrap().payments.unwrap().remove(0);
        let qr_payment = &qr.transactions.payments[0];
        assert_eq!(
            qr_payment
                .discounts
                .iter()
                .map(|d| d.kind.as_str())
                .collect::<Vec<_>>(),
            expected
        );
        assert_eq!(
            payment
                .discounts
                .iter()
                .flatten()
                .map(|d| d.kind.as_deref().unwrap())
                .collect::<Vec<_>>(),
            expected
        );
        let offered = general
            .discounts
            .unwrap()
            .payment_methods
            .unwrap()
            .remove(0);
        let price = &qr.discounts.unwrap().payment_methods[0];
        assert_eq!(price.new_total_amount.as_str(), "9.50");
        assert_eq!(
            offered.new_total_amount.as_ref(),
            Some(&price.new_total_amount)
        );
        assert_eq!(offered.kind.as_ref(), Some(&price.kind));
    }
}

#[test]
fn both_clients_require_named_prices_methods_and_applied_discounts() {
    let body = discounted_order(json!([{"type":"account_money"}]));
    for (path, fields) in [
        ("/discounts", "payment_methods"),
        ("/discounts/payment_methods/0", "type new_total_amount"),
        ("/transactions/payments/0/discounts/0", "type"),
        (
            "/transactions/payments/0/payment_method",
            "type installments id",
        ),
    ] {
        let mut changed = body.clone();
        let record = changed.pointer_mut(path).unwrap();
        *record = positional(record, fields);
        let raw = changed.to_string();
        assert!(from_str::<Order>(&raw).is_err(), "QR accepted ${path}");
        assert!(
            from_str::<OrderResponse>(&raw).is_err(),
            "general order accepted ${path}"
        );
    }
    let raw = discounted_order(json!(["account_money"])).to_string();
    assert!(from_str::<Order>(&raw).is_err());
    assert!(from_str::<OrderResponse>(&raw).is_err());
}
