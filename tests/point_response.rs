//! Synthetic Point order receipts and the separate request wire types.

use cobrizo::order;
use serde_json::{from_str, json};

#[test]
fn refunded_order_and_payment_totals_do_not_supply_a_refund_receipt() {
    let mut body = json!({
        "id":"order-local","type":"point","status":"refunded","status_detail":"refunded",
        "total_paid_amount":"2501.00"
    });
    let summary: order::OrderResponse = from_str(&body.to_string()).unwrap();
    assert_eq!(summary.status.as_deref(), Some("refunded"));
    assert!(summary.transactions.is_none());

    body["transactions"] = json!({"payments":[{
        "id":"payment-local","status":"refunded","refunded_amount":"2501.00"
    }]});
    let receipt: order::OrderResponse = from_str(&body.to_string()).unwrap();
    let transactions = receipt.transactions.unwrap();
    let payment = &transactions.payments.unwrap()[0];
    assert_eq!(
        payment.refunded_amount.as_ref().unwrap().to_minor_units(2),
        Some(250_100)
    );
    assert_eq!(payment.refunded_amount, receipt.total_paid_amount);
    assert!(payment.paid_amount.is_none());
    assert!(transactions.refunds.is_none());
}

#[test]
fn point_refund_preserves_its_own_id_and_the_original_payment_link() {
    // The refund has its own ID. Its transaction_id points to the payment.
    let body = json!({
        "id":"order-local","type":"point","status":"refunded","status_detail":"refunded",
        "total_paid_amount":"2794.25",
        "transactions":{
            "payments":[{
                "id":"payment-local","status":"refunded","status_detail":"refunded",
                "amount":"2794.25","paid_amount":"2794.25","refunded_amount":"2794.25",
                "payment_method":{"type":"account_money","id":"account_money"}
            }],
            "refunds":[{
                "id":"refund-local","transaction_id":"payment-local",
                "amount":"2794.25","status":"processed"
            }]
        }
    });
    let receipt: order::OrderResponse = from_str(&body.to_string()).unwrap();
    assert_eq!(receipt.id.as_str(), "order-local");
    assert_eq!(receipt.status.as_deref(), Some("refunded"));
    assert_eq!(receipt.status_detail, receipt.status);
    let transactions = receipt.transactions.unwrap();
    let [payment] = transactions.payments.as_deref().unwrap() else {
        panic!("expected one Point payment");
    };
    assert_eq!(payment.status, receipt.status);
    assert_eq!(payment.status_detail, receipt.status_detail);
    let method = payment.payment_method.as_ref().unwrap();
    assert_eq!(method.kind.as_deref(), Some("account_money"));
    assert_eq!(method.id.as_ref().unwrap().as_str(), "account_money");
    assert!(payment.provider.is_none());
    let [refund] = transactions.refunds.as_deref().unwrap() else {
        panic!("expected one Point refund");
    };
    assert_eq!(refund.id.as_ref().unwrap().as_str(), "refund-local");
    assert_eq!(refund.status.as_deref(), Some("processed"));
    assert_eq!(refund.transaction_id.as_deref(), Some("payment-local"));
    assert_eq!(
        refund.transaction_id.as_deref(),
        payment.id.as_ref().map(cobrizo::Id::as_str)
    );
    for amount in [
        &receipt.total_paid_amount,
        &payment.amount,
        &payment.paid_amount,
        &payment.refunded_amount,
        &refund.amount,
    ] {
        assert_eq!(amount.as_ref().unwrap().to_minor_units(2), Some(279_425));
    }
}

#[test]
fn point_refund_preserves_conflicting_payment_links_and_amounts() {
    // Both row statuses are synthetic variants. Neither guarantees a match.
    for (status, target, amount, cents) in [
        ("processed", "another-payment", "2501.00", 250_100),
        ("refunded", "payment-local", "2500.99", 250_099),
    ] {
        let body = json!({
            "id":"order-local","type":"point","status":"refunded","status_detail":"refunded",
            "transactions":{
                "payments":[{"id":"payment-local","refunded_amount":"2501.00"}],
                "refunds":[{"transaction_id":target,"amount":amount,"status":status}]
            }
        });
        let receipt: order::OrderResponse = from_str(&body.to_string()).unwrap();
        let transactions = receipt.transactions.unwrap();
        let payment = &transactions.payments.unwrap()[0];
        let refund = &transactions.refunds.unwrap()[0];
        assert_eq!(refund.status.as_deref(), Some(status));
        assert!(refund.id.is_none());
        let row = (
            refund.transaction_id.as_deref().unwrap(),
            refund.amount.as_ref().unwrap().to_minor_units(2),
        );
        let cumulative = (
            payment.id.as_ref().unwrap().as_str(),
            payment.refunded_amount.as_ref().unwrap().to_minor_units(2),
        );
        assert_eq!(row, (target, Some(cents)));
        assert_eq!(cumulative, ("payment-local", Some(250_100)));
        assert_ne!(row, cumulative);
    }
}

#[test]
fn point_order_distinguishes_selected_installments_from_the_preset() {
    for selected in [json!(6), json!("6")] {
        let body = json!({
            "id": "order-local", "type": "point", "country_code": "AR",
            "config": {"payment_method": {
                "default_type": "credit_card", "default_installments": 3, "installments_cost": "seller"
            }},
            "transactions": {"payments": [{
                "payment_method": {"type": "credit_card", "installments": selected}
            }]}
        });
        let receipt: order::OrderResponse = from_str(&body.to_string()).unwrap();
        let preset = receipt.config.unwrap().payment_method.unwrap();
        assert_eq!(preset.default_installments, Some(3));
        assert_eq!(preset.installments_cost.as_deref(), Some("seller"));
        let payments = receipt.transactions.unwrap().payments.unwrap();
        let method = payments[0].payment_method.as_ref().unwrap();
        assert_eq!(method.installments, Some(6));
        assert_eq!(json!(method)["installments"], 6);
    }
}

#[test]
fn selected_installments_remain_optional_and_must_fit_an_unsigned_integer() {
    for body in [r#"{}"#, r#"{"installments":null}"#] {
        let method: order::PaymentMethodResponse = from_str(body).unwrap();
        assert_eq!(method.installments, None);
    }
    for value in [
        r#""""#,
        r#""+6""#,
        r#""-1""#,
        r#"" 6""#,
        r#""6.5""#,
        r#""6e1""#,
        r#""18446744073709551616""#,
        "18446744073709551616",
        "-1",
        "6.5",
        "true",
        "[]",
        "{}",
    ] {
        let body = format!(r#"{{"installments":{value}}}"#);
        assert!(
            from_str::<order::PaymentMethodResponse>(&body).is_err(),
            "{body}"
        );
    }
}

#[test]
fn string_counts_are_rejected_on_order_requests_and_presets() {
    let method = r#"{"installments":"6"}"#;
    assert!(from_str::<order::PaymentMethodRequest>(method).is_err());
    assert!(from_str::<order::CreatePaymentMethodRequest>(method).is_err());
    assert!(from_str::<order::Events>(r#"{"status":"processed","installments":"1"}"#).is_err());
    let preset = r#"{"default_installments":"6"}"#;
    assert!(from_str::<order::PaymentMethodConfigRequest>(preset).is_err());
    assert!(from_str::<order::PaymentMethodConfig>(preset).is_err());
}
