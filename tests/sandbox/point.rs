//! Read a pre-existing API cancellation on Argentina's standard virtual Point.
//! Confirm Prueba independently. Missing mode or balance fields prove neither
//! a test environment nor a zero balance. See docs/argentina-tests.md.
use super::{common, is_argentine_test_user, required, required_id, sequence};
use cobrizo::{Amount, Client, Id, Options, order::OrderResponse};
use serde_json::{Value, json};
use std::sync::{
    Arc,
    atomic::{AtomicU16, Ordering},
};

const VIRTUAL_TERMINAL: &str = "NEWLAND_N950__SBX0000001";
const CONTEXT: &str = "confirmed-dedicated-mla-point-cancellation";
type Check = Result<(), &'static str>;

struct Cancellation {
    seller: Id,
    app: Id,
    order: Id,
    payment: Id,
    reference: String,
    cents: u64,
}

fn positive(s: &str) -> Option<u64> {
    s.parse()
        .ok()
        .filter(|n: &u64| *n > 0 && n.to_string() == s)
}

fn identifier(id: &Id, prefix: &str) -> bool {
    id.as_str().len() <= 64
        && id.as_str().strip_prefix(prefix).is_some_and(|tail| {
            !tail.is_empty()
                && tail
                    .bytes()
                    .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
        })
}

impl Cancellation {
    fn validate(&self) -> Check {
        if positive(self.seller.as_str()).is_none()
            || positive(self.app.as_str()).is_none()
            || self.seller == self.app
            || !identifier(&self.order, "ORDTST")
            || !identifier(&self.payment, "PAY")
            || self.cents == 0
            || !(1..=64).contains(&self.reference.len())
            || !self
                .reference
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
        {
            return Err("invalid Point test configuration");
        }
        Ok(())
    }

    async fn read(&self, client: &Client) -> Check {
        self.validate()?;
        let status = Arc::new(AtomicU16::new(0));
        let observed = Arc::clone(&status);
        let client = client
            .with_options(Options {
                on_response: Some(Arc::new(move |info| {
                    observed.store(info.status, Ordering::Relaxed)
                })),
                ..Options::default()
            })
            .map_err(|_| "Point client initialization failed")?;
        let user = client
            .user()
            .get()
            .await
            .map_err(|_| "Point seller lookup failed")?;
        if status.swap(0, Ordering::Relaxed) != 200
            || user.id != self.seller
            || !is_argentine_test_user(&user)
            || user.country_id.as_deref().or(user.contry_id.as_deref()) != Some("AR")
        {
            return Err("unexpected Point test seller");
        }
        let order = client
            .order()
            .get(&self.order)
            .await
            .map_err(|_| "Point order lookup failed")?;
        if status.load(Ordering::Relaxed) != 200 || !self.matches(&order) {
            return Err("Point API cancellation not established");
        }
        Ok(())
    }

    fn matches(&self, order: &OrderResponse) -> bool {
        let Some(config) = &order.config else {
            return false;
        };
        let Some(point) = &config.point else {
            return false;
        };
        order.id == self.order
            && !order.reports_live_mode()
            && order.kind.as_deref() == Some("point")
            && order.user_id.as_ref() == Some(&self.seller)
            && order
                .integration_data
                .as_ref()
                .and_then(|d| d.application_id.as_ref())
                == Some(&self.app)
            && order.external_reference.as_ref() == Some(&self.reference)
            && matches!(order.country_code.as_deref(), Some("AR" | "ARG"))
            && order.currency.as_ref().is_some_and(|c| c.as_str() == "ARS")
            && order.processing_mode.as_deref() == Some("automatic")
            && order
                .expiration_time
                .as_deref()
                .is_none_or(|t| matches!(t, "PT10M" | "PT600S" | "PT10M0S"))
            && point.terminal_id.as_deref() == Some(VIRTUAL_TERMINAL)
            && point.print_on_terminal.as_deref() == Some("no_ticket")
            && config.qr.is_none()
            && config.online.is_none()
            && config.split_rules.is_none()
            && order.checkout_url.is_none()
            && order.client_token.is_none()
            && order.status.as_deref() == Some("canceled")
            && order.status_detail.as_deref() == Some("canceled")
            && self.canceled_payment(order)
    }

    fn canceled_payment(&self, order: &OrderResponse) -> bool {
        let Some(tx) = &order.transactions else {
            return false;
        };
        let Some([payment]) = tx.payments.as_deref() else {
            return false;
        };
        let full = |amount: &Amount| amount.to_minor_units(2) == Some(self.cents);
        let zero = |amount: &Amount| amount.to_minor_units(2) == Some(0);
        payment.id.as_ref() == Some(&self.payment)
            && payment.status.as_deref() == Some("canceled")
            && payment.status_detail.as_deref() == Some("canceled_by_api")
            && payment.amount.as_ref().is_some_and(full)
            && payment.installment_amount.as_ref().is_none_or(full)
            && order.total_amount.as_ref().is_none_or(full)
            && [
                &order.total_paid_amount,
                &order.marketplace_fee,
                &payment.paid_amount,
                &payment.confirmed_amount,
                &payment.refunded_amount,
                &payment.tip_amount,
                &payment.taxes_amount,
            ]
            .into_iter()
            .flatten()
            .all(zero)
            && tx.cash_outs.as_ref().is_none_or(Vec::is_empty)
            && tx.refunds.as_ref().is_none_or(Vec::is_empty)
            && tx.chargebacks.as_ref().is_none_or(Vec::is_empty)
            && order.splits.as_ref().is_none_or(Vec::is_empty)
            && order.taxes.as_ref().is_none_or(Vec::is_empty)
            && order.discounts.is_none()
            && payment.payment_method.is_none()
            && payment.authorization_code.is_none()
            && payment.card.is_none()
            && payment.provider.is_none()
            && payment.automatic_payments.is_none()
            && payment.stored_credential.is_none()
            && payment.subscription_data.is_none()
            && payment.attempts.as_ref().is_none_or(Vec::is_empty)
            && payment.attempt_number.is_none_or(|n| n <= 1)
            && payment.discounts.as_ref().is_none_or(Vec::is_empty)
    }
}

#[tokio::test]
#[ignore = "requires an existing API-canceled order from a dedicated Argentine Point test application"]
async fn isolated_point_readback() -> Check {
    if std::env::var_os("CI").is_some() || required("COBRIZO_TEST_CONTEXT")? != CONTEXT {
        return Err("Point readback disabled");
    }
    let expected = Cancellation {
        seller: required_id("COBRIZO_TEST_SELLER")?,
        app: required_id("COBRIZO_TEST_APPLICATION")?,
        order: required_id("COBRIZO_TEST_ORDER")?,
        payment: required_id("COBRIZO_TEST_PAYMENT")?,
        reference: required("COBRIZO_TEST_EXTERNAL_REFERENCE")?,
        cents: positive(&required("COBRIZO_TEST_CENTS")?).ok_or("invalid Point cents")?,
    };
    let client = Client::new(&required("COBRIZO_TEST_ACCESS_TOKEN")?)
        .map_err(|_| "Point client initialization failed")?;
    expected.read(&client).await
}

fn fixture() -> Cancellation {
    Cancellation {
        seller: "1".parse().unwrap(),
        app: "2".parse().unwrap(),
        order: "ORDTST3".parse().unwrap(),
        payment: "PAY4".parse().unwrap(),
        reference: "sample-5".into(),
        cents: 278_275,
    }
}

fn seller() -> Value {
    json!({"id":1,"site_id":"MLA","country_id":"AR","tags":["test_user"]})
}

fn receipt() -> Value {
    json!({
        "id":"ORDTST3","type":"point","user_id":1,"external_reference":"sample-5",
        "integration_data":{"application_id":2},"country_code":"ARG","currency":"ARS",
        "processing_mode":"automatic","expiration_time":"PT10M",
        "config":{"point":{"terminal_id":"NEWLAND_N950__SBX0000001","print_on_terminal":"no_ticket"}},
        "status":"canceled","status_detail":"canceled",
        "transactions":{"payments":[{"id":"PAY4","amount":"2782.75",
            "status":"canceled","status_detail":"canceled_by_api"}]}
    })
}

async fn simulate(replies: Vec<(u16, Value)>) -> Check {
    let (client, listener) = common::listener();
    let count = replies.len();
    let replies = replies
        .into_iter()
        .map(|(status, body)| (status, body.to_string()))
        .collect();
    let server = tokio::spawn(sequence::serve(listener, replies));
    let result = fixture().read(&client).await;
    let requests = server.await.unwrap();
    assert_eq!(requests.len(), count);
    for (request, path) in requests.iter().zip(["/users/me", "/v1/orders/ORDTST3"]) {
        assert_eq!(request.method, "GET");
        assert_eq!(request.target, path);
        assert_eq!(request.headers["authorization"], "Bearer fixture");
        assert!(request.body.is_empty());
        assert!(!request.headers.contains_key("x-idempotency-key"));
        assert!(!request.headers.contains_key("x-allow-cancelable-status"));
    }
    result
}

#[test]
fn validates_private_inputs_without_network_access() {
    assert_eq!(fixture().validate(), Ok(()));
    assert_eq!(positive("278275"), Some(278275));
    for value in [
        "",
        "0",
        "+1",
        "-1",
        "01",
        "1.00",
        "1 ",
        "18446744073709551616",
    ] {
        assert_eq!(positive(value), None);
    }
    for invalid in [
        Cancellation {
            seller: "0".parse().unwrap(),
            ..fixture()
        },
        Cancellation {
            app: fixture().seller,
            ..fixture()
        },
        Cancellation {
            app: "02".parse().unwrap(),
            ..fixture()
        },
        Cancellation {
            order: "ORD3".parse().unwrap(),
            ..fixture()
        },
        Cancellation {
            order: "ORDTST".parse().unwrap(),
            ..fixture()
        },
        Cancellation {
            order: "ORDTST3/path".parse().unwrap(),
            ..fixture()
        },
        Cancellation {
            payment: "PAY".parse().unwrap(),
            ..fixture()
        },
        Cancellation {
            payment: "123".parse().unwrap(),
            ..fixture()
        },
        Cancellation {
            reference: "other?query".into(),
            ..fixture()
        },
        Cancellation {
            reference: "x".repeat(65),
            ..fixture()
        },
        Cancellation {
            cents: 0,
            ..fixture()
        },
    ] {
        assert!(invalid.validate().is_err());
    }
}

#[tokio::test]
async fn reads_only_the_verified_seller_and_existing_order() {
    assert_eq!(
        simulate(vec![(200, seller()), (200, receipt())]).await,
        Ok(())
    );
    let mut order = receipt();
    order["live_mode"] = json!(false);
    order["total_amount"] = json!("2782.75");
    order["total_paid_amount"] = json!("0.00");
    let payment = &mut order["transactions"]["payments"][0];
    payment["paid_amount"] = json!("0");
    payment["refunded_amount"] = json!("0.00");
    assert_eq!(simulate(vec![(200, seller()), (200, order)]).await, Ok(()));
}

#[tokio::test]
async fn stops_before_order_lookup_for_unverified_sellers() {
    for (key, value) in [
        ("id", json!(9)),
        ("site_id", json!("MLB")),
        ("tags", json!(["seller"])),
        ("country_id", Value::Null),
        ("country_id", json!("UY")),
        ("contry_id", json!("UY")),
    ] {
        let mut user = seller();
        user[key] = value;
        assert_eq!(
            simulate(vec![(200, user)]).await,
            Err("unexpected Point test seller")
        );
    }
    assert_eq!(
        simulate(vec![(201, seller())]).await,
        Err("unexpected Point test seller")
    );
    assert_eq!(
        simulate(vec![(401, json!({"message":"private fixture"}))]).await,
        Err("Point seller lookup failed")
    );
}

#[tokio::test]
async fn rejects_unexpected_http_status_and_redacts_provider_errors() {
    assert_eq!(
        simulate(vec![(200, seller()), (202, receipt())]).await,
        Err("Point API cancellation not established")
    );
    assert_eq!(
        simulate(vec![
            (200, seller()),
            (404, json!({"message":"private fixture"}))
        ])
        .await,
        Err("Point order lookup failed")
    );
}

fn reject(path: &str, key: &str, value: Value) {
    let mut order = receipt();
    order.pointer_mut(path).unwrap()[key] = value;
    if let Ok(parsed) = serde_json::from_str(&order.to_string()) {
        assert!(!fixture().matches(&parsed), "accepted {path}/{key}");
    }
}

#[test]
fn requires_the_same_virtual_order_and_api_cancellation() {
    let payment = "/transactions/payments/0";
    for (path, key, wrong) in [
        ("", "id", "ORDTST9"),
        ("", "user_id", "9"),
        ("", "external_reference", "other"),
        ("", "type", "qr"),
        ("", "country_code", "BR"),
        ("", "currency", "USD"),
        ("", "processing_mode", "manual"),
        ("", "status", "created"),
        ("", "status_detail", "expired"),
        ("/integration_data", "application_id", "9"),
        ("/config/point", "terminal_id", "other"),
        ("/config/point", "print_on_terminal", "seller_ticket"),
        (payment, "id", "PAY9"),
        (payment, "amount", "2782.76"),
        (payment, "status", "processed"),
        (payment, "status_detail", "cancel_by_terminal"),
        (payment, "status_detail", "canceled_on_terminal"),
        (payment, "status_detail", "canceled"),
    ] {
        reject(path, key, json!(wrong));
        reject(path, key, Value::Null);
    }
    reject("", "expiration_time", json!("PT5M"));
    reject("", "total_amount", json!("2782.74"));
    reject("", "checkout_url", json!("other"));
    reject("", "client_token", json!("other"));
    reject(payment, "installment_amount", json!("1.00"));
    reject(payment, "amount", json!("2782.751"));
    for key in ["online", "qr", "split_rules"] {
        reject("/config", key, json!({}));
    }
}

#[test]
fn refuses_live_mode_and_any_sign_of_payment_or_reversal() {
    let payment = "/transactions/payments/0";
    for path in ["", payment] {
        for value in [json!(true), json!("false"), Value::Null] {
            reject(path, "live_mode", value);
        }
    }
    for key in ["payments", "refunds", "chargebacks", "cash_outs"] {
        reject("/transactions", key, json!([{}, {}]));
    }
    for key in ["total_paid_amount", "marketplace_fee"] {
        reject("", key, json!("0.01"));
    }
    for key in [
        "paid_amount",
        "confirmed_amount",
        "refunded_amount",
        "tip_amount",
        "taxes_amount",
    ] {
        reject(payment, key, json!("0.01"));
    }
    for key in [
        "payment_method",
        "card",
        "automatic_payments",
        "stored_credential",
        "subscription_data",
    ] {
        reject(payment, key, json!({}));
    }
    reject(payment, "provider", json!("other"));
    reject(payment, "authorization_code", json!("other"));
    reject(payment, "attempts", json!([{}]));
}
