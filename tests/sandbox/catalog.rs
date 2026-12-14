//! Read-only Argentine catalog check. The only external entry point is ignored.
//! A quote for a synthetic amount cannot verify application identity or payment approval.
#[path = "../../examples/support/catalog.rs"]
mod selection;

use super::{common, is_argentine_test_user, required, sequence};
use cobrizo::{
    Client, Id,
    installments::{Query, Quote},
};

const CONTEXT: &str = "confirmed-dedicated-mla-catalog-test";
const METHOD: &str = "visa";
const AMOUNT: &str = "1000.00";
const CENTS: u64 = 100_000;

fn check_context(ci: bool, context: &str) -> Result<(), &'static str> {
    if ci || context != CONTEXT {
        return Err("catalog readback disabled");
    }
    Ok(())
}

fn seller_id(value: &str) -> Result<Id, &'static str> {
    if !(1..=20).contains(&value.len())
        || value.starts_with('0')
        || !value.bytes().all(|b| b.is_ascii_digit())
    {
        return Err("invalid test seller identifier");
    }
    value.parse().map_err(|_| "invalid test seller identifier")
}

// Check a one-payment baseline for the requested price. Financed totals can
// differ. Preserve the provider's rounding instead of multiplying installments.
fn matching_quotes(quotes: &[Quote]) -> bool {
    let mut baseline = false;
    for quote in quotes {
        if quote.payment_method_id.as_str() != METHOD
            || quote
                .payment_type_id
                .as_deref()
                .is_some_and(|kind| kind != "credit_card")
            || quote.payer_costs.is_empty()
        {
            return false;
        }
        for cost in &quote.payer_costs {
            let (Some(total), Some(each)) = (
                cost.total_amount.to_minor_units(2),
                cost.installment_amount.to_minor_units(2),
            ) else {
                return false;
            };
            if cost.installments == 0 || each == 0 || each > total {
                return false;
            }
            if cost.installments == 1 {
                if total != each {
                    return false;
                }
                baseline |= total == CENTS;
            }
        }
    }
    baseline
}

// Only fixed messages enter the test runner, even on a provider failure.
async fn readback(client: &Client, seller: &Id) -> Result<(), &'static str> {
    let user = client
        .user()
        .get()
        .await
        .map_err(|_| "seller lookup failed")?;
    if &user.id != seller
        || user.country_id.as_deref() != Some("AR")
        || !is_argentine_test_user(&user)
    {
        return Err("unexpected Argentine test seller");
    }
    let documents = client
        .identification_type()
        .list()
        .await
        .map_err(|_| "identification type lookup failed")?;
    if !documents.iter().any(|doc| doc.id.as_str() == "DNI") {
        return Err("missing DNI identification type");
    }

    let methods = client
        .payment_method()
        .get()
        .await
        .map_err(|_| "payment method lookup failed")?;
    let method = selection::active_credit_id(&methods, METHOD)?;
    let query = Query::new(
        method,
        AMOUNT.parse().map_err(|_| "invalid fixture amount")?,
    );
    let quotes = client
        .installments()
        .get(&query)
        .await
        .map_err(|_| "installment lookup failed")?;
    if !matching_quotes(&quotes) {
        return Err("unexpected installment quote");
    }
    Ok(())
}

#[tokio::test]
#[ignore = "requires independent confirmation of an Argentine test application and seller"]
async fn isolated_catalog_readback() -> Result<(), &'static str> {
    check_context(
        std::env::var_os("CI").is_some(),
        &required("COBRIZO_TEST_CONTEXT")?,
    )?;
    let seller = seller_id(&required("COBRIZO_TEST_SELLER")?)?;
    let client = Client::new(&required("COBRIZO_TEST_ACCESS_TOKEN")?)
        .map_err(|_| "test client initialization failed")?;
    readback(&client, &seller).await
}

const USER: &str = r#"{"id":42,"site_id":"MLA","country_id":"AR","tags":["test_user"]}"#;
const DOCUMENTS: &str = r#"[{"id":"DNI"}]"#;
const METHODS: &str = r#"[{"id":"visa","status":"active","payment_type_id":"credit_card"}]"#;
const QUOTES: &str = r#"[{"payment_method_id":"visa","payment_type_id":"credit_card","payer_costs":[
    {"installments":1,"total_amount":1000,"installment_amount":1000.00},
    {"installments":3,"total_amount":1100,"installment_amount":366.67}
]}]"#;

async fn simulate(replies: &[&str]) -> Result<(), &'static str> {
    let (client, listener) = common::listener();
    let responses = replies
        .iter()
        .map(|body| (200, (*body).to_owned()))
        .collect();
    let server = tokio::spawn(sequence::serve(listener, responses));
    let result = readback(&client, &seller_id("42")?).await;
    let requests = server.await.expect("local catalog server");
    let paths = [
        "/users/me",
        "/v1/identification_types",
        "/v1/payment_methods",
        "/v1/payment_methods/installments?payment_method_id=visa&amount=1000.00",
    ];
    assert_eq!(requests.len(), replies.len());
    for (request, target) in requests.iter().zip(paths) {
        assert_eq!(request.method, "GET");
        assert_eq!(request.target, target);
        assert!(request.body.is_empty());
        assert!(!request.headers.contains_key("x-idempotency-key"));
        assert_eq!(request.headers["authorization"], "Bearer fixture");
    }
    result
}

#[test]
fn private_configuration_requires_exact_context_and_numeric_seller() {
    assert!(check_context(false, CONTEXT).is_ok());
    assert!(check_context(true, CONTEXT).is_err());
    for value in [
        "",
        "confirmed-dedicated-mla-checkout-test",
        "catalog",
        "test",
    ] {
        assert!(check_context(false, value).is_err());
    }
    for value in ["", "0", "01", "-1", "42 ", "4/2", "123456789012345678901"] {
        assert!(seller_id(value).is_err());
    }
}

#[tokio::test]
async fn four_reads_quote_an_exact_amount_without_card_or_issuer_data() {
    assert_eq!(simulate(&[USER, DOCUMENTS, METHODS, QUOTES]).await, Ok(()));
}

#[tokio::test]
async fn seller_mismatch_stops_before_catalogs() {
    use serde_json::{Value, json};
    for (field, value) in [
        ("id", json!(43)),
        ("site_id", json!("MLU")),
        ("country_id", Value::Null),
        ("country_id", json!("UY")),
        ("contry_id", json!("UY")),
        ("tags", json!(["unverified"])),
    ] {
        let mut user: Value = serde_json::from_str(USER).expect("synthetic seller");
        user[field] = value;
        assert_eq!(
            simulate(&[&user.to_string()]).await,
            Err("unexpected Argentine test seller")
        );
    }
}

#[tokio::test]
async fn absent_documents_and_inactive_or_conflicting_methods_stop_before_quote() {
    assert_eq!(
        simulate(&[USER, r#"[{"id":"CUIT"}]"#]).await,
        Err("missing DNI identification type")
    );
    assert_eq!(
        simulate(&[USER, DOCUMENTS, "[]"]).await,
        Err("missing payment method")
    );
    use serde_json::json;
    let active = json!({"id":"visa","status":"active","payment_type_id":"credit_card"});
    for (other, reason) in [
        (
            json!({"id":"visa","status":"inactive","payment_type_id":"credit_card"}),
            "payment status absent or inactive",
        ),
        (
            json!({"id":"visa","status":"active","payment_type_id":"debit_card"}),
            "payment type absent or different from credit card",
        ),
        (
            json!({"id":"visa","status":"active"}),
            "payment type absent or different from credit card",
        ),
        (json!({"id":"visa"}), "payment status absent or inactive"),
    ] {
        for methods in [
            json!([other]),
            json!([active, other]),
            json!([other, active]),
        ] {
            assert_eq!(
                simulate(&[USER, DOCUMENTS, &methods.to_string()]).await,
                Err(reason)
            );
        }
    }
}

#[tokio::test]
async fn equivalent_rows_allow_one_method_only_quote_in_either_order() {
    use serde_json::json;
    let a = json!({"id":"visa","name":"A","payment_type_id":"credit_card","status":"active"});
    let b = json!({"id":"visa","name":"B","payment_type_id":"credit_card","status":"active"});
    for methods in [json!([a, b]), json!([b, a])] {
        assert_eq!(
            simulate(&[USER, DOCUMENTS, &methods.to_string(), QUOTES]).await,
            Ok(())
        );
    }
}

#[tokio::test]
async fn rejects_unrelated_empty_and_inconsistent_quotes() {
    for quotes in [
        "[]".to_owned(),
        r#"[{"payment_method_id":"visa","payer_costs":[]}]"#.to_owned(),
        QUOTES.replace("visa", "master"),
        QUOTES.replace("credit_card", "debit_card"),
        QUOTES.replace("1000", "1100"),
        QUOTES.replace("1000.00", "999.00"),
        QUOTES.replace("366.67", "0"),
        QUOTES.replace("366.67", "366.671"),
        QUOTES.replace("\"installments\":3", "\"installments\":0"),
    ] {
        assert_eq!(
            simulate(&[USER, DOCUMENTS, METHODS, &quotes]).await,
            Err("unexpected installment quote")
        );
    }
}

#[tokio::test]
async fn failures_report_only_the_stage() {
    let (client, request) = common::mock(403, r#"{"message":"private fixture"}"#);
    let seller = seller_id("42").expect("synthetic seller");
    assert_eq!(
        readback(&client, &seller).await,
        Err("seller lookup failed")
    );
    let request = request.await.expect("local catalog request");
    assert_eq!(request.method, "GET");
    assert_eq!(request.target, "/users/me");
    assert_eq!(
        simulate(&[USER, DOCUMENTS, METHODS, r#"{"message":"private fixture"}"#]).await,
        Err("installment lookup failed")
    );
}
