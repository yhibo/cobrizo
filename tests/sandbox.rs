//! Explicitly opt-in, read-only checks of pre-existing, dedicated test resources.
#![cfg(feature = "sandbox")]

mod common;
#[path = "common/sequence.rs"]
mod sequence;

use cobrizo::{Client, Currency, Id, order::OrderResponse, qr::Order};

fn required(name: &str) -> Result<String, &'static str> {
    std::env::var(name)
        .ok()
        .filter(|s| !s.trim().is_empty())
        .ok_or("incomplete private test configuration")
}

fn required_id(name: &str) -> Result<Id, &'static str> {
    required(name)?
        .parse()
        .map_err(|_| "invalid test identifier")
}

fn is_argentine_test_user(user: &cobrizo::user::UserResponse) -> bool {
    user.site_id.as_deref() == Some("MLA")
        && user
            .tags
            .as_ref()
            .is_some_and(|tags| tags.iter().any(|s| s == "test_user"))
        // The user model retains both spellings. Neither may contradict the site.
        && [user.country_id.as_deref(), user.contry_id.as_deref()]
            .into_iter()
            .flatten()
            .all(|country| country == "AR")
}

// An accreditation check must reject even a pending refund.
fn simple_cart(order: &OrderResponse, cents: u64) -> bool {
    order
        .transactions
        .as_ref()
        .is_none_or(|tx| tx.refunds.as_ref().is_none_or(Vec::is_empty))
        && full_price_cart(order, cents)
}

// Callers must check refund history against their expected outcome separately.
fn unadjusted_order(order: &OrderResponse) -> bool {
    let no_other_activity = order.transactions.as_ref().is_none_or(|tx| {
        tx.cash_outs.as_ref().is_none_or(Vec::is_empty)
            && tx.chargebacks.as_ref().is_none_or(Vec::is_empty)
    });
    // This synthetic cart has no shipping charge, taxes, discounts or fees.
    let no_adjustments = order.taxes.as_ref().is_none_or(Vec::is_empty)
        && order
            .discounts
            .as_ref()
            .and_then(|d| d.payment_methods.as_ref())
            .is_none_or(Vec::is_empty)
        && order
            .marketplace_fee
            .as_ref()
            .is_none_or(|a| a.to_minor_units(2) == Some(0))
        && order
            .shipment
            .as_ref()
            .and_then(|s| s.cost.as_ref())
            .is_none_or(|a| a.to_minor_units(2) == Some(0));
    order.splits.as_ref().is_none_or(Vec::is_empty) && no_other_activity && no_adjustments
}

fn full_price_cart(order: &OrderResponse, cents: u64) -> bool {
    unadjusted_order(order)
        && order.items.as_ref().is_some_and(|items| {
            items.iter().try_fold(0_u64, |sum, item| {
                let quantity = item.quantity?;
                if quantity == 0
                    || item
                        .currency_id
                        .as_ref()
                        .is_some_and(|c| c.as_str() != "ARS")
                {
                    return None;
                }
                let price = item.unit_price.as_ref()?.to_minor_units(2)?;
                if price == 0 {
                    return None;
                }
                sum.checked_add(price.checked_mul(quantity)?)
            }) == Some(cents)
        })
}

struct Expected {
    seller: Id,
    app: Id,
    register: Id,
    order: Id,
    reference: String,
}

impl Expected {
    fn validate(&self) -> Result<(), &'static str> {
        let numeric = |id: &Id| {
            (1..=20).contains(&id.as_str().len())
                && id.as_str().bytes().all(|b| b.is_ascii_digit())
                && !id.as_str().starts_with('0')
        };
        let order = self.order.as_str();
        if !numeric(&self.seller)
            || !numeric(&self.app)
            || self.seller == self.app
            || !numeric(&self.register)
            || !order.starts_with("ORD")
            || order.len() <= 3
            || !order.bytes().all(|b| b.is_ascii_alphanumeric())
            || !(1..=64).contains(&self.reference.len())
            || !self
                .reference
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
        {
            return Err("invalid private test identifiers");
        }
        Ok(())
    }

    // libtest prints the Debug representation of failures. Only return fixed messages.
    async fn verified_register(&self, client: &Client) -> Result<String, &'static str> {
        self.validate()?;
        let user = client
            .user()
            .get()
            .await
            .map_err(|_| "seller lookup failed")?;
        if user.id != self.seller || !is_argentine_test_user(&user) {
            return Err("seller was not independently identified as a test user");
        }
        let pos = client
            .qr()
            .get_register(&self.register)
            .await
            .map_err(|_| "register lookup failed")?;
        if pos.user_id.as_ref() != Some(&self.seller) || pos.id != self.register {
            return Err("unexpected register ownership");
        }
        let external_id = pos
            .external_id
            .filter(|id| {
                (1..=40).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_alphanumeric())
            })
            .ok_or("missing external register identifier")?;
        Ok(external_id)
    }

    async fn readback(&self, client: &Client) -> Result<(), &'static str> {
        let external_id = self.verified_register(client).await?;
        let order = client
            .qr()
            .get(&self.order)
            .await
            .map_err(|_| "order lookup failed")?;
        self.verify_order(&order, &external_id)
    }

    fn verify_order(&self, order: &Order, external_id: &str) -> Result<(), &'static str> {
        if order.id != self.order
            || order.reports_live_mode()
            || order.kind.as_deref() != Some("qr")
            || order.country_code.as_deref() != Some("ARG")
            || order.currency.as_ref().map(Currency::as_str) != Some("ARS")
            || order.external_reference.as_deref() != Some(self.reference.as_str())
            || order.user_id.as_ref() != Some(&self.seller)
            || order
                .integration_data
                .as_ref()
                .and_then(|data| data.application_id.as_ref())
                != Some(&self.app)
            || order
                .config
                .as_ref()
                .is_none_or(|cfg| cfg.qr.external_pos_id != external_id)
        {
            return Err("unexpected test order identity");
        }
        Ok(())
    }
}

#[tokio::test]
#[ignore = "requires a confirmed Argentine test application, seller, register and order"]
async fn isolated_qr_readback() -> Result<(), &'static str> {
    if std::env::var_os("CI").is_some()
        || required("COBRIZO_TEST_CONTEXT")? != "confirmed-dedicated-mla-qr-test"
    {
        return Err("sandbox readback disabled");
    }
    let expected = private_order()?;
    let client = Client::new(&required("COBRIZO_TEST_ACCESS_TOKEN")?)
        .map_err(|_| "test client initialization failed")?;
    expected.readback(&client).await
}

fn private_order() -> Result<Expected, &'static str> {
    Ok(Expected {
        seller: required_id("COBRIZO_TEST_SELLER")?,
        app: required_id("COBRIZO_TEST_APPLICATION")?,
        register: required_id("COBRIZO_TEST_REGISTER")?,
        order: required_id("COBRIZO_TEST_ORDER")?,
        reference: required("COBRIZO_TEST_EXTERNAL_REFERENCE")?,
    })
}

fn fixture() -> Expected {
    Expected {
        seller: "1".parse().unwrap(),
        app: "2".parse().unwrap(),
        register: "3".parse().unwrap(),
        order: "ORD4".parse().unwrap(),
        reference: "sample".to_owned(),
    }
}

#[test]
fn readback_requires_argentine_order_and_matching_reference() {
    let expected = fixture();
    let source: serde_json::Value = serde_json::from_str(ORDER).unwrap();
    let order = serde_json::from_value(source.clone()).unwrap();
    assert!(expected.verify_order(&order, "POS3").is_ok());
    assert!(expected.verify_order(&order, "POS4").is_err());
    for (key, other) in [
        ("country_code", "URY"),
        ("currency", "UYU"),
        ("external_reference", "other"),
    ] {
        for value in [serde_json::json!(other), serde_json::Value::Null] {
            let mut changed = source.clone();
            changed[key] = value;
            let order = serde_json::from_value(changed).unwrap();
            assert!(
                expected.verify_order(&order, "POS3").is_err(),
                "accepted {key}"
            );
        }
    }
}

#[tokio::test]
async fn readback_stops_at_seller_and_reports_only_the_stage() {
    let expected = fixture();
    for status in [401, 409, 423] {
        let (client, request) = common::mock(status, r#"{"message":"private fixture"}"#);
        assert_eq!(
            expected.readback(&client).await,
            Err("seller lookup failed")
        );
        let request = request.await.unwrap();
        assert_eq!(request.method, "GET");
        assert_eq!(request.target, "/users/me");
        assert_eq!(request.headers["authorization"], "Bearer fixture");
        assert!(request.body.is_empty());
    }
}

#[test]
fn readback_rejects_malformed_private_inputs_before_dispatch() {
    assert_eq!(fixture().validate(), Ok(()));
    for sample in [
        Expected {
            seller: "0".parse().unwrap(),
            ..fixture()
        },
        Expected {
            register: "../3".parse().unwrap(),
            ..fixture()
        },
        Expected {
            app: fixture().seller,
            ..fixture()
        },
        Expected {
            order: "PAY4".parse().unwrap(),
            ..fixture()
        },
        Expected {
            order: "ORD1?key".parse().unwrap(),
            ..fixture()
        },
        Expected {
            reference: "unrelated/url".into(),
            ..fixture()
        },
        Expected {
            reference: "x".repeat(65),
            ..fixture()
        },
    ] {
        assert_eq!(sample.validate(), Err("invalid private test identifiers"));
    }
}

const USER: &str = r#"{"id":1,"site_id":"MLA","tags":["test_user"]}"#;
const POS: &str = r#"{"id":3,"user_id":1,"external_id":"POS3"}"#;
const ORDER: &str = r#"{
    "id":"ORD4","status":"canceled","type":"qr","user_id":1,
    "integration_data":{"application_id":2},"config":{"qr":{"external_pos_id":"POS3"}},
    "country_code":"ARG","currency":"ARS","external_reference":"sample"
}"#;

async fn read_fixtures(bodies: &[&str]) -> Result<(), &'static str> {
    let (client, listener) = common::listener();
    let replies = bodies.iter().map(|s| (200, (*s).to_owned())).collect();
    let server = tokio::spawn(sequence::serve(listener, replies));
    let result = fixture().readback(&client).await;
    for (request, path) in
        server
            .await
            .unwrap()
            .iter()
            .zip(["/users/me", "/v2/pos/3", "/v1/orders/ORD4"])
    {
        assert_eq!(request.target, path);
        assert_eq!(request.method, "GET");
        assert_eq!(request.headers["authorization"], "Bearer fixture");
        assert!(request.body.is_empty());
    }
    result
}

#[tokio::test]
async fn readback_requires_the_expected_seller_before_querying_the_register() {
    for user in [
        r#"{"id":9,"site_id":"MLA","tags":["test_user"]}"#,
        r#"{"id":1,"site_id":"MLU","tags":["test_user"]}"#,
        r#"{"id":1,"site_id":"MLA","country_id":"UY","tags":["test_user"]}"#,
        r#"{"id":1,"site_id":"MLA","country_id":"AR","contry_id":"UY","tags":["test_user"]}"#,
        r#"{"id":1,"site_id":"MLA","tags":["user"]}"#,
        r#"{"id":1,"site_id":"MLA"}"#,
    ] {
        assert_eq!(
            read_fixtures(&[user]).await,
            Err("seller was not independently identified as a test user")
        );
    }
}

#[tokio::test]
async fn readback_requires_register_ownership_before_querying_the_order() {
    for pos in [
        r#"{"id":3,"user_id":9,"external_id":"POS3"}"#,
        r#"{"id":7,"user_id":1,"external_id":"POS3"}"#,
    ] {
        assert_eq!(
            read_fixtures(&[USER, pos]).await,
            Err("unexpected register ownership")
        );
    }
    for pos in [
        r#"{"id":3,"user_id":1}"#,
        r#"{"id":3,"user_id":1,"external_id":""}"#,
        r#"{"id":3,"user_id":1,"external_id":"not/an/id"}"#,
    ] {
        assert_eq!(
            read_fixtures(&[USER, pos]).await,
            Err("missing external register identifier")
        );
    }
    assert_eq!(read_fixtures(&[USER, POS, ORDER]).await, Ok(()));
}

#[path = "sandbox/catalog.rs"]
mod catalog;

#[path = "sandbox/checkout.rs"]
mod checkout;

#[tokio::test]
async fn contradictory_mode_stops_qr_readback_even_on_a_later_payment() {
    use serde_json::json;
    let mut receipt: serde_json::Value = serde_json::from_str(ORDER).unwrap();
    receipt["live_mode"] = json!(false);
    receipt["transactions"] = json!({"payments":[
        {"id":"PAY1","amount":"1.00","status":"canceled","live_mode":false},
        {"id":"PAY2","amount":"1.00","status":"canceled","live_mode":false}
    ]});
    assert_eq!(
        read_fixtures(&[USER, POS, &receipt.to_string()]).await,
        Ok(())
    );
    for path in ["", "/transactions/payments/1"] {
        let mut changed = receipt.clone();
        changed.pointer_mut(path).unwrap()["live_mode"] = json!(true);
        assert_eq!(
            read_fixtures(&[USER, POS, &changed.to_string()]).await,
            Err("unexpected test order identity")
        );
    }
}

#[test]
fn mode_signals_are_optional_strict_booleans_in_both_order_views() {
    use cobrizo::order::OrderResponse;
    let wire = |order_signal: &str, payment_signal: &str| {
        format!(
            r#"{{"id":"ORDTST1","status":"created"{order_signal},"transactions":{{"payments":[{{"id":"PAY1","status":"created","amount":"2.30"{payment_signal}}}]}}}}"#
        )
    };
    for (signal, expected) in [
        ("", None),
        (r#","live_mode":false"#, Some(false)),
        (r#","live_mode":true"#, Some(true)),
    ] {
        let raw = wire(signal, signal);
        let online: OrderResponse = serde_json::from_str(&raw).unwrap();
        let qr: Order = serde_json::from_str(&raw).unwrap();
        assert_eq!(online.reports_live_mode(), expected == Some(true));
        assert_eq!(qr.reports_live_mode(), expected == Some(true));
        assert_eq!(online.live_mode, expected);
        assert_eq!(qr.live_mode, expected);
        assert_eq!(
            online.transactions.unwrap().payments.unwrap()[0].live_mode,
            expected
        );
        assert_eq!(qr.transactions.payments[0].live_mode, expected);
    }
    for invalid in ["null", r#""true""#, "1", r#"false,"live_mode":true"#] {
        let field = format!(r#","live_mode":{invalid}"#);
        for raw in [wire(&field, ""), wire("", &field)] {
            assert!(serde_json::from_str::<OrderResponse>(&raw).is_err());
            assert!(serde_json::from_str::<Order>(&raw).is_err());
        }
    }
}

#[path = "sandbox/qr_accredited.rs"]
mod qr_accredited;

#[path = "sandbox/point.rs"]
mod point;
