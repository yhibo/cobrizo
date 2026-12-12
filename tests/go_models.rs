//! Synthetic payloads covering fields present in the Go reference models.
use cobrizo::{
    advanced_payment, card_token, customer, customer_card, invoice, merchant_order, payment, point,
    pre_approval, preference,
};
use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Value, json};

fn round_trip<T: DeserializeOwned + Serialize>(body: Value) {
    let value: T = serde_json::from_str(&body.to_string()).unwrap();
    assert_eq!(serde_json::to_value(value).unwrap(), body);
}

#[test]
fn go_card_and_customer_fields() {
    round_trip::<card_token::Create>(json!({
        "site_id":"MLA",
        "cardholder":{"name":"Fixture","identification":{"type":"fixture","number":"demo"}}
    }));
    let card = json!({"issuer":{"id":"demo","name":"Fixture"},"payment_method_id":"demo"});
    round_trip::<customer_card::Create>(card.clone());
    round_trip::<customer_card::Update>(card.clone());
    round_trip::<customer::CreateCard>(card);
    let response = json!({
        "id":"fixture", "card_number_id":"dummy",
        "additional_info":{"request_public":"yes","api_client_scope":"test"}
    });
    round_trip::<customer_card::CustomerCardResponse>(response.clone());
    round_trip::<customer::CustomerResponse>(json!({
        "id":"fixture", "cards":[response], "status":"test","user_id":8, "merchant_id":9, "client_id":10,
        "addresses":[{"city":{"name":"Demo"},"state":{"id":"a"},"neighborhood":{"name":"Test"}}]
    }));
    let c: customer::CustomerResponse =
        serde_json::from_str(r#"{"id":"fixture","address":{"street_number":23}}"#).unwrap();
    assert_eq!(c.address.unwrap().street_number.unwrap().as_str(), "23");
}

#[test]
fn go_payment_routing_and_amounts() {
    round_trip::<payment::Create>(json!({
        "issuer_id":"demo", "campaign_id":2,
        "amounts":{"collector":{"transaction":100.75,"currency_id":"ARS"}},
        "counter_currency":{"currency_id":"USD"},
        "merchant_services":{"fraud_scoring":false,"fraud_manual_review":true},
        "order":{"type":"fixture","id":12}, "payment_method_option_id":"fixture",
        "merchant_account_id":"fixture", "processing_mode":"demo","net_amount":98.75,
        "device_id":"synthetic", "back_urls":["https://example.invalid/ok"],
        "payer":{"authentication_type":"test", "is_first_purchase_online":true},
        "taxes":[{"type":"fixture","value":1.5,"percentage":false}],
        "additional_info":{"barcode":{"type":"demo","content":"test"},"items":[{"currency_identifier":"ARS"}]}
    }));
    round_trip::<payment::PaymentResponse>(json!({
        "id":"fixture", "device_id":"demo", "device_identifier":"test",
        "forward_data":{"sub_merchant":{"legal_name":"Demo"}},
        "back_urls":{"success":"https://example.invalid/ok"},
        "counter_currency":{"currency_id":"USD","rate":13.75,"amount":12.25,"amount_refunded":0},
        "amounts":{"collector":{"net_received":2.5},"payer":{"total_paid":3.5}},
        "point_of_interaction":{"transaction_data":{"payment_reference":{"id":"ref"},"first_time_use":false}}
    }));
}

#[test]
fn go_payment_search_and_masked_expiration() {
    let fixture = json!({
        "id":"fixture", "payer":{"first_name":"Demo", "is_prime_user":true},
        "device_identifier":"fixture", "back_urls":{"failure":"https://example.invalid/no"},
        "amounts":{"payer":{"currency_id":"ARS","total_paid":5.25}},
        "counter_currency":{"amount":12.25}, "card":{"expiration_month":"***","expiration_year":2099},
        "additional_info":{"items":[{"warranty":"true","unit_price":"3.75","quantity":"2"}]},
        "order":{"id":"abc"}
    });
    for mut value in [
        serde_json::to_value(
            serde_json::from_str::<payment::PaymentResponse>(&fixture.to_string()).unwrap(),
        )
        .unwrap(),
        serde_json::to_value(
            serde_json::from_str::<payment::PaymentSearchResult>(&fixture.to_string()).unwrap(),
        )
        .unwrap(),
    ] {
        assert!(value["card"].get("expiration_month").is_none());
        assert_eq!(value["card"]["expiration_year"], 2099);
        let item = value["additional_info"]["items"][0].take();
        assert_eq!(
            item,
            json!({"warranty":"true", "unit_price":3.75,"quantity":2})
        );
        for key in [
            "device_identifier",
            "back_urls",
            "counter_currency",
            "amounts",
            "payer",
            "order",
        ] {
            assert_eq!(value[key], fixture[key]);
        }
    }
    round_trip::<payment::PaymentResponse>(json!({"id":"fixture","counter_currency":"ARS"}));
}

#[test]
fn go_preference_create_update_and_response() {
    let body = json!({
        "device_id":"fixture", "counter_currency":{"currency_id":"USD"},
        "amounts":{"payer":{"currency_id":"ARS","transaction":1.75}},
        "shipments":{"default_shipping_method":"fixture","receiver_address":{"local_pickup":true,"express_shipment":false}}
    });
    round_trip::<preference::Create>(body.clone());
    round_trip::<preference::Update>(body);
    round_trip::<preference::PreferenceResponse>(json!({
        "id":"fixture","last_updated":"2026-01-01T00:00:00Z",
        "amounts":{"collector":{"transaction":8.25}},
        "counter_currency":{"currency_id":"ARS"}
    }));
}

#[test]
fn go_recurring_and_invoice_details() {
    round_trip::<pre_approval::Create>(json!({
        "collector_id":"fixture",
        "auto_recurring":{"free_trial":{"first_invoice_offset":7,"frequency":1,"frequency_type":"months"}}
    }));
    round_trip::<pre_approval::Update>(json!({
        "auto_recurring":{"start_date":"2026-02-01T00:00:00Z","end_date":"2026-03-01T00:00:00Z"}
    }));
    let result = json!({"id":"fixture","payer_email":"user@example.invalid","card_id":"card",
        "sandbox_init_point":"https://example.invalid","auto_recurring":{"start_date":"2026-02-01T00:00:00Z"}});
    round_trip::<pre_approval::PreApprovalResponse>(result.clone());
    round_trip::<pre_approval::PreApprovalUpdateResponse>(result.clone());
    round_trip::<pre_approval::PreApprovalResults>(result);
    round_trip::<invoice::InvoiceResponse>(json!({
        "id":"fixture", "payment_method_id":"demo", "next_retry_date":"2026-02-01T00:00:00Z"
    }));
}

#[test]
fn go_point_merchant_order_and_advanced_payment() {
    round_trip::<point::CreatePaymentIntent>(json!({
        "payment":{"id":123}, "additional_info":{"ticket_number":"demo"}
    }));
    round_trip::<merchant_order::Create>(json!({"sponsor_id":1}));
    round_trip::<merchant_order::MerchantOrderResponse>(json!({
        "id":"fixture","items":[{"category_id":"demo","picture_url":"https://example.invalid/fixture"}],
        "shipments":[{"shipping_substatus":"test","receiver_address":{"address_line":"Test"}}]
    }));
    round_trip::<advanced_payment::AdvancedPaymentResponse>(json!({
        "id":"fixture","payer":{"id":"demo","type":"guest"}
    }));
}
