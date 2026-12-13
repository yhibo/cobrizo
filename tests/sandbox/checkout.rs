//! Explicit opt-in. Read the exact synthetic sale provided by the test operator.
//! A pass confirms only this readback, never payment authorization or fulfillment.
use super::{common, required, required_id, sequence};
use cobrizo::{Client, Id, preference};

type Check = Result<(), &'static str>;

struct Sale {
    seller: u64,
    resource: Id,
    reference: String,
    cents: u64,
}

enum Product<'a> {
    Preference(&'a str),
    Order(&'a str, &'a str),
    Payment(&'a str),
}

impl Sale {
    fn validate(&self, product: &Product<'_>) -> Check {
        let bounded = |s: &str| {
            (1..=128).contains(&s.len())
                && s.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
        };
        let id = self.resource.as_str();
        let valid_app = |app: &str| {
            app.parse::<u64>()
                .is_ok_and(|v| v > 0 && v != self.seller && v.to_string() == app)
        };
        let valid_product = match product {
            Product::Preference(app) => valid_app(app) && !id.eq_ignore_ascii_case("search"),
            Product::Order(app, status) => {
                valid_app(app)
                    && id.starts_with("ORDTST")
                    && id.len() > 6
                    && matches!(
                        *status,
                        "created"
                            | "action_required"
                            | "processing"
                            | "processed"
                            | "canceled"
                            | "refunded"
                            | "failed"
                            | "expired"
                            | "charged_back"
                    )
            }
            Product::Payment(status) => {
                id.parse::<u64>().is_ok_and(|v| v > 0)
                    && matches!(
                        *status,
                        "pending"
                            | "authorized"
                            | "in_process"
                            | "in_mediation"
                            | "charged_back"
                            | "approved"
                            | "rejected"
                            | "refunded"
                            | "cancelled"
                    )
            }
        };
        if !valid_product
            || !bounded(id)
            || !bounded(&self.reference)
            || self.cents == 0
            || self.seller == 0
        {
            return Err("invalid checkout test configuration");
        }
        Ok(())
    }

    async fn read(&self, client: &Client, product: Product<'_>) -> Check {
        self.validate(&product)?;
        let user = client
            .user()
            .get()
            .await
            .map_err(|_| "seller lookup failed")?;
        if user.id.as_str() != self.seller.to_string()
            || user.site_id.as_deref() != Some("MLA")
            || !user
                .tags
                .is_some_and(|tags| tags.iter().any(|tag| tag == "test_user"))
        {
            return Err("sandbox seller mismatch");
        }
        let matched = match product {
            Product::Preference(app) => return self.preference(client, app).await,
            Product::Order(app, status) => {
                let order = client
                    .order()
                    .get(&self.resource)
                    .await
                    .map_err(|_| "order lookup failed")?;
                order.id == self.resource
                    && order.kind.as_deref() == Some("online")
                    && order.country_code.as_deref() == Some("ARG")
                    && order.user_id.is_some_and(|u| u == user.id)
                    && order
                        .integration_data
                        .and_then(|d| d.application_id)
                        .is_some_and(|id| id.as_str() == app)
                    && order.currency.is_some_and(|c| c.as_str() == "ARS")
                    && order.external_reference.as_ref() == Some(&self.reference)
                    && order.total_amount.and_then(|a| a.to_minor_units(2)) == Some(self.cents)
                    && order.status.as_deref() == Some(status)
            }
            Product::Payment(status) => {
                let p = client
                    .payment()
                    .get(&self.resource)
                    .await
                    .map_err(|_| "payment lookup failed")?;
                p.id == self.resource
                    && p.live_mode == Some(false)
                    && p.collector_id == Some(self.seller)
                    && p.currency_id.is_some_and(|c| c.as_str() == "ARS")
                    && p.external_reference.as_ref() == Some(&self.reference)
                    && p.transaction_amount.and_then(|a| a.to_minor_units(2)) == Some(self.cents)
                    && p.status.as_deref() == Some(status)
            }
        };
        matched
            .then_some(())
            .ok_or("unexpected checkout test receipt")
    }

    async fn preference(&self, client: &Client, app: &str) -> Check {
        let api = client.preference();
        let p = api
            .get(&self.resource)
            .await
            .map_err(|_| "preference lookup failed")?;
        let subtotal = p
            .items
            .unwrap_or_default()
            .iter()
            .try_fold(0_u64, |sum, item| {
                if item.currency_id.as_ref()?.as_str() != "ARS" || item.quantity? == 0 {
                    return None;
                }
                sum.checked_add(
                    item.unit_price
                        .as_ref()?
                        .to_minor_units(2)?
                        .checked_mul(item.quantity?)?,
                )
            });
        if p.id != self.resource
            || p.client_id.as_deref() != Some(app)
            || p.collector_id != Some(self.seller)
            || p.site_id.as_deref().is_some_and(|s| s != "MLA")
            || p.external_reference.as_ref() != Some(&self.reference)
            || p.total_amount
                .is_some_and(|a| a.to_minor_units(2) != Some(self.cents))
            || subtotal != Some(self.cents)
        {
            return Err("unexpected preference receipt");
        }
        let results = api
            .search(&preference::Search {
                external_reference: Some(self.reference.clone()),
                limit: Some(2),
                site_id: Some("MLA".into()),
                ..Default::default()
            })
            .await
            .map_err(|_| "preference search failed")?;
        let Some([hit]) = results.elements.as_deref() else {
            return Err("preference search was not unique");
        };
        if results.total != Some(1)
            || hit.id.as_ref() != Some(&self.resource)
            || hit.live_mode != Some(false)
            || hit.site_id.as_deref() != Some("MLA")
            || hit.external_reference.as_ref() != Some(&self.reference)
            || hit.collector_id != Some(self.seller)
            || hit.client_id.as_deref() != Some(app)
        {
            return Err("unexpected preference search result");
        }
        Ok(())
    }
}

#[tokio::test]
#[ignore = "requires a dedicated Argentine test integration and an existing checkout resource"]
async fn isolated_checkout_readback() -> Check {
    if std::env::var_os("CI").is_some()
        || required("COBRIZO_TEST_CONTEXT")? != "confirmed-dedicated-mla-checkout-test"
    {
        return Err("checkout readback disabled");
    }
    let sale = Sale {
        seller: required("COBRIZO_TEST_SELLER")?
            .parse()
            .map_err(|_| "invalid seller")?,
        resource: required_id("COBRIZO_TEST_RESOURCE")?,
        reference: required("COBRIZO_TEST_EXTERNAL_REFERENCE")?,
        cents: required("COBRIZO_TEST_CENTS")?
            .parse()
            .map_err(|_| "invalid cents")?,
    };
    let status;
    let app;
    let product = match required("COBRIZO_TEST_PRODUCT")?.as_str() {
        "preference" => {
            app = required("COBRIZO_TEST_APPLICATION")?;
            Product::Preference(&app)
        }
        "order" => {
            app = required("COBRIZO_TEST_APPLICATION")?;
            status = required("COBRIZO_TEST_STATUS")?;
            Product::Order(&app, &status)
        }
        "payment" => {
            // GET /v1/payments/{id} does not identify the originating application.
            status = required("COBRIZO_TEST_STATUS")?;
            Product::Payment(&status)
        }
        _ => return Err("unexpected product"),
    };
    let client = Client::new(&required("COBRIZO_TEST_ACCESS_TOKEN")?)
        .map_err(|_| "test client initialization failed")?;
    sale.read(&client, product).await
}

fn fixture(id: &str) -> Sale {
    Sale {
        seller: 42,
        resource: id.parse().unwrap(),
        reference: "case-7".into(),
        cents: 250100,
    }
}
const USER: &str = r#"{"id":42,"site_id":"MLA","tags":["test_user"]}"#;
const PREF: &str = r#"{"id":"pref-3","client_id":81,"collector_id":42,"external_reference":"case-7","items":[{"currency_id":"ARS","unit_price":1250.50,"quantity":2}]}"#;
const HIT: &str = r#"{"total":1,"elements":[{"id":"pref-3","collector_id":42,"client_id":"81","site_id":"MLA","external_reference":"case-7","live_mode":false}]}"#;
const ONLINE: &str = r#"{"id":"ORDTST1","user_id":42,"integration_data":{"application_id":81},"type":"online","country_code":"ARG","currency":"ARS","external_reference":"case-7","total_amount":"2501","status":"created"}"#;
const PAYMENT: &str = r#"{"id":52,"live_mode":false,"collector_id":42,"external_reference":"case-7","currency_id":"ARS","transaction_amount":2501.0,"status":"pending"}"#;

async fn simulate(
    sale: Sale,
    product: Product<'_>,
    responses: &[&str],
    expected: Check,
) -> Vec<common::Request> {
    let (client, listener) = common::listener();
    let server = tokio::spawn(sequence::serve(
        listener,
        responses.iter().map(|s| (200, s.to_string())).collect(),
    ));
    assert_eq!(sale.read(&client, product).await, expected);
    let calls = server.await.unwrap();
    assert_eq!(calls[0].target, "/users/me");
    for request in &calls {
        assert_eq!(request.method, "GET");
        assert!(request.body.is_empty());
        assert!(!request.headers.contains_key("x-idempotency-key"));
    }
    calls
}

#[tokio::test]
async fn confirms_only_the_expected_sale_via_scoped_reads() {
    let r = simulate(
        fixture("pref-3"),
        Product::Preference("81"),
        &[USER, PREF, HIT],
        Ok(()),
    )
    .await;
    assert_eq!(r[1].target, "/checkout/preferences/pref-3");
    assert!(r[2].target.starts_with("/checkout/preferences/search?"));
    assert!(r[2].target.contains("external_reference=case-7"));
    assert!(r[2].target.contains("limit=2"));
    assert!(r[2].target.contains("site_id=MLA"));
    let r = simulate(
        fixture("ORDTST1"),
        Product::Order("81", "created"),
        &[USER, ONLINE],
        Ok(()),
    )
    .await;
    assert_eq!(r[1].target, "/v1/orders/ORDTST1");
    let r = simulate(
        fixture("52"),
        Product::Payment("pending"),
        &[USER, PAYMENT],
        Ok(()),
    )
    .await;
    assert_eq!(r[1].target, "/v1/payments/52");
}

#[tokio::test]
async fn untrusted_identity_or_wrong_receipt_stops_the_readback() {
    assert!(
        fixture("SeArCh")
            .validate(&Product::Preference("81"))
            .is_err()
    );
    assert!(
        fixture("pref-3")
            .validate(&Product::Preference("42"))
            .is_err()
    );
    simulate(
        fixture("pref-3"),
        Product::Preference("81"),
        &[USER, PREF, &HIT.replace("MLA", "MLU")],
        Err("unexpected preference search result"),
    )
    .await;
    simulate(
        fixture("pref-3"),
        Product::Preference("81"),
        &[USER, &PREF.replacen("{", r#"{"site_id":"MLU","#, 1)],
        Err("unexpected preference receipt"),
    )
    .await;
    assert!(
        fixture("ORD1")
            .validate(&Product::Order("81", "created"))
            .is_err()
    );
    simulate(
        fixture("pref-3"),
        Product::Preference("81"),
        &[USER, &PREF.replacen("{", r#"{"total_amount":1,"#, 1)],
        Err("unexpected preference receipt"),
    )
    .await;
    assert!(fixture("52").validate(&Product::Payment("")).is_err());
    simulate(
        fixture("52"),
        Product::Payment("pending"),
        &[&USER.replace("test_user", "other")],
        Err("sandbox seller mismatch"),
    )
    .await;
    for mismatch in [
        PAYMENT.replace("false", "true"),
        PAYMENT.replace("2501", "2502"),
        PAYMENT.replace("pending", "approved"),
    ] {
        simulate(
            fixture("52"),
            Product::Payment("pending"),
            &[USER, &mismatch],
            Err("unexpected checkout test receipt"),
        )
        .await;
    }
    simulate(
        fixture("ORDTST1"),
        Product::Order("81", "created"),
        &[USER, &ONLINE.replace("81", "82")],
        Err("unexpected checkout test receipt"),
    )
    .await;
    simulate(
        fixture("pref-3"),
        Product::Preference("81"),
        &[USER, &PREF.replace("1250.50", "1250.51")],
        Err("unexpected preference receipt"),
    )
    .await;
    simulate(
        fixture("pref-3"),
        Product::Preference("81"),
        &[USER, PREF, &HIT.replace("false", "true")],
        Err("unexpected preference search result"),
    )
    .await;
}

#[tokio::test]
async fn online_readback_covers_non_success_states_without_crossing_apis() {
    for status in ["processing", "failed", "expired", "charged_back"] {
        simulate(
            fixture("ORDTST1"),
            Product::Order("81", status),
            &[USER, &ONLINE.replace("created", status)],
            Ok(()),
        )
        .await;
    }
    for status in ["in_process", "in_mediation", "charged_back"] {
        simulate(
            fixture("52"),
            Product::Payment(status),
            &[USER, &PAYMENT.replace("pending", status)],
            Ok(()),
        )
        .await;
    }
    assert!(
        fixture("ORDTST1")
            .validate(&Product::Order("81", "in_process"))
            .is_err()
    );
    assert!(
        fixture("52")
            .validate(&Product::Payment("processing"))
            .is_err()
    );
    simulate(
        fixture("ORDTST1"),
        Product::Order("81", "expired"),
        &[USER, ONLINE],
        Err("unexpected checkout test receipt"),
    )
    .await;
}
