mod common;

use std::time::Duration;

use cobrizo::qr::{
    CreateOrder, Discount, DiscountMethod, Hours, Item, Location, Mode, OperatingMode, Refund,
    RegisterRequest, RegisterSearch, RegisterUpdate, StoreRef, StoreRequest, StoreUpdate, Weekday,
};
use cobrizo::{Amount, Error, Id, IdempotencyKey};
use common::{Request, mock};
use serde_json::{Value, json};

fn key() -> IdempotencyKey {
    "intent-1".parse().unwrap()
}

fn id(value: &str) -> Id {
    value.parse().unwrap()
}

fn amount(value: &str) -> Amount {
    value.parse().unwrap()
}

fn check(req: &Request, method: &str, path: &str, keyed: bool) {
    assert_eq!(req.method, method);
    assert_eq!(req.target, path);
    assert_eq!(req.headers["authorization"], "Bearer fixture");
    assert_eq!(
        req.headers.get("x-idempotency-key").map(String::as_str),
        keyed.then_some("intent-1")
    );
}

fn body(req: &Request) -> Value {
    serde_json::from_str(&req.body).unwrap()
}

fn order(mode: Mode) -> CreateOrder {
    CreateOrder::new(
        "intent_1",
        "POS123",
        mode,
        vec![
            Item::new("Item", amount("24.99"), 2, "unit"),
            Item::new("Extra", amount("0.02"), 1, "unit"),
        ],
    )
    .unwrap()
}

#[tokio::test]
async fn qr_create_modes_and_single_payment() {
    for (mode, name) in [
        (Mode::Static, "static"),
        (Mode::Dynamic, "dynamic"),
        (Mode::Hybrid, "hybrid"),
    ] {
        let response = if mode == Mode::Static {
            r#"{"id":"ORD1","type":"qr","status":"created","transactions":{"payments":[{"id":"PAY1","amount":"50.00","status":"created"}]}}"#
        } else {
            r#"{"id":"ORD1","type":"qr","status":"created","type_response":{"qr_data":"case-sensitive-Payload"},"transactions":{"payments":[{"id":"PAY1","amount":"50.00","status":"created"}]}}"#
        };
        let (client, rx) = mock(201, response);
        let mut draft = order(mode);
        draft.expiration_time = Some(Duration::from_secs(960));
        let created = client.qr().create(&draft, &key()).await.unwrap();
        let req = rx.await.unwrap();
        check(&req, "POST", "/v1/orders", true);
        assert_eq!(
            body(&req),
            json!({
                "type":"qr","external_reference":"intent_1","total_amount":"50.00",
                "expiration_time":"PT960S","config":{"qr":{"external_pos_id":"POS123","mode":name}},
                "transactions":{"payments":[{"amount":"50.00"}]},
                "items":[{"title":"Item","unit_price":"24.99","quantity":2,"unit_measure":"unit"},
                 {"title":"Extra","unit_price":"0.02","quantity":1,"unit_measure":"unit"}]
            })
        );
        assert_eq!(created.id.as_str(), "ORD1");
        assert_eq!(created.transactions.payments[0].id.as_str(), "PAY1");
        assert_eq!(
            created.qr_data(),
            (mode != Mode::Static).then_some("case-sensitive-Payload")
        );
        assert!(!format!("{created:?}").contains("Payload"));
        assert!(!format!("{draft:?}").contains("intent_1"));
    }
}

#[tokio::test]
async fn qr_get_authenticates_and_preserves_unknown_states() {
    let (client, rx) = mock(
        200,
        r#"{"id":"ORD1","type":"qr","status":"investigating","currency":"ARS","country_code":"ARG","user_id":42,"external_reference":"intent_1","total_amount":"9007199254740993.01","config":{"qr":{"external_pos_id":"POS123","mode":"hybrid"}},"transactions":{"payments":[{"id":"PAY1","status":"delayed","amount":"9007199254740993.01","reference_id":"payment-ref"}]}}"#,
    );
    let found = client.qr().get(&id("ORD1")).await.unwrap();
    check(&rx.await.unwrap(), "GET", "/v1/orders/ORD1", false);
    assert_eq!(found.status, "investigating");
    assert_eq!(found.currency.unwrap().as_str(), "ARS");
    assert_eq!(found.user_id.unwrap().as_str(), "42");
    assert_eq!(found.config.unwrap().qr.external_pos_id, "POS123");
    assert_eq!(found.total_amount.unwrap().as_str(), "9007199254740993.01");
    assert_eq!(found.transactions.payments[0].status, "delayed");
}

#[tokio::test]
async fn qr_cancel_is_bodyless_and_surfaces_conflicts() {
    let (client, rx) = mock(200, r#"{"id":"ORD1","status":"canceled"}"#);
    let result = client.qr().cancel(&id("ORD1"), &key()).await.unwrap();
    assert_eq!(result.status, "canceled");
    let req = rx.await.unwrap();
    check(&req, "POST", "/v1/orders/ORD1/cancel", true);
    assert!(req.body.is_empty());
    let (client, _rx) = mock(
        409,
        r#"{"message":"private-detail","error":"order_conflict"}"#,
    );
    let err = client.qr().cancel(&id("ORD1"), &key()).await.unwrap_err();
    assert!(!format!("{err:?} {err}").contains("private-detail"));
}

#[tokio::test]
async fn qr_full_refund_omits_body() {
    let (client, rx) = mock(
        201,
        r#"{"id":"ORD1","status":"refunded","transactions":{"refunds":[{"id":"REF1","transaction_id":"PAY1","amount":"50.00","status":"processed"}]}}"#,
    );
    let result = client
        .qr()
        .refund(&id("ORD1"), &Refund::Full, &key())
        .await
        .unwrap();
    let req = rx.await.unwrap();
    check(&req, "POST", "/v1/orders/ORD1/refund", true);
    assert!(req.body.is_empty());
    assert_eq!(result.status, "refunded");
    assert_eq!(
        result.transactions.refunds[0].transaction_id.as_str(),
        "PAY1"
    );
}

#[tokio::test]
async fn qr_partial_refund_targets_one_payment() {
    let (client, rx) = mock(
        201,
        r#"{"id":"ORD1","status":"processed","status_detail":"partially_refunded","transactions":{"refunds":[{"id":"REF1","transaction_id":"PAY1","amount":"0.01","status":"pending"}]}}"#,
    );
    let refund = Refund::Partial {
        payment_id: id("PAY1"),
        amount: amount("0.01"),
    };
    let result = client
        .qr()
        .refund(&id("ORD1"), &refund, &key())
        .await
        .unwrap();
    let req = rx.await.unwrap();
    check(&req, "POST", "/v1/orders/ORD1/refund", true);
    assert_eq!(
        body(&req),
        json!({"transactions":[{"id":"PAY1","amount":"0.01"}]})
    );
    assert_eq!(result.status, "processed");
    assert_eq!(result.status_detail.as_deref(), Some("partially_refunded"));
    assert_eq!(result.transactions.refunds[0].status, "pending");
    assert_eq!(result.transactions.refunds[0].amount.as_str(), "0.01");
}

#[tokio::test]
async fn qr_invalid_inputs_fail_before_transport() {
    let (client, mut rx) = mock(500, "");
    for invalid in ["0", "0.00", "0.001"] {
        let refund = Refund::Partial {
            payment_id: id("PAY1"),
            amount: amount(invalid),
        };
        assert!(matches!(
            client.qr().refund(&id("ORD1"), &refund, &key()).await,
            Err(Error::InvalidInput(_))
        ));
    }
    for seconds in [29, 12_960_001] {
        let mut draft = order(Mode::Hybrid);
        draft.expiration_time = Some(Duration::from_secs(seconds));
        assert!(matches!(
            client.qr().create(&draft, &key()).await,
            Err(Error::InvalidInput(_))
        ));
    }
    let mut item = Item::new("Item", amount("1.00"), 1, "unit");
    item.external_categories.push(id("device"));
    let mut draft = CreateOrder::new("ref", "POS", Mode::Static, vec![item]).unwrap();
    draft.discounts.push(Discount {
        method: DiscountMethod::AccountMoney,
        new_total_amount: amount("0.98"),
    });
    assert!(matches!(
        client.qr().create(&draft, &key()).await,
        Err(Error::InvalidInput(_))
    ));
    assert!(rx.try_recv().is_err());
}

#[test]
fn qr_exact_totals_and_limits() {
    let item = Item::new("Item", amount("9007199254740993.01"), 2, "unit");
    let draft = CreateOrder::new("ref", "POS", Mode::Static, vec![item.clone()]).unwrap();
    assert_eq!(draft.total_amount().as_str(), "18014398509481986.02");
    for (reference, pos) in [("ref?", "POS"), ("", "POS"), ("ref", "A-B"), ("ref", "")] {
        assert!(CreateOrder::new(reference, pos, Mode::Static, vec![item.clone()]).is_err());
    }
    assert!(CreateOrder::new("ref", "POS", Mode::Static, vec![]).is_err());
    assert!(CreateOrder::new("ref", "POS", Mode::Static, vec![item; 11]).is_err());
}

#[tokio::test]
async fn ten_qr_lines_can_contain_eleven_units_and_four_wallet_prices() {
    let items = (1..=10)
        .map(|n| {
            Item::new(
                format!("Item {n}"),
                amount(&format!("100.{n:02}")),
                if n == 1 { 2 } else { 1 },
                "unit",
            )
        })
        .collect();
    let mut draft = CreateOrder::new("cart", "POS", Mode::Dynamic, items).unwrap();
    draft.discounts = [
        (DiscountMethod::AccountMoney, "1000.01"),
        (DiscountMethod::CreditCard, "1000.02"),
        (DiscountMethod::DebitCard, "1000.03"),
        (DiscountMethod::PrepaidCard, "1000.04"),
    ]
    .map(|(method, price)| Discount {
        method,
        new_total_amount: amount(price),
    })
    .into();

    let (client, rx) = mock(201, r#"{"id":"ORD1","status":"created"}"#);
    client.qr().create(&draft, &key()).await.unwrap();
    let data = body(&rx.await.unwrap());
    let lines = data["items"].as_array().unwrap();
    assert_eq!(lines.len(), 10);
    for (n, line) in (1..=10).zip(lines) {
        assert_eq!(line["title"], format!("Item {n}"));
        assert_eq!(line["unit_price"], format!("100.{n:02}"));
        assert_eq!(line["unit_measure"], "unit");
        assert_eq!(line["quantity"], if n == 1 { 2 } else { 1 });
    }
    assert_eq!(data["total_amount"], "1100.56");
    assert_eq!(
        data["transactions"]["payments"],
        json!([{"amount":"1100.56"}])
    );
    assert_eq!(
        data["discounts"]["payment_methods"],
        json!([
            {"type":"account_money","new_total_amount":"1000.01"},
            {"type":"credit_card","new_total_amount":"1000.02"},
            {"type":"debit_card","new_total_amount":"1000.03"},
            {"type":"prepaid_card","new_total_amount":"1000.04"}
        ])
    );
}

#[test]
fn qr_rejects_invalid_precision_and_checked_arithmetic_overflow() {
    let line = |price, quantity| Item::new("Item", amount(price), quantity, "unit");
    let maximum = format!("{}.{:02}", u128::MAX / 100, u128::MAX % 100);
    let valid = CreateOrder::new("cart", "POS", Mode::Dynamic, vec![line(&maximum, 1)]).unwrap();
    assert_eq!(valid.total_amount().as_str(), maximum);
    for items in [
        vec![line("1.00", 0), line("1", 1)],
        vec![line("1.0", 1)],
        vec![line("1.001", 1)],
        vec![line("0.00", 1)],
        vec![line(&maximum, 2)],
        vec![line(&maximum, 1), line("0.01", 1)],
    ] {
        assert!(matches!(
            CreateOrder::new("cart", "POS", Mode::Dynamic, items),
            Err(Error::InvalidInput(_))
        ));
    }
}

fn store_request() -> StoreRequest {
    StoreRequest {
        name: "Fixture".into(),
        external_id: "STORE01".into(),
        business_hours: [(
            Weekday::Monday,
            vec![Hours {
                open: "09:00".into(),
                close: "18:00".into(),
            }],
        )]
        .into(),
        location: Location {
            street_number: "003".into(),
            street_name: "Example".into(),
            city_name: "Sample".into(),
            state_name: "Sample".into(),
            latitude: -30.3,
            longitude: -64.1,
            reference: None,
        },
    }
}

#[tokio::test]
async fn qr_store_creation_and_lookup() {
    let (client, rx) = mock(
        201,
        r#"{"id":7,"external_id":"STORE01","location":{"address_line":"Example 003"}}"#,
    );
    let store = client
        .qr()
        .create_store(&id("42"), &store_request())
        .await
        .unwrap();
    let req = rx.await.unwrap();
    check(&req, "POST", "/users/42/stores", false);
    assert_eq!(
        body(&req),
        json!({
            "name":"Fixture","external_id":"STORE01","business_hours":{"monday":[{"open":"09:00","close":"18:00"}]},
            "location":{"street_number":"003","street_name":"Example","city_name":"Sample","state_name":"Sample","latitude":-30.3,"longitude":-64.1}
        })
    );
    assert_eq!(store.id.as_str(), "7");
    let (client, rx) = mock(200, r#"{"id":"7","date_creation":"date","name":"Fixture"}"#);
    let result = client.qr().get_store(&store.id).await.unwrap();
    check(&rx.await.unwrap(), "GET", "/stores/7", false);
    assert_eq!(result.created_at(), Some("date"));
    let (client, rx) = mock(
        200,
        r#"{"paging":{"total":1,"limit":30,"offset":0},"results":[{"id":"7","name":"Fixture"}]}"#,
    );
    let result = client
        .qr()
        .search_stores(&id("42"), Some("STORE01"))
        .await
        .unwrap();
    check(
        &rx.await.unwrap(),
        "GET",
        "/users/42/stores/search?external_id=STORE01",
        false,
    );
    assert_eq!(result.results[0].id.as_str(), "7");
    assert_eq!(result.paging.total, 1);
}

#[tokio::test]
async fn qr_store_update_and_delete() {
    let (client, rx) = mock(200, r#"{"id":7,"name":"Updated"}"#);
    let update = StoreUpdate {
        name: Some("Updated".into()),
        ..Default::default()
    };
    let result = client
        .qr()
        .update_store(&id("42"), &id("7"), &update)
        .await
        .unwrap();
    let req = rx.await.unwrap();
    check(&req, "PUT", "/users/42/stores/7", false);
    assert_eq!(body(&req), json!({"name":"Updated"}));
    assert_eq!(result.name.as_deref(), Some("Updated"));
    let (client, rx) = mock(200, r#"{"store":7,"user":42}"#);
    let deleted = client.qr().delete_store(&id("42"), &id("7")).await.unwrap();
    check(&rx.await.unwrap(), "DELETE", "/users/42/stores/7", false);
    assert_eq!(deleted.store.as_str(), "7");
    assert_eq!(deleted.user.as_str(), "42");
}

#[tokio::test]
async fn qr_register_creation_and_lookup() {
    let (client, rx) = mock(
        201,
        r#"{"id":9,"status":"active","store_id":"7","qr_response":{"qr_code":"private-payload","image":"https://example.invalid/qr.png"}}"#,
    );
    let new = RegisterRequest::new(StoreRef::Id(id("7")), "POS123", OperatingMode::Pdv);
    let created = client.qr().create_register(&new, &key()).await.unwrap();
    let req = rx.await.unwrap();
    check(&req, "POST", "/v2/pos", true);
    assert_eq!(
        body(&req),
        json!({"store_id":"7","external_id":"POS123","config":{"qr":{"operating_mode":"pdv"}}})
    );
    assert!(!format!("{created:?}").contains("payload"));
    assert_eq!(
        created.qr_response.unwrap().qr_code.as_deref(),
        Some("private-payload")
    );
    let (client, rx) = mock(200, r#"{"id":9,"status":"new_status"}"#);
    let result = client.qr().get_register(&created.id).await.unwrap();
    check(&rx.await.unwrap(), "GET", "/v2/pos/9", false);
    assert_eq!(result.status.as_deref(), Some("new_status"));
    let (client, rx) = mock(
        200,
        r#"{"paging":{"total":1,"offset":0,"limit":3},"data":[{"id":9,"external_id":"POS123"}]}"#,
    );
    let search = RegisterSearch {
        external_id: Some("POS123".into()),
        limit: Some(3),
        ..Default::default()
    };
    let result = client.qr().search_registers(&search).await.unwrap();
    check(
        &rx.await.unwrap(),
        "GET",
        "/v2/pos?external_id=POS123&limit=3",
        false,
    );
    assert_eq!(result.data[0].id.as_str(), "9");
    assert_eq!(result.paging.limit, 3);
}

#[tokio::test]
async fn qr_register_update_and_delete() {
    let (client, rx) = mock(200, r#"{"id":9,"name":"New Name"}"#);
    let mut patch = RegisterUpdate::new(StoreRef::External("STORE01".into()));
    patch.name = Some("New Name".into());
    let updated = client
        .qr()
        .update_register(&id("9"), &patch, &key())
        .await
        .unwrap();
    let req = rx.await.unwrap();
    check(&req, "PATCH", "/v2/pos/9", true);
    assert_eq!(
        body(&req),
        json!({"external_store_id":"STORE01","name":"New Name"})
    );
    assert_eq!(updated.name.as_deref(), Some("New Name"));
    for status in [204, 200] {
        let (client, rx) = mock(status, "");
        client.qr().delete_register(&id("9"), &key()).await.unwrap();
        check(&rx.await.unwrap(), "DELETE", "/v2/pos/9", true);
    }
}

#[tokio::test]
async fn qr_invalid_location_and_register_limits() {
    let (client, mut rx) = mock(500, "");
    let mut new = store_request();
    new.location.latitude = f64::NAN;
    assert!(matches!(
        client.qr().create_store(&id("42"), &new).await,
        Err(Error::InvalidInput(_))
    ));
    let search = RegisterSearch {
        limit: Some(31),
        ..Default::default()
    };
    assert!(matches!(
        client.qr().search_registers(&search).await,
        Err(Error::InvalidInput(_))
    ));
    let new = RegisterRequest::new(StoreRef::Id(id("7")), "POS123", OperatingMode::Pdv);
    let long = "a".repeat(65).parse().unwrap();
    assert!(matches!(
        client.qr().create_register(&new, &long).await,
        Err(Error::InvalidInput(_))
    ));
    assert!(rx.try_recv().is_err());
}

#[tokio::test]
async fn qr_store_reference_accepts_published_search_wrapper_and_both_dates() {
    let (client, rx) = mock(
        200,
        r#"[{"paging":{"total":1,"limit":30,"offset":0},"results":[{"id":7,"date_created":"first","date_creation":"second","location":{"latitude":-30.4,"longitude":-64.4}}]}]"#,
    );
    let page = client.qr().search_stores(&id("42"), None).await.unwrap();
    check(&rx.await.unwrap(), "GET", "/users/42/stores/search", false);
    assert_eq!(page.results[0].created_at(), Some("first"));
    assert_eq!(page.results[0].date_creation.as_deref(), Some("second"));
}

#[tokio::test]
async fn qr_register_store_filter_and_mode_constraints() {
    let (client, rx) = mock(
        200,
        r#"{"paging":{"total":0,"offset":2,"limit":30},"data":[]}"#,
    );
    let filter = RegisterSearch {
        store: Some(StoreRef::Id(id("7"))),
        offset: Some(2),
        ..Default::default()
    };
    let page = client.qr().search_registers(&filter).await.unwrap();
    check(
        &rx.await.unwrap(),
        "GET",
        "/v2/pos?store_id=7&offset=2",
        false,
    );
    assert!(page.data.is_empty());
    let (client, mut rx) = mock(500, "");
    let mut setup = RegisterRequest::new(StoreRef::Id(id("7")), "POS123", OperatingMode::Pdv);
    setup.config.url = Some("https://example.invalid".into());
    assert!(matches!(
        client.qr().create_register(&setup, &key()).await,
        Err(Error::InvalidInput(_))
    ));
    setup.config.operating_mode = OperatingMode::Unattended;
    setup.config.url = Some("http://example.invalid".into());
    assert!(matches!(
        client.qr().create_register(&setup, &key()).await,
        Err(Error::InvalidInput(_))
    ));
    setup.config.operating_mode = OperatingMode::SelfService;
    setup.config.url = Some("https://example.invalid".into());
    assert!(matches!(
        client.qr().create_register(&setup, &key()).await,
        Err(Error::InvalidInput(_))
    ));
    assert!(rx.try_recv().is_err());
}

#[tokio::test]
async fn qr_discounts_and_categories_use_distinct_envelopes() {
    let (client, rx) = mock(201, r#"{"id":"ORD1","status":"created"}"#);
    let mut draft = order(Mode::Static);
    draft.discounts.push(Discount {
        method: DiscountMethod::AccountMoney,
        new_total_amount: amount("45.00"),
    });
    client.qr().create(&draft, &key()).await.unwrap();
    assert_eq!(
        body(&rx.await.unwrap())["discounts"],
        json!({"payment_methods":[{"type":"account_money","new_total_amount":"45.00"}]})
    );
    let (client, rx) = mock(201, r#"{"id":"ORD2","status":"created"}"#);
    let mut item = Item::new("Item", amount("10"), 2, "unit");
    item.external_categories.push(id("device"));
    let draft = CreateOrder::new("ref", "POS", Mode::Static, vec![item]).unwrap();
    client.qr().create(&draft, &key()).await.unwrap();
    let data = body(&rx.await.unwrap());
    assert_eq!(
        data["items"][0]["external_categories"],
        json!([{"id":"device"}])
    );
    assert!(data.get("discounts").is_none());
}

#[tokio::test]
async fn qr_get_reconciliation_fields() {
    let (client, _rx) = mock(
        200,
        r#"{
        "id":"ORD2","type":"qr","status":"processed","status_detail":"processed",
        "integration_data":{"application_id":"21","sponsor":{"id":9}},
        "items":[{"title":"Item","unit_price":"25.00","quantity":2,"unit_measure":"unit","external_categories":[{"id":"food"}]}],
        "discounts":{"payment_methods":[{"type":"account_money","new_total_amount":"45.00"}]},
        "transactions":{"payments":[{
          "id":"PAY2","status":"processed","status_detail":"accredited","amount":"50.00",
          "paid_amount":"45.00","refunded_amount":"0.00",
          "payment_method":{"type":"account_money","installments":1,"id":"account_money"},
          "discounts":{"type":"account_money"}
        }]}
    }"#,
    );
    let found = client.qr().get(&id("ORD2")).await.unwrap();
    assert_eq!(
        found
            .integration_data
            .unwrap()
            .application_id
            .unwrap()
            .as_str(),
        "21"
    );
    assert_eq!(found.items[0].quantity, 2);
    assert_eq!(
        found.discounts.unwrap().payment_methods[0]
            .new_total_amount
            .as_str(),
        "45.00"
    );
    let payment = &found.transactions.payments[0];
    assert_eq!(payment.paid_amount.as_ref().unwrap().as_str(), "45.00");
    assert_eq!(
        payment.payment_method.as_ref().unwrap().installments,
        Some(1)
    );
    assert_eq!(payment.discounts[0].kind, "account_money");
    assert!(!format!("{payment:?}").contains("45.00"));
}

fn stationery_cart() -> CreateOrder {
    CreateOrder::new(
        "cart_1",
        "POS123",
        Mode::Dynamic,
        vec![
            Item::new("Lápiz", amount("150.00"), 2, "unit"),
            Item::new("Regla", amount("300.00"), 1, "unit"),
            Item::new("Cuaderno", amount("900.00"), 1, "unit"),
        ],
    )
    .unwrap()
}

fn check_stationery_cart(cart: &Value) {
    assert_eq!(
        cart["items"],
        json!([
            {"title":"Lápiz","quantity":2,"unit_price":"150.00","unit_measure":"unit"},
            {"title":"Regla","quantity":1,"unit_price":"300.00","unit_measure":"unit"},
            {"title":"Cuaderno","quantity":1,"unit_price":"900.00","unit_measure":"unit"}
        ])
    );
    assert_eq!(
        cart["transactions"]["payments"],
        json!([{"amount":"1500.00"}])
    );
    assert_eq!(cart["total_amount"], "1500.00");
}

#[tokio::test]
async fn qr_hybrid_ticket_and_service_charge() {
    let items = vec![
        Item::new("Entrada General", amount("7000.00"), 2, "unit"),
        Item::new("Cargo por servicio", amount("1500.00"), 1, "unit"),
    ];
    let mut draft = CreateOrder::new("PEDIDO-1045", "SUC01CAJA01", Mode::Hybrid, items).unwrap();
    draft.description = Some("Compra en local".into());
    let expected = json!({
        "type":"qr", "external_reference":"PEDIDO-1045", "description":"Compra en local",
        "config":{"qr":{"external_pos_id":"SUC01CAJA01","mode":"hybrid"}},
        "items":[
            {"title":"Entrada General","unit_price":"7000.00","quantity":2,"unit_measure":"unit"},
            {"title":"Cargo por servicio","unit_price":"1500.00","quantity":1,"unit_measure":"unit"}
        ],
        "total_amount":"15500.00",
        "transactions":{"payments":[{"amount":"15500.00"}]}
    });
    let (client, sent) = mock(
        201,
        r#"{
            "id":"ORD1","type":"qr","status":"created","type_response":{"qr_data":"fixture"},
            "transactions":{"payments":[{"id":"PAY1","status":"created","amount":"15500.00"}]}
        }"#,
    );
    let created = client.qr().create(&draft, &key()).await.unwrap();
    let request = sent.await.unwrap();
    check(&request, "POST", "/v1/orders", true);
    assert_eq!(body(&request), expected);
    assert_eq!(created.qr_data(), Some("fixture"));

    // The order-specific QR can be absent on retrieval. The cart is independent.
    let response = json!({
        "id":"ORD1","type":"qr","status":"created","currency":"ARS",
        "external_reference":"PEDIDO-1045","description":"Compra en local",
        "config":expected["config"],"items":expected["items"],"total_amount":"15500.00",
        "transactions":{"payments":[{"id":"PAY1","status":"created","amount":"15500.00"}]}
    });
    let (client, sent) = mock(200, &response.to_string());
    let found = client.qr().get(&created.id).await.unwrap();
    check(&sent.await.unwrap(), "GET", "/v1/orders/ORD1", false);
    assert_eq!(found.id, created.id);
    assert_eq!(found.external_reference.as_deref(), Some("PEDIDO-1045"));
    assert_eq!(found.description.as_deref(), Some("Compra en local"));
    let qr = &found.config.as_ref().unwrap().qr;
    assert_eq!(qr.mode.as_deref(), Some("hybrid"));
    assert_eq!(qr.external_pos_id, "SUC01CAJA01");
    assert_eq!(
        serde_json::to_value(&found.items).unwrap(),
        expected["items"]
    );
    assert_eq!(found.currency.as_ref().unwrap().as_str(), "ARS");
    assert_eq!(found.total_amount.as_ref(), Some(draft.total_amount()));
    for order in [&created, &found] {
        assert_eq!(order.status, "created");
        let [payment] = order.transactions.payments.as_slice() else {
            panic!("the service charge belongs in the cart, expected one payment");
        };
        assert_eq!(payment.id.as_str(), "PAY1");
        assert_eq!(payment.status, "created");
        assert_eq!(&payment.amount, draft.total_amount());
    }
}

#[tokio::test]
async fn qr_cart_needs_no_order_description() {
    let draft = stationery_cart();
    let (client, sent) = mock(
        201,
        r#"{"id":"ORD1","status":"created","type_response":{"qr_data":"unmodified"}}"#,
    );
    let created = client.qr().create(&draft, &key()).await.unwrap();
    let req = sent.await.unwrap();
    check(&req, "POST", "/v1/orders", true);
    let cart = body(&req);
    assert!(cart.get("description").is_none());
    assert!(cart.get("title").is_none());
    check_stationery_cart(&cart);
    assert!(created.description.is_none());
    assert_eq!(created.qr_data(), Some("unmodified"));

    let response = json!({
        "id": "ORD1", "type": "qr", "status": "created",
        "items": cart["items"], "total_amount": "1500.00"
    });
    let (client, sent) = mock(200, &response.to_string());
    let found = client.qr().get(&created.id).await.unwrap();
    check(&sent.await.unwrap(), "GET", "/v1/orders/ORD1", false);
    assert!(found.description.is_none());
    assert_eq!(serde_json::to_value(&found.items).unwrap(), cart["items"]);
}

#[tokio::test]
async fn qr_description_preserves_line_breaks_on_create_and_get() {
    let mut draft = stationery_cart();
    let description = "Kit escolar\n2 lápices · $300\n1 regla · $300\n1 cuaderno · $900";
    draft.description = Some(description.into());
    let response = r#"{
        "id":"ORD1","status":"created","type_response":{"qr_data":"unmodified"},
        "description":"Kit escolar\n2 lápices · $300\n1 regla · $300\n1 cuaderno · $900"
    }"#;
    let (client, sent) = mock(201, response);
    let created = client.qr().create(&draft, &key()).await.unwrap();
    let req = sent.await.unwrap();
    check(&req, "POST", "/v1/orders", true);
    let cart = body(&req);
    assert_eq!(cart["description"], description);
    check_stationery_cart(&cart);
    assert_eq!(created.description.as_deref(), Some(description));
    assert_eq!(created.qr_data(), Some("unmodified"));

    let (client, sent) = mock(200, response);
    let found = client.qr().get(&created.id).await.unwrap();
    check(&sent.await.unwrap(), "GET", "/v1/orders/ORD1", false);
    assert_eq!(found.description.as_deref(), Some(description));
}

#[tokio::test]
async fn qr_summary_keeps_the_priced_cart_and_payment_reference_separate() {
    let summary = "2 lápices, 1 regla, 1 cuaderno";
    let mut draft = stationery_cart();
    draft.description = Some(summary.into());
    let (client, sent) = mock(
        201,
        r#"{"id":"ORD1","status":"created","type_response":{"qr_data":"unmodified"}}"#,
    );
    let created = client.qr().create(&draft, &key()).await.unwrap();
    let req = sent.await.unwrap();
    check(&req, "POST", "/v1/orders", true);
    let cart = body(&req);
    assert_eq!(cart["description"], summary);
    check_stationery_cart(&cart);
    assert_eq!(created.qr_data(), Some("unmodified"));

    let (client, sent) = mock(
        200,
        r#"{
        "id":"ORD1","status":"processed","status_detail":"accredited",
        "external_reference":"cart_1","total_amount":"1500.00","total_paid_amount":"1500.00",
        "transactions":{"payments":[{"id":"PAY1","status":"processed",
        "status_detail":"accredited","amount":"1500.00","paid_amount":"1500.00","reference_id":"006789"}]}
    }"#,
    );
    let receipt = client.qr().get(&created.id).await.unwrap();
    check(&sent.await.unwrap(), "GET", "/v1/orders/ORD1", false);
    assert_eq!(receipt.external_reference.as_deref(), Some("cart_1"));
    assert_eq!(receipt.status_detail.as_deref(), Some("accredited"));
    let [payment] = receipt.transactions.payments.as_slice() else {
        panic!("expected one payment")
    };
    assert_eq!(payment.id.as_str(), "PAY1");
    assert_eq!(payment.reference_id.as_ref().unwrap().as_str(), "006789");
}
