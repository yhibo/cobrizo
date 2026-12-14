mod common;

use cobrizo::payment_method::PaymentMethodResponse;

#[tokio::test]
async fn catalog_accepts_the_argentine_reference_shape() {
    let (client, request) = common::mock(
        200,
        r#"[{
            "id":"fixture", "payment_type_id":"credit_card", "status":"active",
            "settings":{
                "card_number":{"length":16,"validation":"standard"},
                "security_code":{"mode":"mandatory","length":3,"card_location":"back"}
            },
            "financial_institutions":{"id":0,"description":"Example"},
            "processing_modes":"aggregator",
            "min_allowed_amount":0.50, "additional_info_needed":[]
        }]"#,
    );
    let catalog = client.payment_method().get().await.unwrap();
    let request = request.await.unwrap();
    assert_eq!(request.method, "GET");
    assert_eq!(request.target, "/v1/payment_methods");
    assert_eq!(request.headers["authorization"], "Bearer fixture");
    assert!(request.body.is_empty());

    let [method] = catalog.as_slice() else {
        panic!("expected one method");
    };
    let [settings] = method.settings.as_deref().unwrap() else {
        panic!("expected one settings object");
    };
    assert_eq!(settings.card_number.as_ref().unwrap().length, Some(16));
    assert_eq!(settings.security_code.as_ref().unwrap().length, Some(3));
    let [institution] = method.financial_institutions.as_deref().unwrap() else {
        panic!("expected one institution");
    };
    assert_eq!(institution.id.as_ref().unwrap().as_str(), "0");
    assert_eq!(method.processing_modes.as_ref().unwrap(), &["aggregator"]);
    assert_eq!(method.min_allowed_amount.as_ref().unwrap().as_str(), "0.50");
    let encoded = serde_json::to_string(method).unwrap();
    for field in ["settings", "financial_institutions", "processing_modes"] {
        assert!(encoded.contains(&format!(r#""{field}":["#)), "{field}");
    }
}

#[test]
fn catalog_preserves_array_order_and_institution_ids() {
    let method: PaymentMethodResponse = serde_json::from_str(
        r#"{
            "id":"fixture",
            "settings":[{"card_number":{"length":15}},{"card_number":{"length":16}}],
            "financial_institutions":[{"id":"007"},{"id":9007199254740993}],
            "processing_modes":["gateway","aggregator"]
        }"#,
    )
    .unwrap();
    let settings = method.settings.unwrap();
    assert_eq!(settings.len(), 2);
    assert_eq!(settings[0].card_number.as_ref().unwrap().length, Some(15));
    assert_eq!(settings[1].card_number.as_ref().unwrap().length, Some(16));
    let institutions = method.financial_institutions.unwrap();
    assert_eq!(institutions.len(), 2);
    assert_eq!(institutions[0].id.as_ref().unwrap().as_str(), "007");
    assert_eq!(
        institutions[1].id.as_ref().unwrap().as_str(),
        "9007199254740993"
    );
    assert_eq!(method.processing_modes.unwrap(), ["gateway", "aggregator"]);
}

#[test]
fn catalog_distinguishes_empty_arrays_from_absent_or_null_fields() {
    for input in [
        r#"{"id":"fixture"}"#,
        r#"{"id":"fixture","settings":null,"financial_institutions":null,"processing_modes":null}"#,
    ] {
        let method: PaymentMethodResponse = serde_json::from_str(input).unwrap();
        assert!(method.settings.is_none());
        assert!(method.financial_institutions.is_none());
        assert!(method.processing_modes.is_none());
    }
    let method: PaymentMethodResponse = serde_json::from_str(
        r#"{"id":"fixture","settings":[],"financial_institutions":[],"processing_modes":[]}"#,
    )
    .unwrap();
    assert!(method.settings.unwrap().is_empty());
    assert!(method.financial_institutions.unwrap().is_empty());
    assert!(method.processing_modes.unwrap().is_empty());
}

#[test]
fn catalog_rejects_wrong_types_without_discarding_invalid_entries() {
    for field in [
        r#""settings":"unexpected""#,
        r#""settings":[[]]"#,
        r#""settings":[{},null]"#,
        r#""settings":{"card_number":{"length":false}}"#,
        r#""financial_institutions":7"#,
        r#""financial_institutions":[{"id":7},{"id":false}]"#,
        r#""financial_institutions":[["7","Example"]]"#,
        r#""financial_institutions":{"id":{"$serde_json::private::Number":"7"}}"#,
        r#""processing_modes":{}"#,
        r#""processing_modes":["gateway",1]"#,
        r#""additional_info_needed":"issuer_id""#,
    ] {
        let input = format!(r#"{{"id":"fixture",{field}}}"#);
        assert!(
            serde_json::from_str::<PaymentMethodResponse>(&input).is_err(),
            "{field}"
        );
    }
}

#[test]
fn catalog_decodes_both_documented_card_length_shapes() {
    for settings in [
        r#"{"card_number":{"length":"16","future":1}}"#,
        r#"[{"card_number":{"length":"16"}}]"#,
        r#"[{"card_number":{"length":16}}]"#,
    ] {
        let body = format!(r#"{{"id":"fixture","settings":{settings}}}"#);
        let method = serde_json::from_str::<PaymentMethodResponse>(&body).unwrap();
        let card = method.settings.as_ref().unwrap()[0]
            .card_number
            .as_ref()
            .unwrap();
        assert_eq!(card.length, Some(16));
        assert_eq!(serde_json::to_value(card).unwrap()["length"], 16);
    }

    let card: cobrizo::payment_method::PaymentMethodSettingsCardNumber =
        serde_json::from_str(r#"{"length":null}"#).unwrap();
    assert_eq!(card.length, None);
}

#[test]
fn catalog_rejects_non_decimal_and_out_of_range_card_lengths() {
    for invalid in [
        r#""""#,
        r#""+16""#,
        r#"" 16""#,
        r#""16.0""#,
        r#""1e1""#,
        r#""１６""#,
        r#""18446744073709551616""#,
        "18446744073709551616",
        "-1",
        "16.0",
        "false",
        "[]",
        "{}",
    ] {
        let body =
            format!(r#"{{"id":"fixture","settings":{{"card_number":{{"length":{invalid}}}}}}}"#);
        assert!(
            serde_json::from_str::<PaymentMethodResponse>(&body).is_err(),
            "{invalid}"
        );
    }
}

#[test]
fn catalog_requires_named_card_and_issuer_fields() {
    for invalid in [
        r#"{"card_number":[16,"standard"]}"#,
        r#"{"security_code":["mandatory",3,"back"]}"#,
        r#"{"bin":["pattern",null,null]}"#,
        r#"{"card_number":{"length":16,"length":"16"}}"#,
        r#"{"security_code":{"length":"3"}}"#,
    ] {
        let body = format!(r#"{{"id":"fixture","settings":{invalid}}}"#);
        assert!(
            serde_json::from_str::<PaymentMethodResponse>(&body).is_err(),
            "{invalid}"
        );
    }
}
