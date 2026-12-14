mod common;

use cobrizo::{
    Error, Id, IdempotencyKey,
    installments::{Bin, Issuer, PayerCost, Query, Quote},
    terminals::{List, Mode, Print, Setup},
};
use common::{Request, mock};
use serde_json::{Value, json};

fn id(raw: &str) -> Id {
    raw.parse().unwrap()
}

fn key() -> IdempotencyKey {
    "synthetic-action".parse().unwrap()
}

fn check(req: &Request, method: &str, path: &str, keyed: bool) {
    assert_eq!(req.method, method);
    assert_eq!(req.target, path);
    assert_eq!(req.headers["authorization"], "Bearer fixture");
    assert_eq!(
        req.headers.get("x-idempotency-key").map(String::as_str),
        keyed.then_some("synthetic-action")
    );
}

#[tokio::test]
async fn installments_exact_quote_and_private_query() {
    let (client, rx) = mock(
        200,
        r#"[{"payment_method_id":"visa","payment_type_id":"credit_card","future":true,
        "issuer":{"id":7,"name":"Synthetic issuer","future":true},
        "payer_costs":[{"installments":3,"installment_rate":0.10,"discount_rate":0,
        "reimbursement_rate":0.00,"labels":["CFT_1,20%|TEA_1,10%","synthetic"],
        "min_allowed_amount":0,"max_allowed_amount":9007199254740993.50,
        "recommended_message":"3 cuotas de prueba","future":true,
        "total_amount":9007199254740993.03,
        "installment_amount":3002399751580331.01}]}]"#,
    );
    let mut query = Query::new(id("visa"), "9007199254740993.03".parse().unwrap());
    query.bin = Some("000001".parse().unwrap());
    query.issuer_id = Some(id("7"));
    let quotes = client.installments().get(&query).await.unwrap();
    let req = rx.await.unwrap();
    check(
        &req,
        "GET",
        "/v1/payment_methods/installments?payment_method_id=visa&amount=9007199254740993.03&issuer_id=7&bin=000001",
        false,
    );
    assert!(req.body.is_empty());
    assert!(!format!("{query:?}").contains("000001"));
    assert!(!format!("{quotes:?}").contains("Synthetic issuer"));
    let quote = &quotes[0];
    assert_eq!(
        quote.issuer.as_ref().unwrap().id.as_ref().unwrap().as_str(),
        "7"
    );
    let cost = &quote.payer_costs[0];
    assert_eq!(cost.installments, 3);
    assert_eq!(cost.total_amount.as_str(), "9007199254740993.03");
    assert_eq!(cost.installment_amount.as_str(), "3002399751580331.01");
    assert_eq!(cost.installment_rate.as_ref().unwrap().as_str(), "0.10");
    assert_eq!(cost.min_allowed_amount.as_ref().unwrap().as_str(), "0");
    assert_eq!(
        cost.max_allowed_amount.as_ref().unwrap().as_str(),
        "9007199254740993.50"
    );
    assert_eq!(
        cost.labels.as_ref().unwrap(),
        &["CFT_1,20%|TEA_1,10%", "synthetic"]
    );
    assert_eq!(
        cost.recommended_message.as_deref(),
        Some("3 cuotas de prueba")
    );
}

#[tokio::test]
async fn installments_without_card_data_omit_optional_filters() {
    let (client, rx) = mock(
        200,
        r#"[{"payment_method_id":"visa","payer_costs":[
            {"installments":2,"total_amount":1000.00,"installment_amount":500.00}
        ]}]"#,
    );
    let query = Query::new(id("visa"), "1000.00".parse().unwrap());
    let quotes = client.installments().get(&query).await.unwrap();
    let req = rx.await.unwrap();
    check(
        &req,
        "GET",
        "/v1/payment_methods/installments?payment_method_id=visa&amount=1000.00",
        false,
    );
    assert!(req.body.is_empty());
    let [quote] = &quotes[..] else {
        panic!("expected one quote")
    };
    assert_eq!(quote.payment_method_id, query.payment_method_id);
    assert!(quote.issuer.is_none());
    let [plan] = &quote.payer_costs[..] else {
        panic!("expected one plan")
    };
    assert_eq!(plan.installments, 2);
    assert_eq!(plan.installment_amount.as_str(), "500.00");
    assert_eq!(plan.total_amount.as_str(), "1000.00");
    assert!(plan.min_allowed_amount.is_none());
    assert!(plan.max_allowed_amount.is_none());
}

#[test]
fn installments_keep_limits_per_plan_and_accept_nulls() {
    let quote: Quote = serde_json::from_str(
        r#"{
        "payment_method_id":"visa","payment_type_id":null,"issuer":{"id":null,"name":null},
        "payer_costs":[
            {"installments":1,"total_amount":250,"installment_amount":250,
             "min_allowed_amount":null,"max_allowed_amount":350.00,"labels":null},
            {"installments":2,"total_amount":250,"installment_amount":125,
             "min_allowed_amount":125.50,"max_allowed_amount":null,"recommended_message":null}
        ]
    }"#,
    )
    .unwrap();
    let [first, second] = &quote.payer_costs[..] else {
        panic!("expected two plans")
    };
    assert!(first.min_allowed_amount.is_none());
    assert_eq!(
        first.max_allowed_amount.as_ref().unwrap().as_str(),
        "350.00"
    );
    assert_eq!(
        second.min_allowed_amount.as_ref().unwrap().as_str(),
        "125.50"
    );
    assert!(second.max_allowed_amount.is_none());
}

#[test]
fn installments_require_quote_objects() {
    assert!(serde_json::from_str::<Quote>(r#"["visa","credit_card",null,[]]"#).is_err());
}

#[test]
fn installments_require_issuer_objects() {
    assert!(serde_json::from_str::<Issuer>(r#"[7,"Synthetic issuer"]"#).is_err());
}

#[test]
fn installments_require_plan_objects() {
    for positional in [
        "[2,null,null,null,null,1000,500,null]",
        "[2,null,null,null,null,0,2000,1000,500,null]",
    ] {
        assert!(serde_json::from_str::<PayerCost>(positional).is_err());
    }
}

#[tokio::test]
async fn installments_reject_invalid_prefix_and_zero_before_io() {
    for value in [
        "",
        "12",
        "12345x",
        "1234567",
        "00000001",
        "0000000000000000",
    ] {
        assert!(value.parse::<Bin>().is_err());
    }
    let (client, mut rx) = mock(500, "");
    let query = Query::new(id("visa"), "0.00".parse().unwrap());
    assert!(matches!(
        client.installments().get(&query).await,
        Err(Error::InvalidInput(_))
    ));
    assert!(rx.try_recv().is_err());
}

#[tokio::test]
async fn terminals_list_filters_page_and_unknown_state() {
    let (client, rx) = mock(
        200,
        r#"{"data":{"terminals":[{"id":"EXAMPLE__01","pos_id":8,"store_id":"7","operating_mode":"FUTURE_MODE"}]},"paging":{"total":4,"offset":3,"limit":10}}"#,
    );
    let list = List {
        limit: Some(10),
        offset: Some(3),
        store_id: Some(id("7")),
        pos_id: Some(id("8")),
    };
    let page = client.terminals().list(&list).await.unwrap();
    check(
        &rx.await.unwrap(),
        "GET",
        "/terminals/v1/list?limit=10&offset=3&store_id=7&pos_id=8",
        false,
    );
    assert_eq!(page.paging.unwrap().total, 4);
    let terminal = &page.data.terminals[0];
    assert_eq!(terminal.pos_id.as_ref().unwrap().as_str(), "8");
    assert_eq!(terminal.operating_mode, "FUTURE_MODE");
    assert!(!format!("{terminal:?}").contains("EXAMPLE"));
}

#[tokio::test]
async fn terminals_setup_batch_and_confirmed_modes() {
    let (client, rx) = mock(
        200,
        r#"{"terminals":[{"id":"EXAMPLE__01","operating_mode":"PDV"},{"id":"EXAMPLE__02","operating_mode":"SELF_SERVICE"}]}"#,
    );
    let changes = [
        Setup {
            id: id("EXAMPLE__01"),
            operating_mode: Mode::Pdv,
        },
        Setup {
            id: id("EXAMPLE__02"),
            operating_mode: Mode::SelfService,
        },
        Setup {
            id: id("EXAMPLE__03"),
            operating_mode: Mode::Standalone,
        },
    ];
    let updated = client.terminals().setup(&changes).await.unwrap();
    let req = rx.await.unwrap();
    check(&req, "PATCH", "/terminals/v1/setup", false);
    assert_eq!(
        serde_json::from_str::<Value>(&req.body).unwrap(),
        json!({"terminals":[
            {"id":"EXAMPLE__01","operating_mode":"PDV"},
            {"id":"EXAMPLE__02","operating_mode":"SELF_SERVICE"},
            {"id":"EXAMPLE__03","operating_mode":"STANDALONE"}
        ]})
    );
    assert_eq!(updated.terminals.len(), 2);
    assert_eq!(updated.terminals[1].operating_mode, "SELF_SERVICE");
}

#[tokio::test]
async fn terminals_create_print_custom_and_image() {
    let custom = format!("{{center}}{}{{/center}}", "fixture".repeat(15));
    let png_header = b"\x89PNG\r\n\x1a\n";
    let cases = [
        (
            "custom",
            Print::custom(id("EXAMPLE__01"), "ticket_01", &custom).unwrap(),
            custom.as_str(),
        ),
        (
            "image",
            Print::image(id("EXAMPLE__01"), "ticket_01", png_header).unwrap(),
            "iVBORw0KGgo=",
        ),
    ];
    for (subtype, request, content) in cases {
        let (client, rx) = mock(
            201,
            r#"{"id":"action-1","type":"print","status":"created"}"#,
        );
        let action = client
            .terminals()
            .create_action(&request, &key())
            .await
            .unwrap();
        let req = rx.await.unwrap();
        check(&req, "POST", "/terminals/v1/actions", true);
        assert_eq!(
            serde_json::from_str::<Value>(&req.body).unwrap(),
            json!({
                "type":"print","external_reference":"ticket_01",
                "config":{"point":{"terminal_id":"EXAMPLE__01","subtype":subtype}},
                "content":content
            })
        );
        assert_eq!(action.id.as_str(), "action-1");
        assert!(!format!("{request:?}").contains(content));
    }
}

#[tokio::test]
async fn terminals_get_action_open_status_and_cancel_bodyless() {
    let (client, rx) = mock(
        200,
        r#"{"id":"action-1","type":"print","status":"awaiting_device","config":{"point":{"terminal_id":"EXAMPLE__01","subtype":"custom"}},"created_date":"date"}"#,
    );
    let action = client
        .terminals()
        .get_action(&id("action-1"))
        .await
        .unwrap();
    check(
        &rx.await.unwrap(),
        "GET",
        "/terminals/v1/actions/action-1",
        false,
    );
    assert_eq!(action.status, "awaiting_device");
    assert_eq!(
        action.config.unwrap().point.terminal_id.as_str(),
        "EXAMPLE__01"
    );
    let (client, rx) = mock(200, "");
    client
        .terminals()
        .cancel_action(&id("action-2"), &key())
        .await
        .unwrap();
    let req = rx.await.unwrap();
    check(&req, "POST", "/terminals/v1/actions/action-2/cancel", true);
    assert!(req.body.is_empty());
}

#[tokio::test]
async fn terminals_invalid_print_and_setup_fail_closed() {
    let (client, mut rx) = mock(500, "");
    assert!(Print::custom(id("EXAMPLE__01"), "ticket", "{b}short{/b}").is_err());
    assert!(Print::custom(id("EXAMPLE__01"), "ticket", &"x".repeat(100)).is_err());
    assert!(Print::image(id("EXAMPLE__01"), "ticket", b"not an image").is_err());
    let list = List {
        limit: Some(51),
        ..Default::default()
    };
    assert!(matches!(
        client.terminals().list(&list).await,
        Err(Error::InvalidInput(_))
    ));
    assert!(matches!(
        client.terminals().setup(&[]).await,
        Err(Error::InvalidInput(_))
    ));
    let changes = [
        Setup {
            id: id("EXAMPLE__01"),
            operating_mode: Mode::Standalone,
        },
        Setup {
            id: id("EXAMPLE__01"),
            operating_mode: Mode::Pdv,
        },
    ];
    assert!(matches!(
        client.terminals().setup(&changes).await,
        Err(Error::InvalidInput(_))
    ));
    assert!(rx.try_recv().is_err());
}
