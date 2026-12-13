//! Synthetic Point order receipts and the separate request wire types.

use cobrizo::order;
use serde_json::{from_str, json};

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
