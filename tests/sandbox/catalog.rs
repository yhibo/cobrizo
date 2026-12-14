//! Read-only Argentine catalog check. Both external entry points are ignored.
//! A quote for a synthetic amount cannot verify application identity or payment approval.
#[path = "../../examples/support/catalog.rs"]
mod selection;

use super::{common, is_argentine_test_user, required, sequence};
use cobrizo::{
    Client, Id, NumberAmount,
    installments::{Query, Quote},
    payment_method::PaymentMethodResponse,
};

#[derive(Clone, Copy)]
enum Scope {
    UniformCatalog,
    CreditOffer,
}

impl Scope {
    fn context(self) -> &'static str {
        match self {
            Self::UniformCatalog => "confirmed-dedicated-mla-catalog-test",
            Self::CreditOffer => "confirmed-dedicated-mla-credit-offer",
        }
    }
}

const METHOD: &str = "visa";
const AMOUNT: &str = "1000.00";
const CENTS: u64 = 100_000;

fn check_context(ci: bool, context: &str, scope: Scope) -> Result<(), &'static str> {
    if ci || context != scope.context() {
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

// The API accepts a method ID, not a payment type. In a mixed catalog,
// require evidence for the complete combination on one row before a read.
// No issuer, settings or price is selected from a duplicate method record.
fn in_range(min: Option<&NumberAmount>, max: Option<&NumberAmount>) -> bool {
    min.is_none_or(|amount| amount.to_minor_units(2).is_some_and(|n| n <= CENTS))
        && max.is_none_or(|amount| amount.to_minor_units(2).is_some_and(|n| n >= CENTS))
}

fn check_credit_candidate(methods: &[PaymentMethodResponse]) -> Result<(), &'static str> {
    let mut credit = methods
        .iter()
        .filter(|m| {
            m.id.as_str() == METHOD
                && m.status.as_deref() == Some("active")
                && m.payment_type_id.as_deref() == Some("credit_card")
        })
        .peekable();
    if credit.peek().is_none() {
        return Err("no active Visa credit entry");
    }
    if !credit.any(|m| in_range(m.min_allowed_amount.as_ref(), m.max_allowed_amount.as_ref())) {
        return Err("credit entry outside fixture range");
    }
    Ok(())
}

// Check a one-payment baseline for the requested price. Financed totals can
// differ. Preserve the provider's rounding instead of multiplying installments.
fn check_quotes(quotes: &[Quote], scope: Scope) -> Result<(), &'static str> {
    if quotes.is_empty() {
        return Err("empty quote list");
    }
    let offer = matches!(scope, Scope::CreditOffer);
    let mut has_credit = false;
    let mut has_credit_plans = false;
    let mut matched = false;
    let mut has_baseline = false;
    let mut has_multiple = false;
    let mut eligible_multiple = false;
    for quote in quotes {
        if quote.payment_method_id.as_str() != METHOD {
            return Err("different quote method");
        }
        match quote.payment_type_id.as_deref() {
            Some("credit_card") => has_credit = true,
            // A method-only query can return multiple payment types. An
            // unrelated row supplies no evidence for a credit offer.
            _ if offer => continue,
            Some(_) => return Err("different quote type"),
            None => return Err("missing quote type"),
        }
        if quote.payer_costs.is_empty() {
            if offer {
                continue;
            }
            return Err("empty quote plans");
        }
        has_credit_plans = true;
        // A one-payment plan from one issuer cannot establish the baseline for another.
        let mut baseline = false;
        let mut financed = false;
        for cost in &quote.payer_costs {
            let (Some(total), Some(each)) = (
                cost.total_amount.to_minor_units(2),
                cost.installment_amount.to_minor_units(2),
            ) else {
                return Err("quote amounts not representable in cents");
            };
            if cost.installments == 0 || each == 0 || each > total {
                return Err("inconsistent quote amounts or count");
            }
            let eligible = in_range(
                cost.min_allowed_amount.as_ref(),
                cost.max_allowed_amount.as_ref(),
            );
            if cost.installments == 1 {
                if total != each {
                    return Err("unequal single payment amounts");
                }
                baseline |= total == CENTS && eligible;
            } else {
                has_multiple = true;
                financed |= eligible;
            }
        }
        has_baseline |= baseline;
        eligible_multiple |= financed;
        matched |= baseline && (!offer || financed);
    }
    if matched {
        Ok(())
    } else if !has_credit {
        Err("no explicit Visa credit quote")
    } else if !has_credit_plans {
        Err("empty quote plans")
    } else if !has_baseline {
        Err("no eligible single payment at fixture price")
    } else if !has_multiple {
        Err("single payments only")
    } else if !eligible_multiple {
        Err("no multiple payment plan in range")
    } else {
        Err("required plans in separate quotes")
    }
}

// Only fixed messages enter the test runner, even on a provider failure.
async fn readback(client: &Client, seller: &Id, scope: Scope) -> Result<(), &'static str> {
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
    if matches!(scope, Scope::UniformCatalog) {
        selection::active_credit_id(&methods, METHOD)?;
    }
    check_credit_candidate(&methods)?;
    let method = METHOD.parse().map_err(|_| "invalid fixture method")?;
    let query = Query::new(
        method,
        AMOUNT.parse().map_err(|_| "invalid fixture amount")?,
    );
    let quotes = client
        .installments()
        .get(&query)
        .await
        .map_err(|_| "installment lookup failed")?;
    check_quotes(&quotes, scope)
}

#[tokio::test]
#[ignore = "requires independent confirmation of an Argentine test application and seller"]
async fn isolated_catalog_readback() -> Result<(), &'static str> {
    external(Scope::UniformCatalog).await
}

#[tokio::test]
#[ignore = "requires independent confirmation of an Argentine test application and seller"]
async fn isolated_credit_offer_readback() -> Result<(), &'static str> {
    external(Scope::CreditOffer).await
}

async fn external(scope: Scope) -> Result<(), &'static str> {
    check_context(
        std::env::var_os("CI").is_some(),
        &required("COBRIZO_TEST_CONTEXT")?,
        scope,
    )?;
    let seller = seller_id(&required("COBRIZO_TEST_SELLER")?)?;
    let client = Client::new(&required("COBRIZO_TEST_ACCESS_TOKEN")?)
        .map_err(|_| "test client initialization failed")?;
    readback(&client, &seller, scope).await
}

const USER: &str = r#"{"id":42,"site_id":"MLA","country_id":"AR","tags":["test_user"]}"#;
const DOCUMENTS: &str = r#"[{"id":"DNI"}]"#;
const METHODS: &str = r#"[{"id":"visa","status":"active","payment_type_id":"credit_card"}]"#;
const QUOTES: &str = r#"[{"payment_method_id":"visa","payment_type_id":"credit_card","payer_costs":[
    {"installments":1,"total_amount":1000,"installment_amount":1000.00},
    {"installments":3,"total_amount":1100,"installment_amount":366.67}
]}]"#;

async fn simulate(replies: &[&str]) -> Result<(), &'static str> {
    simulate_scope(replies, Scope::UniformCatalog).await
}

async fn simulate_scope(replies: &[&str], scope: Scope) -> Result<(), &'static str> {
    let (client, listener) = common::listener();
    let responses = replies
        .iter()
        .map(|body| (200, (*body).to_owned()))
        .collect();
    let server = tokio::spawn(sequence::serve(listener, responses));
    let result = readback(&client, &seller_id("42")?, scope).await;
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
    for scope in [Scope::UniformCatalog, Scope::CreditOffer] {
        assert!(check_context(false, scope.context(), scope).is_ok());
        assert!(check_context(true, scope.context(), scope).is_err());
        for value in [
            "",
            "confirmed-dedicated-mla-checkout-test",
            "catalog",
            "test",
        ] {
            assert!(check_context(false, value, scope).is_err());
        }
    }
    assert!(check_context(false, Scope::UniformCatalog.context(), Scope::CreditOffer).is_err());
    assert!(check_context(false, Scope::CreditOffer.context(), Scope::UniformCatalog).is_err());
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
    for (quotes, reason) in [
        ("[]".to_owned(), "empty quote list"),
        (
            r#"[{"payment_method_id":"visa","payment_type_id":"credit_card","payer_costs":[]}]"#
                .to_owned(),
            "empty quote plans",
        ),
        (QUOTES.replace("visa", "master"), "different quote method"),
        (
            QUOTES.replace("credit_card", "debit_card"),
            "different quote type",
        ),
        (
            QUOTES.replace("1000", "1100"),
            "no eligible single payment at fixture price",
        ),
        (
            QUOTES.replace("1000.00", "999.00"),
            "unequal single payment amounts",
        ),
        (
            QUOTES.replace("366.67", "0"),
            "inconsistent quote amounts or count",
        ),
        (
            QUOTES.replace("366.67", "366.671"),
            "quote amounts not representable in cents",
        ),
        (
            QUOTES.replace("\"installments\":3", "\"installments\":0"),
            "inconsistent quote amounts or count",
        ),
    ] {
        assert_eq!(
            simulate(&[USER, DOCUMENTS, METHODS, &quotes]).await,
            Err(reason)
        );
    }
}

#[tokio::test]
async fn failures_report_only_the_stage() {
    let (client, request) = common::mock(403, r#"{"message":"private fixture"}"#);
    let seller = seller_id("42").expect("synthetic seller");
    assert_eq!(
        readback(&client, &seller, Scope::UniformCatalog).await,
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

#[tokio::test]
async fn mixed_catalog_requires_an_explicit_active_credit_row_in_range() {
    use serde_json::json;
    let credit = json!({"id":"visa","status":"active","payment_type_id":"credit_card",
        "min_allowed_amount":1000,"max_allowed_amount":1000});
    let debit = json!({"id":"visa","status":"active","payment_type_id":"debit_card"});
    let unknown = json!({"id":"visa","status":"active"});
    for rows in [
        json!([debit, unknown, credit]),
        json!([credit, debit, unknown]),
    ] {
        assert_eq!(
            simulate_scope(
                &[USER, DOCUMENTS, &rows.to_string(), QUOTES],
                Scope::CreditOffer
            )
            .await,
            Ok(())
        );
    }
    let unavailable = json!([debit,unknown,
        {"id":"master","status":"active","payment_type_id":"credit_card"},
        {"id":"visa","status":"inactive","payment_type_id":"credit_card"}]);
    assert_eq!(
        simulate_scope(
            &[USER, DOCUMENTS, &unavailable.to_string()],
            Scope::CreditOffer
        )
        .await,
        Err("no active Visa credit entry")
    );
    for limits in [
        json!({"min_allowed_amount":1000.01}),
        json!({"max_allowed_amount":999.99}),
        json!({"min_allowed_amount":0.001}),
    ] {
        let mut row = credit.clone();
        row.as_object_mut()
            .unwrap()
            .extend(limits.as_object().unwrap().clone());
        let single = json!([row]);
        assert_eq!(
            simulate(&[USER, DOCUMENTS, &single.to_string()]).await,
            Err("credit entry outside fixture range")
        );
        let rows = json!([row, debit]);
        assert_eq!(
            simulate_scope(&[USER, DOCUMENTS, &rows.to_string()], Scope::CreditOffer).await,
            Err("credit entry outside fixture range")
        );
    }
}

#[tokio::test]
async fn offer_requires_explicit_credit_and_multiple_installments_in_the_same_quote() {
    use serde_json::Value;
    let original: Value = serde_json::from_str(QUOTES).unwrap();
    for (variant, reason) in [
        "no explicit Visa credit quote",
        "no explicit Visa credit quote",
        "single payments only",
        "no multiple payment plan in range",
        "no eligible single payment at fixture price",
        "different quote method",
        "required plans in separate quotes",
    ]
    .into_iter()
    .enumerate()
    {
        let mut quotes = original.clone();
        match variant {
            0 => {
                quotes[0].as_object_mut().unwrap().remove("payment_type_id");
            }
            1 => quotes[0]["payment_type_id"] = "debit_card".into(),
            2 => {
                quotes[0]["payer_costs"].as_array_mut().unwrap().pop();
            }
            3 => quotes[0]["payer_costs"][1]["max_allowed_amount"] = 999.into(),
            4 => quotes[0]["payer_costs"][0]["min_allowed_amount"] = 1001.into(),
            5 => quotes[0]["payment_method_id"] = "master".into(),
            _ => {
                let mut other = quotes[0].clone();
                other["payer_costs"].as_array_mut().unwrap().remove(0);
                quotes[0]["payer_costs"].as_array_mut().unwrap().pop();
                quotes.as_array_mut().unwrap().push(other);
            }
        }
        assert_eq!(
            simulate_scope(
                &[USER, DOCUMENTS, METHODS, &quotes.to_string()],
                Scope::CreditOffer
            )
            .await,
            Err(reason)
        );
    }
}

#[tokio::test]
async fn only_explicit_credit_quotes_can_supply_either_plan_in_a_mixed_response() {
    use serde_json::{Value, json};
    let rows: Value = serde_json::from_str(QUOTES).unwrap();
    let credit = &rows[0];
    let mut debit = credit.clone();
    debit["payment_type_id"] = "debit_card".into();
    let missing = json!({"payment_method_id":"visa","payer_costs":[]});
    let empty =
        json!({"payment_method_id":"visa","payment_type_id":"credit_card","payer_costs":[]});
    for mixed in [
        json!([debit, missing, empty, credit]),
        json!([credit, empty, missing, debit]),
    ] {
        let quotes = mixed.to_string();
        assert_eq!(
            simulate_scope(&[USER, DOCUMENTS, METHODS, &quotes], Scope::CreditOffer).await,
            Ok(())
        );
        assert!(
            simulate(&[USER, DOCUMENTS, METHODS, &quotes])
                .await
                .is_err()
        );
    }
    let mut single = credit.clone();
    single["payer_costs"].as_array_mut().unwrap().pop();
    for (mixed, reason) in [
        (json!([debit, missing]), "no explicit Visa credit quote"),
        (json!([empty, debit]), "empty quote plans"),
        (json!([debit, single]), "single payments only"),
        (json!([single, debit]), "single payments only"),
    ] {
        assert_eq!(
            simulate_scope(
                &[USER, DOCUMENTS, METHODS, &mixed.to_string()],
                Scope::CreditOffer
            )
            .await,
            Err(reason)
        );
    }
}
