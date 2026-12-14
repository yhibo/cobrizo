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

#[test]
fn customer_update_decodes_numeric_phone_and_unassigned_address_id() {
    // Synthetic fields with the shapes in the Argentine update-customer response.
    let fixture = json!({
        "id":"test-customer", "phone":{"area_code":23,"number":12345678},
        "address":{"id":"","street_number":0}, "addresses":[{"id":""},{"id":42}],
        "live_mode":false
    });
    let profile: customer::CustomerResponse = serde_json::from_value(fixture.clone()).unwrap();
    let phone = profile.phone.unwrap();
    assert_eq!(phone.area_code.as_deref(), Some("23"));
    assert_eq!(phone.number.as_deref(), Some("12345678"));
    let address = profile.address.unwrap();
    assert!(address.id.is_none());
    assert_eq!(address.street_number.unwrap().as_str(), "0");
    let addresses = profile.addresses.unwrap();
    assert!(addresses[0].id.is_none());
    assert_eq!(addresses[1].id.as_ref().unwrap().as_str(), "42");
    assert_eq!(profile.live_mode, Some(false));

    let page: customer::CustomerSearchResultsPage = serde_json::from_value(json!({
        "results":[fixture,{"id":"test-2","phone":{"area_code":"011","number":"0023"}}]
    }))
    .unwrap();
    let rows = page.results.unwrap();
    assert_eq!(rows[0].id, profile.id);
    let text = rows[1].phone.as_ref().unwrap();
    assert_eq!(text.area_code.as_deref(), Some("011"));
    assert_eq!(text.number.as_deref(), Some("0023"));
}

#[test]
fn customer_contact_variants_are_response_only_and_keep_identifier_checks() {
    for value in [json!(-2), json!(1.25), json!(false), json!([]), json!({})] {
        for key in ["area_code", "number"] {
            assert!(
                serde_json::from_value::<customer::CustomerResponse>(
                    json!({"id":"test","phone":{(key):value}})
                )
                .is_err()
            );
        }
    }
    for extra in [
        json!({"id":""}),
        json!({"id":"test","address":{"id":" "}}),
        json!({"id":"test","address":{"id":1.5}}),
        json!({"id":"test","phone":[23,123]}),
        json!({"id":"test","address":[""]}),
        json!({"id":"test","addresses":[[""]]}),
    ] {
        assert!(serde_json::from_value::<customer::CustomerResponse>(extra).is_err());
    }
    for payload in [
        json!({"phone":{"number":23}}),
        json!({"phone":{"area_code":23}}),
        json!({"address":{"id":""}}),
    ] {
        assert!(serde_json::from_value::<customer::Create>(payload.clone()).is_err());
        assert!(serde_json::from_value::<customer::Update>(payload).is_err());
    }
}

#[test]
fn customer_receipt_preserves_phone_digits_alongside_provider_placeholders() {
    let wire = br#"{
        "id":"fixture","live_mode":false,
        "phone":{"area_code":23,"number":9007199254740993},
        "address":{"id":"","street_number":0},
        "addresses":[{}],"cards":[{}]
    }"#;
    let receipt: customer::CustomerResponse = serde_json::from_slice(wire).unwrap();
    assert_eq!(
        receipt.phone.unwrap().number.as_deref(),
        Some("9007199254740993")
    );
    assert_eq!(receipt.live_mode, Some(false));
    assert!(receipt.address.unwrap().id.is_none());
    assert!(receipt.addresses.unwrap()[0].id.is_none());
    assert!(receipt.cards.is_none());
    for invalid in [
        r#"{"id":"fixture","phone":{"number":22,"number":23}}"#,
        r#"{"id":"fixture","address":{"id":"","id":23}}"#,
        r#"{"id":"fixture","phone":{"area_code":2e3}}"#,
    ] {
        assert!(serde_json::from_str::<customer::CustomerResponse>(invalid).is_err());
    }
}

#[test]
fn customer_search_keeps_missing_links_distinct_from_the_profile_id() {
    let created: customer::CustomerResponse = serde_json::from_str(
        r#"{"id":"fixture","live_mode":false,"user_id":21,"merchant_id":32,"client_id":43}"#,
    )
    .unwrap();
    let results: customer::CustomerSearchResultsPage = serde_json::from_str(
        r#"{
            "paging":{"total":1,"limit":1,"offset":0},
            "results":[{
                "id":"fixture","live_mode":false,
                "address":{"id":null,"street_name":null,"street_number":null,"zip_code":null},
                "addresses":[],"cards":[],
                "metadata":{"extra":"fixture","user_id":54}
            }]
        }"#,
    )
    .unwrap();
    let rows = results.results.unwrap();
    let [customer] = rows.as_slice() else {
        panic!("expected the matching synthetic profile")
    };
    assert_eq!(customer.id, created.id);
    assert_eq!(customer.live_mode, Some(false));
    assert_eq!(created.user_id, Some(21));
    assert_eq!(created.merchant_id, Some(32));
    assert_eq!(created.client_id, Some(43));
    assert_eq!(customer.user_id, None);
    assert_eq!(customer.merchant_id, None);
    assert_eq!(customer.client_id, None);
    assert_eq!(customer.metadata.as_ref().unwrap()["user_id"], 54);
    assert!(customer.address.as_ref().unwrap().id.is_none());
    assert!(customer.cards.as_ref().unwrap().is_empty());
}
