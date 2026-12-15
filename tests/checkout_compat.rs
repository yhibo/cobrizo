//! Synthetic variants of the documented Checkout Pro response fields.
//! Keep requests strict even when a nested type is shared with a response.
mod common;

use cobrizo::{Error, Failure, merchant_order, payment, preference};
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

fn read(request: common::Request, path: &str) {
    assert_eq!(request.method, "GET");
    assert_eq!(request.target, path);
    assert_eq!(request.headers["authorization"], "Bearer fixture");
    assert!(!request.headers.contains_key("x-idempotency-key"));
    assert!(request.body.is_empty());
}

#[tokio::test]
async fn preference_receipts_accept_empty_placeholders_without_changing_the_post() {
    let request =
        r#"{"items":[{"title":"Demo","quantity":2,"unit_price":24.50,"currency_id":"ARS"}]}"#;
    let body = serde_json::from_str::<preference::Create>(request).unwrap();
    let response = r#"{
        "id":"pref-1","client_id":"0024","collector_id":7,
        "items":[{"id":"","title":"Demo","quantity":2,"unit_price":"24.50","currency_id":"ARS"}],
        "payer":{"phone":{"number":0},"address":{"street_number":""}},
        "payment_methods":{
            "excluded_payment_methods":[{"id":""},{"id":"visa"}],
            "excluded_payment_types":[{"id":""}],
            "installments":"","default_installments":""
        },
        "shipments":{"receiver_address":{"street_number":0}},
        "sandbox_init_point":"https://example.invalid/checkout"
    }"#;
    let (client, rx) = common::mock(201, response);
    let pref = client
        .preference()
        .create(&body, &"intent".parse().unwrap())
        .await
        .unwrap();
    assert_eq!(pref.id.as_str(), "pref-1");
    assert_eq!(pref.client_id.as_deref(), Some("0024"));
    let items = pref.items.unwrap();
    assert!(items[0].id.is_none());
    assert_eq!(items[0].unit_price.as_ref().unwrap().as_str(), "24.50");
    let payer = pref.payer.unwrap();
    assert_eq!(payer.phone.unwrap().number.as_deref(), Some("0"));
    assert_eq!(payer.address.unwrap().street_number.as_deref(), Some(""));
    let methods = pref.payment_methods.unwrap();
    let excluded = methods.excluded_payment_methods.unwrap();
    assert!(excluded[0].id.is_none());
    assert_eq!(excluded[1].id.as_ref().unwrap().as_str(), "visa");
    assert!(methods.excluded_payment_types.unwrap()[0].id.is_none());
    assert!(methods.installments.is_none() && methods.default_installments.is_none());
    let address = pref.shipments.unwrap().receiver_address.unwrap();
    assert_eq!(address.street_number.as_deref(), Some("0"));
    assert_eq!(
        pref.sandbox_init_point.as_deref(),
        Some("https://example.invalid/checkout")
    );
    let sent = rx.await.unwrap();
    assert_eq!(sent.method, "POST");
    assert_eq!(sent.target, "/checkout/preferences");
    assert_eq!(sent.headers["x-idempotency-key"], "intent");
    assert_eq!(
        serde_json::from_str::<Value>(&sent.body).unwrap(),
        serde_json::from_str::<Value>(request).unwrap()
    );
}

#[tokio::test]
async fn preference_lookup_and_search_preserve_exact_identifiers_and_amounts() {
    let (client, rx) = common::mock(
        200,
        r#"{
        "id":"pref-1","client_id":9007199254740993,
        "items":[{"id":123,"type":"digital","unit_price":9007199254740993.20}],
        "payer":{"phone":{"number":"00123"},"address":{"street_number":41}},
        "payment_methods":{"installments":1,"default_installments":null},
        "shipments":{"cost":0.00,"receiver_address":{"street_number":"3B"}}
    }"#,
    );
    let pref = client
        .preference()
        .get(&"pref-1".parse().unwrap())
        .await
        .unwrap();
    assert_eq!(pref.client_id.as_deref(), Some("9007199254740993"));
    let item = pref.items.unwrap().pop().unwrap();
    assert_eq!(item.id.unwrap().as_str(), "123");
    assert_eq!(item.kind.as_deref(), Some("digital"));
    assert_eq!(item.unit_price.unwrap().as_str(), "9007199254740993.20");
    let payer = pref.payer.unwrap();
    assert_eq!(payer.phone.unwrap().number.as_deref(), Some("00123"));
    assert_eq!(payer.address.unwrap().street_number.as_deref(), Some("41"));
    let methods = pref.payment_methods.unwrap();
    assert_eq!(methods.installments, Some(1));
    assert_eq!(methods.default_installments, None);
    let shipment = pref.shipments.unwrap();
    assert_eq!(shipment.cost.unwrap().as_str(), "0.00");
    assert_eq!(
        shipment.receiver_address.unwrap().street_number.as_deref(),
        Some("3B")
    );
    read(rx.await.unwrap(), "/checkout/preferences/pref-1");

    let (client, rx) = common::mock(
        200,
        r#"{
        "elements":[{"id":"pref-1","concept_id":"","processing_modes":"","live_mode":false},
                    {"id":"pref-2","concept_id":0,"processing_modes":["aggregator"]}],
        "next_offset":2,"total":2
    }"#,
    );
    let page = client
        .preference()
        .search(&preference::Search::default())
        .await
        .unwrap();
    let rows = page.elements.unwrap();
    assert_eq!(rows[0].id.as_ref(), Some(&pref.id));
    assert_eq!(rows[0].live_mode, Some(false));
    assert!(rows[0].concept_id.is_none() && rows[0].processing_modes.is_none());
    assert_eq!(rows[1].concept_id, Some(0));
    assert_eq!(rows[1].processing_modes.as_ref().unwrap(), &["aggregator"]);
    read(
        rx.await.unwrap(),
        "/checkout/preferences/search?limit=30&offset=0",
    );
}

#[tokio::test]
async fn payment_lookup_and_search_accept_only_documented_empty_optional_ids() {
    let payload = r#"{"id":37,"sponsor_id":"","differential_pricing_id":"",
        "collector_id":7,"currency_id":"ARS","transaction_amount":"24.50",
        "transaction_amount_refunded":0,"live_mode":false,"status":"approved"}"#;
    let (client, rx) = common::mock(200, payload);
    let result = client.payment().get(&"37".parse().unwrap()).await.unwrap();
    assert_eq!(result.id.as_str(), "37");
    assert!(result.sponsor_id.is_none() && result.differential_pricing_id.is_none());
    assert_eq!(
        result.transaction_amount.as_ref().unwrap().as_str(),
        "24.50"
    );
    assert_eq!(result.collector_id, Some(7));
    read(rx.await.unwrap(), "/v1/payments/37");

    let (client, rx) = common::mock(200, &format!(r#"{{"results":[{payload}]}}"#));
    let page = client
        .payment()
        .search(&payment::Search::default())
        .await
        .unwrap();
    let entry = page.results.unwrap().pop().unwrap();
    assert_eq!(entry.id.as_ref(), Some(&result.id));
    assert_eq!(entry.transaction_amount, result.transaction_amount);
    assert!(entry.sponsor_id.is_none() && entry.differential_pricing_id.is_none());
    read(rx.await.unwrap(), "/v1/payments/search?limit=30&offset=0");

    let full: payment::PaymentResponse = serde_json::from_str(
        r#"{"id":38,"sponsor_id":18,"differential_pricing_id":9007199254740993}"#,
    )
    .unwrap();
    assert_eq!(full.sponsor_id, Some(18));
    assert_eq!(
        full.differential_pricing_id.unwrap().as_str(),
        "9007199254740993"
    );
}

#[tokio::test]
async fn merchant_order_reports_cancellation_and_supports_dated_searches() {
    let payload = r#"{"id":42,"canceled":true,"preference_id":"pref-1",
        "shipments":[{"shipment_type":"shipping","substatus":"pending","service_id":23,
        "receiver_address":{"city":{"id":"","name":"City"},"phone":1234,"zip_code":5000,
        "street_number":0,"latitude":-31.410,"longitude":0}}]}"#;
    let (client, rx) = common::mock(200, payload);
    let current = client
        .merchant_order()
        .get(&"42".parse().unwrap())
        .await
        .unwrap();
    assert_eq!(current.cancelled, Some(true));
    let shipment = current.shipments.unwrap().pop().unwrap();
    assert_eq!(shipment.shipping_type.as_deref(), Some("shipping"));
    assert_eq!(shipment.shipping_substatus.as_deref(), Some("pending"));
    assert_eq!(shipment.service_id.as_deref(), Some("23"));
    let address = shipment.receiver_address.unwrap();
    assert!(address.city.unwrap().id.is_none());
    assert_eq!(address.phone.as_deref(), Some("1234"));
    assert_eq!(address.zip_code.as_deref(), Some("5000"));
    assert_eq!(address.street_number.as_deref(), Some("0"));
    assert_eq!(address.latitude.as_deref(), Some("-31.410"));
    assert_eq!(address.longitude.as_deref(), Some("0"));
    read(rx.await.unwrap(), "/merchant_orders/42");

    let (client, rx) = common::mock(200, &format!(r#"{{"elements":[{payload}]}}"#));
    let criteria: merchant_order::Search = serde_json::from_value(json!({
        "last_udpated_from":"2026-01-01","last_updated_to":"2026-01-02"
    }))
    .unwrap();
    assert_eq!(criteria.last_udpated_from.as_deref(), Some("2026-01-01"));
    assert_eq!(criteria.last_udpated_to.as_deref(), Some("2026-01-02"));
    let page = client.merchant_order().search(&criteria).await.unwrap();
    assert_eq!(page.elements.unwrap()[0].cancelled, Some(true));
    read(
        rx.await.unwrap(),
        concat!(
            "/merchant_orders/search?last_updated_from=2026-01-01",
            "&last_updated_to=2026-01-02&limit=30&offset=0"
        ),
    );
    let legacy = json!({"id":"42","cancelled":false,"shipments":[{"shipping_type":"shipping",
        "shipping_substatus":"pending","service_id":"07","receiver_address":{"latitude":"-31.410"}}]});
    let order: merchant_order::MerchantOrderResponse =
        serde_json::from_value(legacy.clone()).unwrap();
    assert_eq!(serde_json::to_value(order).unwrap(), legacy);
}

#[track_caller]
fn rejects<T: DeserializeOwned>(raw: &str) {
    assert!(serde_json::from_str::<T>(raw).is_err(), "accepted {raw}");
}

#[tokio::test]
async fn merchant_order_search_sends_the_exact_reference_and_a_short_creation_window() {
    let query = merchant_order::Search {
        application_id: Some("81".into()),
        site_id: Some("MLA".into()),
        external_reference: Some("synthetic-order-7A+01".into()),
        date_created_from: Some("2026-12-12T14:00:00-03:00".into()),
        date_created_to: Some("2026-12-12T14:05:00-03:00".into()),
        limit: Some(1),
        offset: Some(0),
        ..Default::default()
    };
    for (body, rows) in [
        (r#"{"elements":[],"next_offset":0,"total":0}"#, Some(0)),
        (r#"{"elements":null,"next_offset":0,"total":0}"#, None),
    ] {
        let (client, rx) = common::mock(200, body);
        let page = client.merchant_order().search(&query).await.unwrap();
        assert_eq!(page.elements.as_ref().map(Vec::len), rows);
        assert_eq!(page.total, Some(0));
        assert_eq!(page.next_offset, Some(0));
        read(
            rx.await.unwrap(),
            concat!(
                "/merchant_orders/search?application_id=81",
                "&date_created_from=2026-12-12T14%3A00%3A00-03%3A00",
                "&date_created_to=2026-12-12T14%3A05%3A00-03%3A00",
                "&external_reference=synthetic-order-7A%2B01&limit=1&offset=0&site_id=MLA"
            ),
        );
    }
}

#[test]
fn empty_merchant_order_pages_preserve_reported_totals_and_offsets() {
    for (body, total, next_offset) in [
        (r#"{"elements":[],"total":0}"#, Some(0), None),
        (r#"{"elements":[],"next_offset":1}"#, None, Some(1)),
        (r#"{"elements":[]}"#, None, None),
        (
            r#"{"elements":[],"total":7,"next_offset":7}"#,
            Some(7),
            Some(7),
        ),
    ] {
        let page: merchant_order::MerchantOrderSearchResultsPage =
            serde_json::from_str(body).unwrap();
        assert!(page.elements.as_ref().unwrap().is_empty());
        assert_eq!((page.total, page.next_offset), (total, next_offset));
        assert_eq!(
            serde_json::to_value(page).unwrap(),
            serde_json::from_str::<Value>(body).unwrap()
        );
    }
}

#[test]
fn merchant_order_search_keeps_null_rows_distinct_from_an_empty_array() {
    for (body, total) in [
        (r#"{"elements":null}"#, None),
        (r#"{"elements":null,"total":0}"#, Some(0)),
        (r#"{"elements":null,"total":7,"next_offset":7}"#, Some(7)),
    ] {
        let page: merchant_order::MerchantOrderSearchResultsPage =
            serde_json::from_str(body).unwrap();
        assert!(page.elements.is_none());
        assert_eq!(page.total, total);
        assert_eq!(json!(page), serde_json::from_str::<Value>(body).unwrap());
    }
}

#[test]
fn merchant_order_search_rejects_invalid_or_ambiguous_pages() {
    use merchant_order::MerchantOrderSearchResultsPage;
    // Decode raw JSON so duplicate fields reach the SDK.
    for body in [
        r#"{}"#,
        r#"{"id":7}"#,
        r#"{"total":0}"#,
        r#"{"elements":null,"elements":[]}"#,
        r#"{"elements":null,"total":null}"#,
        r#"{"elements":{}}"#,
        r#"{"elements":[{}]}"#,
        r#"{"elements":[],"total":null}"#,
        r#"{"elements":[],"total":"0"}"#,
        r#"{"elements":[],"total":-1}"#,
        r#"{"elements":[],"next_offset":null}"#,
        r#"{"elements":[],"next_offset":0.5}"#,
        r#"{"elements":[],"next_offset":"0"}"#,
        r#"{"elements":[{"id":7}],"elements":[]}"#,
        r#"{"elements":[],"total":1,"total":0}"#,
        r#"{"elements":[],"next_offset":0,"next_offset":0}"#,
        r#"{"elements":[{"id":7,"id":8}]}"#,
        r#"{"elements":[{"id":7,"is_test":false,"is_test":true}]}"#,
    ] {
        rejects::<MerchantOrderSearchResultsPage>(body);
    }
}

#[test]
fn merchant_order_search_requires_named_page_row_and_payment_fields() {
    let row = positional(24, &[(0, json!(7)), (23, json!(true))]);
    let payment = positional(13, &[(1, json!(11)), (6, json!("approved"))]);
    let cases = [
        json!([[], 0, 0]),
        json!({"elements":[row]}),
        json!({"elements":[{"id":7,"collector":[81,null]}]}),
        json!({"elements":[{"id":7,"payments":[payment]}]}),
    ];
    let accepted = cases.map(|body| {
        serde_json::from_str::<merchant_order::MerchantOrderSearchResultsPage>(&body.to_string())
            .is_ok()
    });
    assert_eq!(accepted, [false; 4]);
}

#[test]
fn response_placeholders_are_not_write_inputs() {
    for raw in [
        r#"{"items":[{"id":""}]}"#,
        r#"{"payer":{"phone":{"number":0}}}"#,
        r#"{"payer":{"address":{"street_number":5}}}"#,
        r#"{"payment_methods":{"excluded_payment_methods":[{"id":""}]}}"#,
        r#"{"payment_methods":{"excluded_payment_types":[{"id":""}]}}"#,
        r#"{"payment_methods":{"installments":""}}"#,
        r#"{"payment_methods":{"default_installments":""}}"#,
        r#"{"shipments":{"receiver_address":{"street_number":4}}}"#,
        r#"{"processing_modes":""}"#,
    ] {
        rejects::<preference::Create>(raw);
        rejects::<preference::Update>(raw);
    }
    for raw in [r#"{"sponsor_id":""}"#, r#"{"differential_pricing_id":""}"#] {
        rejects::<payment::Create>(raw);
        rejects::<payment::Update>(raw);
    }
    rejects::<merchant_order::Update>(r#"{"shipments":[{"service_id":12}]}"#);
}

#[test]
fn malformed_fields_never_turn_into_missing_values_or_valid_amounts() {
    for raw in [r#"{"id":""}"#, r#"{"id":null}"#, r#"{"id":1.5}"#, "{}"] {
        rejects::<preference::PreferenceResponse>(raw);
        rejects::<payment::PaymentResponse>(raw);
        rejects::<merchant_order::MerchantOrderResponse>(raw);
    }
    for raw in [
        r#"{"id":1,"client_id":1.25}"#,
        r#"{"id":1,"client_id":-1}"#,
        r#"{"id":1,"client_id":{"$serde_json::private::Number":"7"}}"#,
        r#"{"id":1,"items":[{"id":" "}]}"#,
        r#"{"id":1,"items":[{"id":"","id":"replacement"}]}"#,
        r#"{"id":1,"items":[{"unit_price":""}]}"#,
        r#"{"id":1,"items":[{"unit_price":{"$serde_json::private::Number":"7"}}]}"#,
        r#"{"id":1,"items":[[]]}"#,
        r#"{"id":1,"payer":{"phone":{"number":true}}}"#,
        r#"{"id":1,"payment_methods":{"installments":"invalid"}}"#,
        r#"{"id":1,"payment_methods":{"excluded_payment_types":[{"id":false}]}}"#,
        r#"{"id":1,"shipments":{"cost":-1}}"#,
    ] {
        rejects::<preference::PreferenceResponse>(raw);
    }
    rejects::<preference::Elements>(r#"{"processing_modes":"bad"}"#);
    rejects::<preference::Elements>(r#"{"concept_id":" "}"#);
    for raw in [
        r#"{"id":1,"sponsor_id":false}"#,
        r#"{"id":1,"differential_pricing_id":" "}"#,
        r#"{"id":1,"transaction_amount":""}"#,
    ] {
        rejects::<payment::PaymentResponse>(raw);
        rejects::<payment::PaymentSearchResult>(raw);
    }
    rejects::<merchant_order::MerchantOrderResponse>(
        r#"{"id":1,"cancelled":false,"canceled":true}"#,
    );
    rejects::<merchant_order::MerchantOrderShipment>(r#"{"service_id":[]}"#);
    rejects::<merchant_order::MerchantOrderReceiverAddress>(r#"{"longitude":{}}"#);
    rejects::<merchant_order::MerchantOrderReceiverAddressCity>(r#"{"id":false}"#);
}

#[tokio::test]
async fn malformed_creation_receipt_still_requires_reconciliation() {
    let list = positional(40, &[(0, json!("pref-1")), (1, json!(false))]).to_string();
    for receipt in [
        r#"{"id":"pref-1","items":[{"id":"","unit_price":"bad"}]}"#,
        &list,
    ] {
        let (client, rx) = common::mock(201, receipt);
        let error = client
            .preference()
            .create(&preference::Create::default(), &"intent".parse().unwrap())
            .await
            .unwrap_err();
        assert!(matches!(
            error,
            Error::Request {
                kind: Failure::Decode,
                indeterminate: true,
                status: Some(201),
                ..
            }
        ));
        let req = rx.await.unwrap();
        assert_eq!(req.method, "POST");
        assert_eq!(req.headers["x-idempotency-key"], "intent");
    }
}

#[tokio::test]
async fn preference_update_with_an_object_instead_of_a_total_is_indeterminate() {
    // The published PUT example uses {} even for a monetary field. Do not
    // discard a supplied total or silently treat it as zero.
    let (client, rx) = common::mock(200, r#"{"id":"pref-1","total_amount":{}}"#);
    let update = preference::Update {
        external_reference: cobrizo::Field::Value("demo-1".into()),
        ..Default::default()
    };
    let error = client
        .preference()
        .update(
            &"pref-1".parse().unwrap(),
            &update,
            &"update-intent".parse().unwrap(),
        )
        .await
        .unwrap_err();
    assert!(matches!(
        error,
        Error::Request {
            kind: Failure::Decode,
            indeterminate: true,
            status: Some(200),
            ..
        }
    ));
    let sent = rx.await.unwrap();
    assert_eq!(sent.method, "PUT");
    assert_eq!(sent.target, "/checkout/preferences/pref-1");
    assert_eq!(sent.body, r#"{"external_reference":"demo-1"}"#);
}

#[test]
fn preference_single_result_requires_consistent_page_counts() {
    for (metadata, unique) in [
        (r#""total":1,"next_offset":1"#, true),
        (r#""paging":{"total":1,"limit":30,"offset":0}"#, true),
        (r#""total":1,"paging":{"total":1}"#, true),
        (r#""total":1,"paging":{"total":2}"#, false),
        (r#""total":2,"paging":{"total":1}"#, false),
        (r#""total":1,"paging":{}"#, false),
        (r#""paging":{"total":1,"limit":0}"#, false),
        (r#""paging":{"total":1,"offset":1}"#, false),
        (r#""next_offset":1"#, false),
        (r#""total":0"#, false),
    ] {
        let body = format!(r#"{{{metadata},"elements":[{{"id":"pref-1","live_mode":true}}]}}"#);
        let page: preference::PreferenceSearchResponse = serde_json::from_str(&body).unwrap();
        assert_eq!(
            page.single_result().and_then(|hit| hit.live_mode),
            unique.then_some(true),
            "{metadata}"
        );
        assert_eq!(
            serde_json::to_value(page).unwrap(),
            serde_json::from_str::<Value>(&body).unwrap()
        );
    }
    for body in [
        r#"{"total":1}"#,
        r#"{"total":1,"elements":[]}"#,
        r#"{"total":1,"elements":[{},{}]}"#,
    ] {
        let page: preference::PreferenceSearchResponse = serde_json::from_str(body).unwrap();
        assert!(page.single_result().is_none());
    }
}

#[test]
fn preference_search_rejects_ambiguous_wire_metadata() {
    // Parse the text directly. A map would lose duplicate keys.
    for body in [
        r#"{"paging":[1,2,0]}"#,
        r#"{"paging":null}"#,
        r#"{"total":null,"paging":{"total":1}}"#,
        r#"{"total":1,"total":2}"#,
        r#"{"paging":{"total":"1"}}"#,
        r#"{"paging":{"total":1,"offset":null}}"#,
        r#"{"paging":{"total":1,"limit":-1}}"#,
        r#"{"paging":{"total":1,"total":1}}"#,
        r#"{"paging":{"total":1},"paging":{"total":2}}"#,
        r#"{"elements":[],"elements":[{}]}"#,
        r#"{"elements":[{"live_mode":true,"live_mode":false}]}"#,
        r#"{"elements":[{"live_mode":"false"}]}"#,
    ] {
        rejects::<preference::PreferenceSearchResponse>(body);
    }
}

#[test]
fn preference_page_and_row_must_be_objects() {
    // Positional arrays can otherwise deserialize into named Serde structs.
    let page = r#"[[{"id":"pref-1","live_mode":false}],1,1,{"total":1}]"#;
    let row = r#"{"total":1,"elements":[["pref-1",81,42,null,null,null,null,null,null,"case-7",null,null,null,false,null,null,null,null,null,null,null,null,"MLA",null,null]]}"#;
    let decoded = [page, row]
        .map(|s| serde_json::from_str::<preference::PreferenceSearchResponse>(s).is_ok());
    assert_eq!(decoded, [false, false]);
}

#[test]
fn a_duplicate_card_token_mode_cannot_hide_a_live_signal() {
    rejects::<cobrizo::card_token::CardTokenResponse>(
        r#"{"id":"token-1","live_mode":true,"live_mode":false}"#,
    );
}

#[tokio::test]
async fn preference_mode_comes_from_the_result_even_when_the_envelope_disagrees() {
    for (flag, expected) in [
        (r#","live_mode":true"#, Some(true)),
        (r#","live_mode":false"#, Some(false)),
        (r#","live_mode":null"#, None),
        ("", None),
    ] {
        let body = format!(
            r#"{{"total":1,"live_mode":{},"elements":[{{"id":"pref-1","client_id":9007199254740993{flag}}}]}}"#,
            expected != Some(true)
        );
        let (client, rx) = common::mock(200, &body);
        let page = client
            .preference()
            .search(&preference::Search {
                site_id: Some("MLA".into()),
                limit: Some(1),
                ..Default::default()
            })
            .await
            .unwrap();
        let hit = page.single_result().unwrap();
        assert_eq!(hit.client_id.as_deref(), Some("9007199254740993"));
        assert_eq!(hit.live_mode, expected);
        read(
            rx.await.unwrap(),
            "/checkout/preferences/search?limit=1&offset=0&site_id=MLA",
        );
    }
}

// Full-length sequences used to satisfy derived struct decoders. A value at
// an index is not evidence of a named field, even when its type is correct.
fn positional(len: usize, slots: &[(usize, Value)]) -> Value {
    let mut values = vec![Value::Null; len];
    for (index, value) in slots {
        values[*index] = value.clone();
    }
    Value::Array(values)
}

#[test]
fn positional_booleans_cannot_establish_checkout_mode() {
    use cobrizo::{card_token::CardTokenResponse, order};

    fn accepts<T: DeserializeOwned>(len: usize, flag_index: usize) -> bool {
        let list = positional(len, &[(0, json!("resource")), (flag_index, json!(false))]);
        serde_json::from_str::<T>(&list.to_string()).is_ok()
    }

    assert_eq!(
        [
            accepts::<CardTokenResponse>(16, 12),
            accepts::<preference::PreferenceResponse>(40, 1),
            accepts::<payment::PaymentResponse>(68, 17),
            accepts::<payment::PaymentSearchResult>(67, 14),
            accepts::<order::OrderResponse>(32, 1),
            accepts::<order::PaymentResponse>(24, 1),
        ],
        [false; 6]
    );
}

#[test]
fn positional_pages_cannot_report_one_payment_or_recovered_order() {
    use cobrizo::order::OrderSearchResponse;
    rejects::<payment::PaymentSearch>(r#"[{"total":1},[{"id":52,"live_mode":false}]]"#);
    rejects::<payment::PaymentSearch>(
        r#"{"paging":[1,2,0],"results":[{"id":52,"live_mode":false}]}"#,
    );
    rejects::<OrderSearchResponse>(r#"[[{"id":"order-1"}],{"total":"1"}]"#);
    rejects::<OrderSearchResponse>(r#"{"paging":["1","1","0","30"],"data":[{"id":"order-1"}]}"#);
}

#[test]
fn positional_order_details_cannot_supply_checkout_evidence() {
    use cobrizo::order::OrderResponse;
    let item = positional(
        14,
        &[(1, json!("ARS")), (3, json!("1250.50")), (4, json!(2))],
    );
    let method = positional(
        19,
        &[(0, json!("visa")), (2, json!("credit_card")), (4, json!(1))],
    );
    let shipment = positional(11, &[(2, json!("0.00"))]);
    let config = positional(8, &[(6, json!({"external_pos_id":"POS3"}))]);
    let cases = [
        json!({"integration_data":[null,81,null,null,null]}),
        json!({"transactions":[[{"live_mode":false}],null,null,null]}),
        json!({"transactions":{"payments":[{"payment_method":method}]}}),
        json!({"items":[item]}),
        json!({"discounts":[[]]}),
        json!({"shipment":shipment}),
        json!({"config":config}),
        json!({"config":{"qr":["POS3","dynamic"]}}),
    ];
    let accepted = cases.map(|mut receipt| {
        receipt["id"] = json!("order-1");
        serde_json::from_str::<OrderResponse>(&receipt.to_string()).is_ok()
    });
    assert_eq!(accepted, [false; 8]);
}

#[test]
fn order_items_retain_the_same_object_shape_in_requests() {
    use cobrizo::order::Create;
    let body = json!({"items":[{"currency_id":"ARS","quantity":2,"type":"service","unit_price":"1250.50"}]});
    let request: Create = serde_json::from_str(&body.to_string()).unwrap();
    assert_eq!(serde_json::to_value(request).unwrap(), body);
    let item = positional(
        14,
        &[
            (1, json!("ARS")),
            (3, json!("1250.50")),
            (4, json!(2)),
            (7, json!("service")),
        ],
    );
    rejects::<Create>(&json!({"items":[item]}).to_string());
}

#[tokio::test]
async fn preference_search_preserves_filters_across_pages_and_never_confuses_a_row_with_a_unique_match()
 {
    let mut query = preference::Search {
        external_reference: Some("cart_1".into()),
        site_id: Some("MLA".into()),
        limit: Some(1),
        ..Default::default()
    };
    for (offset, expected_id, response) in [
        (
            0,
            Some("pref-a"),
            r#"{"elements":[{"id":"pref-a","live_mode":false}],"next_offset":1,"total":2}"#,
        ),
        (
            1,
            Some("pref-b"),
            r#"{"elements":[{"id":"pref-b","live_mode":true}],"next_offset":2,"total":2}"#,
        ),
        (2, None, r#"{"elements":[],"total":2}"#),
    ] {
        let (client, req) = common::mock(200, response);
        let page = client.preference().search(&query).await.unwrap();
        read(
            req.await.unwrap(),
            &format!(
                "/checkout/preferences/search?external_reference=cart_1&limit=1&offset={offset}&site_id=MLA"
            ),
        );
        assert!(page.single_result().is_none());
        let rows = page.elements.as_deref().unwrap();
        assert_eq!(
            rows.first()
                .and_then(|row| row.id.as_ref())
                .map(cobrizo::Id::as_str),
            expected_id
        );
        if let Some(row) = rows.first() {
            assert_eq!(row.live_mode, Some(offset == 1));
        }
        query.offset = page.next_offset;
    }
}

#[test]
fn merchant_order_environment_flags_are_independent_and_typed() {
    use merchant_order::{MerchantOrderResponse, MerchantOrderSearchResultsPage};
    let data = json!({"id":"7","live_mode":false,"is_test":true,"payments":[
        {"id":1,"live_mode":true,"is_test":false},{"id":2}
    ]});
    let row: MerchantOrderResponse = serde_json::from_value(data.clone()).unwrap();
    assert_eq!(row.live_mode, Some(false));
    assert_eq!(row.is_test, Some(true));
    let payments = row.payments.as_ref().unwrap();
    assert_eq!(
        (payments[0].live_mode, payments[0].is_test),
        (Some(true), Some(false))
    );
    assert_eq!((payments[1].live_mode, payments[1].is_test), (None, None));
    assert_eq!(serde_json::to_value(row).unwrap(), data);
    for raw in [
        r#"{"id":7,"live_mode":null}"#,
        r#"{"id":7,"live_mode":true,"live_mode":false}"#,
        r#"{"id":7,"payments":[{"is_test":"true"}]}"#,
        r#"{"id":7,"payments":[{"live_mode":1}]}"#,
        r#"{"id":7,"payments":[{"live_mode":false,"live_mode":true}]}"#,
        r#"{"id":7,"payments":[{"is_test":false,"is_test":true}]}"#,
    ] {
        rejects::<MerchantOrderResponse>(raw);
        rejects::<MerchantOrderSearchResultsPage>(&format!(r#"{{"elements":[{raw}]}}"#));
    }
}
