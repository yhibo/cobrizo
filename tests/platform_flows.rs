//! Platform flows on isolated loopback servers with synthetic IDs and data.
mod common;
#[path = "common/sequence.rs"]
mod sequence;

use cobrizo::{
    Error, Failure, Field, IdempotencyKey, Options, advanced_payment, chargeback,
    disbursement_refund, oauth, order, point, terminals,
};
use common::Request;
use serde_json::{Value, json};

fn key(label: &str) -> IdempotencyKey {
    label.parse().unwrap()
}

#[track_caller]
fn check(req: &Request, method: &str, target: &str, intent: Option<&str>, body: Option<Value>) {
    assert_eq!(req.method, method);
    let split = |url: &str| {
        let (path, query) = url.split_once('?').unwrap_or((url, ""));
        let mut fields: Vec<_> = query.split('&').collect();
        fields.sort_unstable();
        (path.to_owned(), fields.join("&"))
    };
    assert_eq!(split(&req.target), split(target));
    let header = |name: &str| req.headers.get(name).map(String::as_str);
    assert_eq!(
        header("authorization"),
        (target != "/oauth/token").then_some("Bearer fixture")
    );
    assert_eq!(header("x-idempotency-key"), intent);
    if !target.starts_with("/v1/chargebacks/") {
        assert_eq!(header("x-caller-id"), None);
    }
    if let Some(body) = body {
        assert_eq!(serde_json::from_str::<Value>(&req.body).unwrap(), body);
    } else {
        assert!(req.body.is_empty());
    }
}

#[track_caller]
fn read(req: &Request, target: &str) {
    check(req, "GET", target, None, None);
}

#[track_caller]
fn single<T>(items: Option<&[T]>) -> &T {
    let Some([item]) = items else {
        panic!("expected one result");
    };
    item
}

#[tokio::test]
async fn chargeback_search_and_case_detail_use_the_same_seller_only_for_these_reads() {
    let (client, listener) = common::listener();
    let case = json!({
        "id":"881", "payments":[9007199254740993_u64, 42], "currency":"ARS",
        "amount":"77.90", "coverage_eligible":true, "coverage_applied":false,
        "documentation_status":"pending", "documentation_required":false,
        "date_documentation_deadline":"2026-04-18T20:00:00Z",
        "date_last_updated":"2026-04-10T15:30:00Z", "live_mode":false
    });
    let page = json!({"paging":{"total":1,"limit":10,"offset":0},"results":[case]});
    let mut detail = case;
    detail["documentation"] = json!([{
        "type":"collector", "description":"Synthetic proof", "uuid":"example-id",
        "url":"https://example.invalid/synthetic-proof"
    }]);
    let server = tokio::spawn(sequence::serve(
        listener,
        vec![
            (200, page.to_string()),
            (200, detail.to_string()),
            (
                200,
                r#"{"id":"882","payment_id":55,"currency_id":"ARS","coverage_elegible":false}"#
                    .into(),
            ),
            (200, r#"{"data":{"terminals":[]}}"#.into()),
        ],
    ));

    let seller = client.chargeback().for_seller(920).unwrap();
    assert!(!format!("{seller:?}").contains("920"));
    let query = chargeback::Search {
        payment_id: Some(9007199254740993),
        limit: Some(10),
        ..Default::default()
    };
    let results = seller.search(&query).await.unwrap();
    assert_eq!(results.paging.unwrap().total, Some(1));
    let hit = single(results.results.as_deref());
    assert_eq!(
        hit.payments.as_deref().unwrap(),
        &[query.payment_id.unwrap(), 42]
    );
    assert_eq!(hit.currency_id.as_ref().unwrap().as_str(), "ARS");
    assert_eq!(hit.amount.as_ref().unwrap().as_str(), "77.90");
    assert_eq!(hit.coverage_eligible(), Some(true));
    assert_eq!(hit.coverage_applied, Some(false));
    assert_eq!(hit.live_mode, Some(false));
    assert_eq!(hit.documentation_required, Some(false));
    assert_eq!(hit.documentation_status.as_deref(), Some("pending"));
    let detail = seller.get(&hit.id).await.unwrap();
    assert_eq!(detail.id, hit.id);
    assert_eq!(detail.payments, hit.payments);
    assert_eq!(detail.currency_id, hit.currency_id);
    assert_eq!(detail.amount, hit.amount);
    assert_eq!(detail.last_updated.as_deref(), Some("2026-04-10T15:30:00Z"));
    assert_eq!(
        detail.date_documentation_deadline.as_deref(),
        Some("2026-04-18T20:00:00Z")
    );
    let file = single(detail.documentation.as_deref());
    assert_eq!(file.kind.as_deref(), Some("collector"));
    assert_eq!(file.uuid.as_deref(), Some("example-id"));
    assert_eq!(
        file.url.as_deref(),
        Some("https://example.invalid/synthetic-proof")
    );
    assert!(!format!("{file:?}").contains("synthetic-proof"));

    let legacy = client
        .chargeback()
        .get(&"882".parse().unwrap())
        .await
        .unwrap();
    assert_eq!(legacy.payment_id, Some(55));
    assert_eq!(legacy.currency_id, detail.currency_id);
    assert_eq!(legacy.coverage_eligible(), Some(false));
    client.terminals().list(&Default::default()).await.unwrap();
    let requests = server.await.unwrap();
    let [search, get, legacy, terminals] = requests.as_slice() else {
        panic!("expected four requests")
    };
    read(
        search,
        "/v1/chargebacks/search?limit=10&offset=0&payment_id=9007199254740993",
    );
    read(get, "/v1/chargebacks/881");
    for req in [search, get] {
        assert_eq!(req.headers["x-caller-id"], "920");
    }
    read(legacy, "/v1/chargebacks/882");
    assert!(!legacy.headers.contains_key("x-caller-id"));
    read(terminals, "/terminals/v1/list");
}

#[tokio::test]
async fn invalid_chargeback_identifiers_fail_before_dispatch() {
    let (client, rx) = common::mock(200, r#"{"id":"8"}"#);
    assert!(matches!(
        client.chargeback().for_seller(0),
        Err(Error::InvalidInput(_))
    ));
    let seller = client.chargeback().for_seller(701).unwrap();
    for payment_id in [None, Some(0)] {
        let query = chargeback::Search {
            payment_id,
            ..Default::default()
        };
        assert!(matches!(
            seller.search(&query).await,
            Err(Error::InvalidInput(_))
        ));
    }
    for bad in ["search", "0", "1/2", "-3"] {
        assert!(matches!(
            seller.get(&bad.parse().unwrap()).await,
            Err(Error::InvalidInput(_))
        ));
    }
    seller.get(&"8".parse().unwrap()).await.unwrap();
    let request = rx.await.unwrap();
    read(&request, "/v1/chargebacks/8");
    assert_eq!(request.headers["x-caller-id"], "701");
}

#[test]
fn malformed_chargeback_data_cannot_hide_behind_legacy_spellings() {
    for bad in [
        r#"{"id":"1","currency":"ARS","currency_id":"BRL"}"#,
        r#"{"id":"1","coverage_eligible":true,"coverage_elegible":false}"#,
        r#"{"id":"1","payments":[-1]}"#,
        r#"{"id":"1","payments":[{}]}"#,
        r#"{"id":"1","documentation":[{"url":12}]}"#,
        r#"{"id":"1","live_mode":"false"}"#,
    ] {
        assert!(
            serde_json::from_str::<chargeback::ChargebackResponse>(bad).is_err(),
            "{bad}"
        );
    }
}

#[tokio::test]
async fn seller_chargeback_queries_reject_legacy_filters_and_nonpositive_limits() {
    let (client, rx) = common::mock(200, r#"{"results":[]}"#);
    let seller = client.chargeback().for_seller(300).unwrap();
    let mut input = chargeback::Search {
        payment_id: Some(18),
        limit: Some(0),
        ..Default::default()
    };
    assert!(matches!(
        seller.search(&input).await,
        Err(Error::InvalidInput(_))
    ));
    input.limit = Some(2);
    input.status = Some("pending".into());
    assert!(matches!(
        seller.search(&input).await,
        Err(Error::InvalidInput(_))
    ));
    input.status = None;
    input.filters.insert("caller_id".into(), "99".into());
    assert!(matches!(
        seller.search(&input).await,
        Err(Error::InvalidInput(_))
    ));
    input.filters.clear();
    input.offset = Some(6);
    seller.search(&input).await.unwrap();
    read(
        &rx.await.unwrap(),
        "/v1/chargebacks/search?payment_id=18&limit=2&offset=6",
    );
}

#[tokio::test]
async fn forbidden_chargeback_read_never_retries_or_changes_seller() {
    let (client, listener) = common::listener();
    let server = tokio::spawn(sequence::serve(
        listener,
        vec![
            (
                200,
                r#"{"results":[{"id":"11","payments":[18],"amount":23.10}]}"#.into(),
            ),
            (403, r#"{"message":"synthetic-private-response"}"#.into()),
            (
                200,
                r#"{"id":"11","payments":[18],"amount":"23.10"}"#.into(),
            ),
        ],
    ));
    let client = client
        .with_options(Options {
            read_retry: Some(cobrizo::ReadRetry {
                max_retries: 1,
                ..Default::default()
            }),
            ..Default::default()
        })
        .unwrap();
    let seller_a = client.chargeback().for_seller(510).unwrap();
    let seller_b = client.chargeback().for_seller(511).unwrap();
    let search = chargeback::Search {
        payment_id: Some(18),
        ..Default::default()
    };
    let page = seller_a.search(&search).await.unwrap();
    let hit = single(page.results.as_deref());
    assert_eq!(hit.amount.as_ref().unwrap().as_str(), "23.10");
    let error = seller_b.get(&"12".parse().unwrap()).await.unwrap_err();
    assert!(matches!(
        error,
        Error::Request {
            kind: Failure::Forbidden,
            indeterminate: false,
            ..
        }
    ));
    assert!(!format!("{error:?} {error}").contains("synthetic-private-response"));
    let detail = seller_a.get(&hit.id).await.unwrap();
    assert_eq!(detail.id, hit.id);
    assert_eq!(detail.amount, hit.amount);

    let requests = server.await.unwrap();
    let [search, forbidden, case] = requests.as_slice() else {
        panic!("expected three reads")
    };
    read(
        search,
        "/v1/chargebacks/search?limit=10&offset=0&payment_id=18",
    );
    read(forbidden, "/v1/chargebacks/12");
    read(case, "/v1/chargebacks/11");
    assert_eq!(search.headers["x-caller-id"], "510");
    assert_eq!(forbidden.headers["x-caller-id"], "511");
    assert_eq!(case.headers["x-caller-id"], "510");
}

fn point_payment(order: &order::OrderResponse) -> &order::PaymentResponse {
    single(order.transactions.as_ref().unwrap().payments.as_deref())
}

#[track_caller]
fn check_point_event(req: &Request, id: &str, intent: &str, body: Value) {
    check(
        req,
        "POST",
        &format!("/v1/orders/{id}/events"),
        Some(intent),
        Some(body),
    );
    assert_eq!(
        req.headers["content-type"],
        "application/json; charset=UTF-8"
    );
    assert!(!req.headers.contains_key("x-allow-cancelable-status"));
}

#[track_caller]
fn check_point_order(order: &order::OrderResponse, created: &order::OrderResponse, cents: u64) {
    assert_eq!(order.id, created.id);
    assert_eq!(order.kind.as_deref(), Some("point"));
    assert_eq!(order.external_reference, created.external_reference);
    assert!(order.total_amount.is_none());
    let payment = point_payment(order);
    assert_eq!(payment.id, point_payment(created).id);
    assert_eq!(
        payment.amount.as_ref().unwrap().to_minor_units(2),
        Some(cents)
    );
}

#[tokio::test]
async fn point_terminal_setup_drives_order_and_simulated_processing_then_refund() {
    let (client, listener) = common::listener();
    let terminals = client.terminals();
    let orders = client.order();
    let open = json!({
        "id":"ORD01","type":"point","external_reference":"point-01",
        "status":"created","status_detail":"created",
        "transactions":{"payments":[{"id":"PAY01","status":"created","amount":"2501.00"}]}
    });
    let paid = json!({
        "id":"ORD01","type":"point","external_reference":"point-01",
        "status":"processed","status_detail":"accredited","total_paid_amount":"2501.00",
        "config":{"point":{"terminal_id":"TEST__01","print_on_terminal":"no_ticket"}},
        "transactions":{"payments":[{
            "id":"PAY01","status":"processed","status_detail":"accredited",
            "amount":"2501.00","paid_amount":"2501.00",
            "payment_method":{"type":"credit_card","id":"visa","installments":1}
        }]}
    });
    // The refund row has its own status. Use a synthetic value and omit its optional ID.
    let refunded = json!({
        "id":"ORD01","type":"point","external_reference":"point-01",
        "status":"refunded","status_detail":"refunded","total_paid_amount":"2501.00",
        "transactions":{
            "payments":[{
                "id":"PAY01","status":"refunded","status_detail":"refunded",
                "amount":"2501.00","paid_amount":"2501.00","refunded_amount":"2501.00"
            }],
            "refunds":[{"transaction_id":"PAY01","amount":"2501","status":"processed"}]
        }
    });
    let server = tokio::spawn(sequence::serve(listener, vec![
        (200, r#"{"data":{"terminals":[{"id":"TEST__01","operating_mode":"STANDALONE","pos_id":71}]}}"#.into()),
        (200, r#"{"terminals":[{"id":"TEST__01","operating_mode":"PDV"}]}"#.into()),
        (201, open.to_string()),
        (200, open.to_string()),
        (204, String::new()),
        (200, paid.to_string()),
        (204, String::new()),
        (200, refunded.to_string()),
    ]));

    let filters = terminals::List {
        pos_id: Some("71".parse().unwrap()),
        ..Default::default()
    };
    let list = terminals.list(&filters).await.unwrap();
    let original = single(Some(&list.data.terminals));
    assert_eq!(original.pos_id, filters.pos_id);
    assert_eq!(original.operating_mode, "STANDALONE");
    let updated = terminals
        .setup(&[terminals::Setup {
            id: original.id.clone(),
            operating_mode: terminals::Mode::Pdv,
        }])
        .await
        .unwrap();
    let terminal = single(Some(&updated.terminals));
    assert_eq!(terminal.id, original.id);
    assert_eq!(terminal.operating_mode, "PDV");

    let body = json!({
        "type":"point","external_reference":"point-01",
        "transactions":{"payments":[{"amount":"2501.00"}]},
        "config":{"point":{"terminal_id":terminal.id,"print_on_terminal":"no_ticket"}}
    });
    let draft: order::Create = serde_json::from_value(body.clone()).unwrap();
    let created = orders.create(&draft, &key("new-point")).await.unwrap();
    assert_eq!(created.id.as_str(), "ORD01");
    assert_eq!(created.external_reference, draft.external_reference);
    let payment_id = point_payment(&created).id.as_ref().unwrap();
    assert_eq!(payment_id.as_str(), "PAY01");
    let initial = orders.get(&created.id).await.unwrap();
    for receipt in [&created, &initial] {
        check_point_order(receipt, &created, 250_100);
        assert_eq!(receipt.status.as_deref(), Some("created"));
        assert_eq!(receipt.status_detail.as_deref(), Some("created"));
        assert!(receipt.total_paid_amount.is_none());
        let payment = point_payment(receipt);
        assert_eq!(payment.status.as_deref(), Some("created"));
        assert!(payment.status_detail.is_none());
        assert!(payment.payment_method.is_none());
        assert!(payment.paid_amount.is_none());
    }
    let event = order::Events {
        status: "processed".into(),
        status_detail: Some("accredited".into()),
        payment_method_type: Some("credit_card".into()),
        payment_method_id: Some("visa".into()),
        installments: Some(1),
    };
    orders
        .events(&created.id, &event, &key("simulate-paid"))
        .await
        .unwrap();
    let current = orders.get(&created.id).await.unwrap();
    check_point_order(&current, &created, 250_100);
    assert_eq!(current.status.as_deref(), Some("processed"));
    assert_eq!(current.status_detail, event.status_detail);
    let config = current.config.as_ref().unwrap().point.as_ref().unwrap();
    assert_eq!(config.terminal_id.as_deref(), Some(terminal.id.as_str()));
    let tx = point_payment(&current);
    assert_eq!(tx.status.as_deref(), Some("processed"));
    assert_eq!(tx.status_detail.as_deref(), Some("accredited"));
    let cents = |amount: &Option<cobrizo::Amount>| {
        amount.as_ref().and_then(|value| value.to_minor_units(2))
    };
    let credited = cents(&tx.paid_amount);
    assert_eq!(credited, Some(250_100));
    assert_eq!(credited, cents(&current.total_paid_amount));
    let method = tx.payment_method.as_ref().unwrap();
    assert_eq!(method.kind, event.payment_method_type);
    assert_eq!(method.id.as_ref().unwrap().as_str(), "visa");
    assert_eq!(method.installments, event.installments);

    let refund: order::Events = serde_json::from_value(json!({"status":"refunded"})).unwrap();
    orders
        .events(&current.id, &refund, &key("simulate-refund"))
        .await
        .unwrap();
    let returned = orders.get(&current.id).await.unwrap();
    check_point_order(&returned, &created, 250_100);
    assert_eq!(returned.status.as_deref(), Some("refunded"));
    assert_eq!(returned.status_detail.as_deref(), Some("refunded"));
    assert_eq!(cents(&returned.total_paid_amount), credited);
    let payment = point_payment(&returned);
    assert_eq!(payment.status.as_deref(), Some("refunded"));
    assert_eq!(payment.status_detail.as_deref(), Some("refunded"));
    assert_eq!(cents(&payment.paid_amount), credited);
    assert_eq!(cents(&payment.refunded_amount), credited);
    let row = single(returned.transactions.as_ref().unwrap().refunds.as_deref());
    assert_eq!(row.transaction_id.as_deref(), Some(payment_id.as_str()));
    assert_eq!(cents(&row.amount), credited);
    assert_eq!(row.status.as_deref(), Some("processed"));
    assert!(row.id.is_none());

    let requests = server.await.unwrap();
    let [list, setup, create, first, simulate, get, refund, last] = requests.as_slice() else {
        panic!("expected eight requests");
    };
    read(list, "/terminals/v1/list?pos_id=71");
    check(
        setup,
        "PATCH",
        "/terminals/v1/setup",
        None,
        Some(json!({"terminals":[{"id":"TEST__01","operating_mode":"PDV"}]})),
    );
    check(create, "POST", "/v1/orders", Some("new-point"), Some(body));
    read(first, "/v1/orders/ORD01");
    check_point_event(
        simulate,
        "ORD01",
        "simulate-paid",
        json!({
            "status":"processed","status_detail":"accredited","payment_method_type":"credit_card",
            "payment_method_id":"visa","installments":1
        }),
    );
    read(get, "/v1/orders/ORD01");
    check_point_event(
        refund,
        "ORD01",
        "simulate-refund",
        json!({"status":"refunded"}),
    );
    read(last, "/v1/orders/ORD01");
}

#[tokio::test]
async fn virtual_point_order_uses_total_refund_after_confirming_the_simulated_payment() {
    let (client, listener) = common::listener();
    let orders = client.order();
    let terminal = "NEWLAND_N950__SBX0000001";
    let body = json!({
        "type":"point","external_reference":"point-total","expiration_time":"PT10M",
        "config":{"point":{"terminal_id":terminal,"print_on_terminal":"no_ticket"}},
        "transactions":{"payments":[{"amount":"2873.25"}]}
    });
    let snapshot = |status: &str, detail: &str| {
        let mut order = json!({
            "id":"ORD03","type":"point","external_reference":"point-total","currency":"ARS",
            "config":{"point":{"terminal_id":terminal}},"user_id":"72","country_code":"AR",
            "status":status,"status_detail":detail,"integration_data":{"application_id":"81"},
            "transactions":{"payments":[{"id":"PAY03","amount":"2873.25","status":status}]}
        });
        if status != "created" {
            order["total_paid_amount"] = json!("2873.25");
            let payment = &mut order["transactions"]["payments"][0];
            payment["status_detail"] = json!(detail);
            payment["paid_amount"] = json!("2873.25");
        }
        order
    };
    // Synthetic responses. The order can say refunded while the refund is still processing.
    let refunds = |status: &str| {
        json!([{
            "id":"REF03","transaction_id":"PAY03","amount":"2873.25","status":status
        }])
    };
    let receipt = json!({
        "id":"ORD03","status":"refunded","status_detail":"refunded",
        "transactions":{"refunds":refunds("processing")}
    });
    let mut final_read = snapshot("refunded", "refunded");
    final_read["transactions"]["refunds"] = refunds("processed");
    final_read["transactions"]["payments"][0]["refunded_amount"] = json!("2873.25");
    let server = tokio::spawn(sequence::serve(
        listener,
        vec![
            (201, snapshot("created", "created").to_string()),
            (204, String::new()),
            (200, snapshot("processed", "accredited").to_string()),
            (201, receipt.to_string()),
            (200, final_read.to_string()),
        ],
    ));

    let draft = serde_json::from_value(body.clone()).unwrap();
    let created = orders.create(&draft, &key("create")).await.unwrap();
    let check_snapshot = |order: &order::OrderResponse, status: &str, detail: &str| {
        check_point_order(order, &created, 287_325);
        let point = order.config.as_ref().unwrap().point.as_ref().unwrap();
        let app = order.integration_data.as_ref().unwrap();
        assert_eq!(point.terminal_id.as_deref(), Some(terminal));
        assert_eq!(app.application_id.as_ref().unwrap().as_str(), "81");
        assert_eq!(order.user_id.as_ref().unwrap().as_str(), "72");
        assert_eq!(order.country_code.as_deref(), Some("AR"));
        assert_eq!(order.currency.as_ref().unwrap().as_str(), "ARS");
        assert_eq!(order.status.as_deref(), Some(status));
        assert_eq!(order.status_detail.as_deref(), Some(detail));
        assert_eq!(point_payment(order).status, order.status);
    };
    check_snapshot(&created, "created", "created");
    assert_eq!(created.id.as_str(), "ORD03");
    assert_eq!(created.external_reference.as_deref(), Some("point-total"));
    let payment_id = point_payment(&created).id.as_ref().unwrap().as_str();
    assert_eq!(payment_id, "PAY03");
    let payload = json!({
        "status":"processed","status_detail":"accredited","payment_method_type":"credit_card",
        "payment_method_id":"visa","installments":1
    });
    let event = serde_json::from_value(payload.clone()).unwrap();
    orders
        .events(&created.id, &event, &key("pay"))
        .await
        .unwrap();
    let paid = orders.get(&created.id).await.unwrap();
    check_snapshot(&paid, "processed", "accredited");
    let payment = point_payment(&paid);
    assert_eq!(payment.status_detail, paid.status_detail);
    assert_eq!(payment.paid_amount, payment.amount);
    assert_eq!(paid.total_paid_amount, payment.amount);

    let receipt = orders.refund_total(&paid.id, &key("refund")).await.unwrap();
    assert_eq!(receipt.id, created.id);
    assert_eq!(receipt.status.as_deref(), Some("refunded"));
    let confirmed = orders.get(&created.id).await.unwrap();
    check_snapshot(&confirmed, "refunded", "refunded");
    let returned = point_payment(&confirmed);
    assert_eq!(returned.status_detail, confirmed.status_detail);
    assert_eq!(confirmed.total_paid_amount, paid.total_paid_amount);
    assert_eq!(returned.paid_amount, payment.paid_amount);
    assert_eq!(returned.refunded_amount, payment.paid_amount);
    for (order, status) in [(&receipt, "processing"), (&confirmed, "processed")] {
        let row = single(order.transactions.as_ref().unwrap().refunds.as_deref());
        assert_eq!(row.id.as_ref().unwrap().as_str(), "REF03");
        assert_eq!(row.transaction_id.as_deref(), Some(payment_id));
        assert_eq!(row.amount, payment.paid_amount);
        assert_eq!(row.status.as_deref(), Some(status));
    }

    let requests = server.await.unwrap();
    let [create, simulate, current, refund, last] = requests.as_slice() else {
        panic!("expected five requests");
    };
    check(create, "POST", "/v1/orders", Some("create"), Some(body));
    check_point_event(simulate, "ORD03", "pay", payload);
    read(current, "/v1/orders/ORD03");
    check(
        refund,
        "POST",
        "/v1/orders/ORD03/refund",
        Some("refund"),
        None,
    );
    assert!(!refund.headers.contains_key("transfer-encoding"));
    read(last, "/v1/orders/ORD03");
}

#[tokio::test]
async fn point_total_refund_412_preserves_http_status_and_retries_only_the_follow_up_read() {
    let (client, listener) = common::listener();
    let client = client
        .with_options(Options {
            read_retry: Some(cobrizo::ReadRetry {
                max_retries: 1,
                initial_delay: std::time::Duration::ZERO,
                ..Default::default()
            }),
            ..Default::default()
        })
        .unwrap();
    let orders = client.order();
    let paid = json!({
        "id":"ORD04","type":"point","external_reference":"point-04",
        "status":"processed","status_detail":"accredited","currency":"ARS",
        "transactions":{"payments":[{
            "id":"PAY04","amount":"2740.50","status":"processed","status_detail":"accredited"
        }]}
    });
    // Both the conflicting body and the later snapshot are synthetic. HTTP 412
    // alone identifies neither the reason for rejection nor the order's state.
    let rejection = json!({"status":409,"message":"synthetic-private-detail"});
    let mut latest = paid.clone();
    latest["transactions"]["payments"][0]["paid_amount"] = json!("2740.50");
    let server = tokio::spawn(sequence::serve(
        listener,
        vec![
            (200, paid.to_string()),
            (412, rejection.to_string()),
            (503, String::new()),
            (200, latest.to_string()),
        ],
    ));

    let before = orders.get(&"ORD04".parse().unwrap()).await.unwrap();
    assert_eq!(before.status.as_deref(), Some("processed"));
    assert_eq!(before.status_detail.as_deref(), Some("accredited"));
    assert!(point_payment(&before).paid_amount.is_none());
    let intent = "point-total-refund-04";
    let error = orders
        .refund_total(&before.id, &key(intent))
        .await
        .unwrap_err();
    assert!(matches!(
        error,
        Error::Request {
            kind: Failure::UnexpectedStatus,
            status: Some(412),
            ..
        }
    ));
    let diagnostic = format!("{error:?} {error}");
    assert!(!diagnostic.contains("synthetic-private-detail"));
    assert!(!diagnostic.contains(intent));

    let current = orders.get(&before.id).await.unwrap();
    check_point_order(&current, &before, 274_050);
    assert_eq!(current.status.as_deref(), Some("processed"));
    assert_eq!(current.status_detail.as_deref(), Some("accredited"));
    assert_eq!(
        point_payment(&current).paid_amount,
        point_payment(&before).amount
    );

    let requests = server.await.unwrap();
    let [initial, refund, follow_up, retry] = requests.as_slice() else {
        panic!("expected one refund and three reads");
    };
    for request in [initial, follow_up, retry] {
        read(request, "/v1/orders/ORD04");
    }
    check(
        refund,
        "POST",
        "/v1/orders/ORD04/refund",
        Some(intent),
        None,
    );
    assert!(!refund.headers.contains_key("transfer-encoding"));
}

// The GET response describes the payment independently of the event request.
struct PointDecline {
    method: Value,
    provider: Option<&'static str>,
}

impl PointDecline {
    fn check(&self, payment: &order::PaymentResponse) {
        let method = payment.payment_method.as_ref().unwrap();
        assert_eq!(method.kind.as_deref(), self.method["type"].as_str());
        assert_eq!(
            method.id.as_ref().map(cobrizo::Id::as_str),
            self.method["id"].as_str()
        );
        assert_eq!(method.installments, self.method["installments"].as_u64());
        assert_eq!(payment.provider.as_deref(), self.provider);
    }
}

// A stale or intermediate GET must not cause the client to post the event again.
async fn unpaid_point_event(
    payload: Value,
    snapshots: &[(&str, &str, Option<&str>)],
    decline: Option<PointDecline>,
) {
    let (client, listener) = common::listener();
    let orders = client.order();
    let event: order::Events = serde_json::from_value(payload.clone()).unwrap();
    assert_eq!(
        snapshots.last().map(|snapshot| snapshot.0),
        Some(event.status.as_str())
    );
    let id = format!("ORD-{}", event.status);
    let payment_id = format!("PAY-{}", event.status);
    let mut body = json!({
        "type":"point","external_reference":format!("point-{}", event.status),
        "config":{"point":{"terminal_id":"TEST__03","print_on_terminal":"no_ticket"}},
        "transactions":{"payments":[{"amount":"2782.75"}]}
    });
    if event.status != "action_required" {
        body["expiration_time"] = json!("PT10M");
    }
    let snapshot = |status: &str, order_detail: &str, detail: Option<&str>| {
        let mut order = body.clone();
        order["id"] = json!(id);
        order["currency"] = json!("ARS");
        order["status"] = json!(status);
        order["status_detail"] = json!(order_detail);
        let payment = &mut order["transactions"]["payments"][0];
        payment["id"] = json!(payment_id);
        payment["status"] = json!(status);
        if let Some(detail) = detail {
            payment["status_detail"] = json!(detail);
        }
        if status == "failed" {
            let declined = decline.as_ref().unwrap();
            payment["payment_method"] = declined.method.clone();
            if let Some(provider) = declined.provider {
                payment["provider"] = json!(provider);
            }
        }
        order.to_string()
    };
    let open = snapshot("created", "created", None);
    let mut replies = vec![(201, open.clone()), (200, open), (204, String::new())];
    replies.extend(
        snapshots
            .iter()
            .map(|&(status, order_detail, detail)| (200, snapshot(status, order_detail, detail))),
    );
    let server = tokio::spawn(sequence::serve(listener, replies));

    let draft: order::Create = serde_json::from_value(body.clone()).unwrap();
    let create_key = format!("create-{}", event.status);
    let event_key = format!("simulate-{}", event.status);
    let created = orders.create(&draft, &key(&create_key)).await.unwrap();
    assert_eq!(created.id.as_str(), id);
    assert_eq!(created.external_reference, draft.external_reference);
    assert_eq!(
        point_payment(&created).id.as_ref().unwrap().as_str(),
        payment_id
    );
    let check_snapshot =
        |order: &order::OrderResponse, status: &str, order_detail: &str, detail: Option<&str>| {
            check_point_order(order, &created, 278_275);
            let point = order.config.as_ref().unwrap().point.as_ref().unwrap();
            assert_eq!(point.terminal_id.as_deref(), Some("TEST__03"));
            assert_eq!(point.print_on_terminal.as_deref(), Some("no_ticket"));
            assert_eq!(order.currency.as_ref().unwrap().as_str(), "ARS");
            assert_eq!(order.status.as_deref(), Some(status));
            assert_eq!(order.status_detail.as_deref(), Some(order_detail));
            assert_eq!(order.expiration_time, draft.expiration_time);
            assert!(order.total_paid_amount.is_none());
            assert!(order.transactions.as_ref().unwrap().refunds.is_none());
            let payment = point_payment(order);
            assert_eq!(payment.status.as_deref(), Some(status));
            assert_eq!(payment.status_detail.as_deref(), detail);
            assert!(payment.paid_amount.is_none());
            assert!(payment.refunded_amount.is_none());
            if status == "failed" {
                decline.as_ref().unwrap().check(payment);
            } else {
                assert!(payment.payment_method.is_none());
                assert!(payment.provider.is_none());
            }
        };
    check_snapshot(&created, "created", "created", None);
    check_snapshot(
        &orders.get(&created.id).await.unwrap(),
        "created",
        "created",
        None,
    );
    orders
        .events(&created.id, &event, &key(&event_key))
        .await
        .unwrap();
    for &(status, order_detail, detail) in snapshots {
        let current = orders.get(&created.id).await.unwrap();
        check_snapshot(&current, status, order_detail, detail);
    }

    let requests = server.await.unwrap();
    let [create, initial, simulate, reads @ ..] = requests.as_slice() else {
        panic!("missing point request");
    };
    let path = format!("/v1/orders/{id}");
    check(create, "POST", "/v1/orders", Some(&create_key), Some(body));
    read(initial, &path);
    check_point_event(simulate, &id, &event_key, payload);
    assert_eq!(reads.len(), snapshots.len());
    for request in reads {
        read(request, &path);
    }
}

#[tokio::test]
async fn point_failed_event_preserves_the_card_and_decline_after_terminal_pickup() {
    unpaid_point_event(
        json!({
            "status":"failed","status_detail":"insufficient_amount",
            "payment_method_type":"credit_card","payment_method_id":"visa","installments":1
        }),
        &[
            ("at_terminal", "at_terminal", None),
            ("failed", "failed", Some("insufficient_amount")),
        ],
        Some(PointDecline {
            method: json!({"type":"credit_card","id":"visa","installments":1}),
            provider: None,
        }),
    )
    .await;
}

#[tokio::test]
async fn point_qr_event_preserves_a_distinct_reported_method_and_provider() {
    // Synthetic response values exercise decoding without assuming a QR-to-method mapping.
    unpaid_point_event(
        json!({"status":"failed","payment_method_type":"qr","status_detail":"high_risk"}),
        &[("failed", "failed", Some("high_risk"))],
        Some(PointDecline {
            method: json!({"type":"synthetic_method"}),
            provider: Some("external"),
        }),
    )
    .await;
}

#[tokio::test]
async fn point_action_required_reconciles_the_same_payment_after_terminal_pickup() {
    // A GET still showed at_terminal after 45 seconds. The later read had both details.
    unpaid_point_event(
        json!({"status":"action_required"}),
        &[
            ("at_terminal", "at_terminal", None),
            (
                "action_required",
                "check_on_terminal",
                Some("check_on_terminal"),
            ),
        ],
        None,
    )
    .await;
}

#[tokio::test]
async fn point_canceled_event_preserves_the_observed_terminal_detail() {
    // The virtual terminal returned this spelling across repeated reads.
    unpaid_point_event(
        json!({"status":"canceled"}),
        &[("canceled", "canceled", Some("cancel_by_terminal")); 2],
        None,
    )
    .await;
}

#[tokio::test]
async fn point_expired_event_allows_a_stale_created_snapshot() {
    unpaid_point_event(
        json!({"status":"expired"}),
        &[
            ("created", "created", None),
            ("expired", "expired", Some("expired")),
        ],
        None,
    )
    .await;
}

#[tokio::test]
async fn point_cancel_conflict_is_reconciled_before_explicit_terminal_cancellation() {
    let (client, listener) = common::listener();
    let current = json!({
        "id":"ORD02","type":"point","status":"at_terminal","status_detail":"at_terminal",
        "transactions":{"payments":[{"id":"PAY02","status":"at_terminal","amount":"31.75"}]}
    });
    let pending = json!({
        "id":"ORD02","status":"at_terminal","status_detail":"at_terminal",
        "transactions":{"payments":[{
            "id":"PAY02","status":"at_terminal","status_detail":"cancellation_requested"
        }]}
    });
    let canceled = json!({
        "id":"ORD02","type":"point","status":"canceled","status_detail":"canceled",
        "transactions":{"payments":[{
            "id":"PAY02","status":"canceled","status_detail":"canceled_by_api","amount":"31.75"
        }]}
    });
    let server = tokio::spawn(sequence::serve(
        listener,
        vec![
            (409, r#"{"error":"cannot_cancel_order"}"#.into()),
            (200, current.to_string()),
            (202, pending.to_string()),
            (200, canceled.to_string()),
        ],
    ));
    let id = "ORD02".parse().unwrap();
    let orders = client.order();
    let error = orders
        .cancel(&id, &key("cancel-pending"))
        .await
        .unwrap_err();
    assert!(error.is_indeterminate());
    assert!(matches!(
        error,
        Error::Request {
            kind: Failure::Conflict,
            ..
        }
    ));
    let current = orders.get(&id).await.unwrap();
    assert_eq!(current.id, id);
    assert_eq!(current.kind.as_deref(), Some("point"));
    assert_eq!(current.status.as_deref(), Some("at_terminal"));
    let payment = point_payment(&current);
    assert_eq!(payment.id.as_ref().unwrap().as_str(), "PAY02");
    assert_eq!(payment.status.as_deref(), Some("at_terminal"));
    let receipt = orders
        .cancel_at_terminal(&current.id, &key("cancel-terminal"))
        .await
        .unwrap();
    assert_eq!(receipt.id, id);
    assert_eq!(receipt.status.as_deref(), Some("at_terminal"));
    assert_eq!(receipt.status_detail.as_deref(), Some("at_terminal"));
    let requested = point_payment(&receipt);
    assert_eq!(requested.id, payment.id);
    assert_eq!(requested.status, payment.status);
    assert_eq!(
        requested.status_detail.as_deref(),
        Some("cancellation_requested")
    );
    assert!(requested.amount.is_none());

    // Synthetic read after a cancellation notification. HTTP 202 alone is inconclusive.
    let confirmed = orders.get(&receipt.id).await.unwrap();
    assert_eq!(confirmed.id, id);
    assert_eq!(confirmed.status.as_deref(), Some("canceled"));
    assert_eq!(confirmed.status_detail.as_deref(), Some("canceled"));
    let result = point_payment(&confirmed);
    assert_eq!(result.id, payment.id);
    assert_eq!(result.amount, payment.amount);
    assert_eq!(result.status.as_deref(), Some("canceled"));
    assert_eq!(result.status_detail.as_deref(), Some("canceled_by_api"));

    let requests = server.await.unwrap();
    let [initial, get, override_request, last] = requests.as_slice() else {
        panic!("expected four requests")
    };
    check(
        initial,
        "POST",
        "/v1/orders/ORD02/cancel",
        Some("cancel-pending"),
        None,
    );
    check(
        override_request,
        "POST",
        "/v1/orders/ORD02/cancel",
        Some("cancel-terminal"),
        None,
    );
    assert_eq!(
        override_request.headers["x-allow-cancelable-status"],
        "at_terminal"
    );
    for req in [get, last] {
        read(req, "/v1/orders/ORD02");
    }
    for req in [initial, get, last] {
        assert!(!req.headers.contains_key("x-allow-cancelable-status"));
    }
}

#[tokio::test]
async fn point_print_uses_listed_terminal_and_cancels_a_still_pending_action() {
    let (client, listener) = common::listener();
    let api = client.terminals();
    let server = tokio::spawn(sequence::serve(listener, vec![
        (200, r#"{"data":{"terminals":[{"id":"TEST__02","operating_mode":"PDV"}]}}"#.into()),
        (201, r#"{"id":"ACT1","status":"created"}"#.into()),
        (200, r#"{"id":"ACT1","type":"print","status":"created","external_reference":"print-01","config":{"point":{"terminal_id":"TEST__02","subtype":"custom"}}}"#.into()),
        (200, String::new()),
    ]));
    let page = api.list(&Default::default()).await.unwrap();
    let terminal = single(Some(&page.data.terminals));
    let content = "{center}{b}Synthetic ticket{/b}{br}This is an offline print fixture.{br}No payment was made.{br}{/center}";
    let print = terminals::Print::custom(terminal.id.clone(), "print-01", content).unwrap();
    let created = api.create_action(&print, &key("print")).await.unwrap();
    let current = api.get_action(&created.id).await.unwrap();
    assert_eq!(current.id, created.id);
    assert_eq!(current.kind.as_deref(), Some("print"));
    assert_eq!(current.external_reference.as_deref(), Some("print-01"));
    assert_eq!(current.config.unwrap().point.terminal_id, terminal.id);
    assert_eq!(current.status, "created");
    api.cancel_action(&current.id, &key("cancel-print"))
        .await
        .unwrap();

    let requests = server.await.unwrap();
    let [list, create, get, cancel] = requests.as_slice() else {
        panic!("expected four requests")
    };
    read(list, "/terminals/v1/list");
    check(
        create,
        "POST",
        "/terminals/v1/actions",
        Some("print"),
        Some(json!({
            "type":"print","external_reference":"print-01",
            "config":{"point":{"terminal_id":"TEST__02","subtype":"custom"}},"content":content
        })),
    );
    read(get, "/terminals/v1/actions/ACT1");
    check(
        cancel,
        "POST",
        "/terminals/v1/actions/ACT1/cancel",
        Some("cancel-print"),
        None,
    );
}

#[tokio::test]
async fn legacy_point_receipt_and_events_match_the_cancelled_device_intent() {
    let (client, listener) = common::listener();
    let api = client.point();
    let canceled = json!({"status":"CANCELED","created_on":"2026-04-12T12:34:00Z"});
    let server = tokio::spawn(sequence::serve(listener, vec![
        (200, r#"{"devices":[{"id":"TEST__03","store_id":"44","pos_id":17,"operating_mode":"STANDALONE"}]}"#.into()),
        (200, r#"{"operating_mode":"PDV"}"#.into()),
        (201, r#"{"id":"INT1","device_id":"TEST__03","amount":1980,"state":"OPEN"}"#.into()),
        (200, r#"{"id":"INT1","device_id":"TEST__03","state":"OPEN","amount":1980,"additional_info":{"external_reference":"legacy-01"}}"#.into()),
        (200, r#"{"id":"INT1"}"#.into()),
        (200, r#"{"events":[{"payment_intent_id":"INT2","status":"OPEN"},{"payment_intent_id":"INT1","status":"CANCELED","created_on":"2026-04-12T12:34:00Z"}]}"#.into()),
        (200, canceled.to_string()),
    ]));
    let devices = api
        .get_devices(&point::DeviceSearch {
            store_id: Some("44".into()),
            pos_id: Some("17".into()),
            ..Default::default()
        })
        .await
        .unwrap();
    let device = single(devices.devices.as_deref());
    assert_eq!(device.operating_mode.as_deref(), Some("STANDALONE"));
    assert_eq!(device.pos_id, Some(17));
    let id = device.id.as_ref().unwrap();
    let mode = point::ChangeDeviceOperatingMode {
        operating_mode: Some("PDV".into()),
    };
    let updated = api
        .change_device_operating_mode(id, &mode, &key("legacy-mode"))
        .await
        .unwrap();
    assert_eq!(updated.operating_mode, "PDV");
    let intent = point::CreatePaymentIntent {
        amount: Some(1980),
        additional_info: Some(point::AdditionalInfo {
            external_reference: Some("legacy-01".into()),
            print_on_terminal: Some(false),
            ..Default::default()
        }),
        ..Default::default()
    };
    let created = api
        .create_payment_intent(id, &intent, &key("legacy-create"))
        .await
        .unwrap();
    assert_eq!(created.amount, intent.amount);
    assert_eq!(created.device_id.as_deref(), Some(id.as_str()));
    let current = api.search_payment_intent(&created.id).await.unwrap();
    assert_eq!(current.id, created.id);
    assert_eq!(current.device_id, created.device_id);
    assert_eq!(current.amount, intent.amount);
    assert_eq!(current.state.as_deref(), Some("OPEN"));
    assert_eq!(
        current.additional_info.unwrap().external_reference,
        intent.additional_info.unwrap().external_reference
    );
    let receipt = api
        .cancel_payment_intent(id, &current.id, &key("legacy-cancel"))
        .await
        .unwrap();
    assert_eq!(receipt.id, created.id);
    let feed = api
        .get_payment_intent_list(&point::IntentSearch {
            start_date: Some("2026-04-12T12:00:00Z".into()),
            end_date: Some("2026-04-12T13:00:00Z".into()),
            ..Default::default()
        })
        .await
        .unwrap();
    let events = feed.events.unwrap();
    let event = events
        .iter()
        .find(|e| e.payment_intent_id.as_deref() == Some(receipt.id.as_str()))
        .unwrap();
    let status = api.get_payment_intent_status(&receipt.id).await.unwrap();
    assert_eq!(status.status.as_deref(), Some("CANCELED"));
    assert_eq!(status.status, event.status);
    assert_eq!(status.created_on.as_deref(), Some("2026-04-12T12:34:00Z"));
    assert_eq!(status.created_on, event.created_on);

    let requests = server.await.unwrap();
    let [devices, change, create, current, cancel, list, status] = requests.as_slice() else {
        panic!("expected seven requests")
    };
    read(
        devices,
        "/point/integration-api/devices?store_id=44&pos_id=17",
    );
    check(
        change,
        "PATCH",
        "/point/integration-api/devices/TEST__03",
        Some("legacy-mode"),
        Some(json!({"operating_mode":"PDV"})),
    );
    check(
        create,
        "POST",
        "/point/integration-api/devices/TEST__03/payment-intents",
        Some("legacy-create"),
        Some(json!({
            "amount":1980,"additional_info":{"external_reference":"legacy-01","print_on_terminal":false}
        })),
    );
    read(current, "/point/integration-api/payment-intents/INT1");
    check(
        cancel,
        "DELETE",
        "/point/integration-api/devices/TEST__03/payment-intents/INT1",
        Some("legacy-cancel"),
        None,
    );
    read(
        list,
        "/point/integration-api/payment-intents/events?startDate=2026-04-12T12%3A00%3A00Z&endDate=2026-04-12T13%3A00%3A00Z",
    );
    read(status, "/point/integration-api/payment-intents/INT1/events");
}

#[tokio::test]
async fn partner_capture_sets_release_date_and_refunds_only_the_selected_disbursement() {
    let (client, listener) = common::listener();
    let partner = client
        .with_options(Options {
            platform_id: Some("platform-fixture".into()),
            integrator_id: Some("integrator-fixture".into()),
            corporation_id: Some("corporation-fixture".into()),
            ..Default::default()
        })
        .unwrap();
    let payments = partner.advanced_payment();
    let release = "2026-05-31T18:00:00Z";
    let schedule = r#"{"id":43,"disbursements":[
        {"id":411,"collector_id":81,"amount":40.00,"application_fee":0.20,"money_release_date":"2026-05-31T18:00:00Z"},
        {"id":412,"collector_id":82,"amount":60.10,"application_fee":0.30,"money_release_date":"2026-05-31T18:00:00Z"}
    ]}"#;
    let refund = r#"{"id":766,"advanced_payment_id":43,"disbursement_id":412,"amount":2.30,"status":"approved"}"#;
    let server = tokio::spawn(sequence::serve(listener, vec![
        (201, r#"{"id":43,"status":"authorized","external_reference":"split_01","capture":false}"#.into()),
        (200, r#"{"id":43,"status":"approved","external_reference":"split_01","capture":true}"#.into()),
        (200,schedule.into()), (201,refund.into()),
        (200,format!(r#"[{{"id":765,"advanced_payment_id":43,"disbursement_id":411,"amount":1.00}},{refund}]"#)),
    ]));
    let body = r#"{
        "application_id":"75","external_reference":"split_01","capture":false,
        "payments":[{"payment_method_id":"visa","token":"fixture","installments":1,"transaction_amount":100.10}],
        "disbursements":[
            {"collector_id":81,"amount":40.00,"application_fee":0.20},
            {"collector_id":82,"amount":60.10,"application_fee":0.30}
        ],
        "payer":{"type":"guest","email":"buyer@example.invalid"}
    }"#;
    let input: advanced_payment::Create = serde_json::from_str(body).unwrap();
    let held = payments
        .create(&input, &key("split-reserve"))
        .await
        .unwrap();
    assert_eq!(held.status.as_deref(), Some("authorized"));
    assert_eq!(held.external_reference, input.external_reference);
    assert_eq!(held.capture, Some(false));
    let paid = payments
        .capture(&held.id, &key("split-capture"))
        .await
        .unwrap();
    assert_eq!(paid.id, held.id);
    assert_eq!(paid.external_reference, held.external_reference);
    assert_eq!(paid.status.as_deref(), Some("approved"));
    assert_eq!(paid.capture, Some(true));
    let scheduled = payments
        .update_release_date(&paid.id, release, &key("split-release"))
        .await
        .unwrap();
    assert_eq!(scheduled.id, paid.id);
    let issued = scheduled.disbursements.unwrap();
    let expected = input.disbursements.unwrap();
    assert_eq!(issued.len(), 2);
    for allocation in &expected {
        let actual = issued
            .iter()
            .find(|d| d.collector_id == allocation.collector_id)
            .unwrap();
        assert_eq!(actual.amount, allocation.amount);
        assert_eq!(actual.application_fee, allocation.application_fee);
        assert_eq!(actual.money_release_date.as_deref(), Some(release));
    }

    let selected = issued.iter().find(|d| d.collector_id == Some(82)).unwrap();
    let id = selected.id.unwrap().to_string().parse().unwrap();
    let partial = disbursement_refund::Create {
        amount: "2.30".parse().unwrap(),
    };
    let receipt = partner
        .disbursement_refund()
        .create(&paid.id, &id, &partial, &key("split-refund"))
        .await
        .unwrap();
    assert_eq!(
        receipt.advanced_payment_id.unwrap().to_string(),
        paid.id.as_str()
    );
    assert_eq!(receipt.disbursement_id, selected.id);
    assert_eq!(receipt.amount.as_ref(), Some(&partial.amount));
    let list = client
        .disbursement_refund()
        .list_all(&paid.id)
        .await
        .unwrap();
    let refunds = list.refunds.unwrap();
    let current = refunds.iter().find(|item| item.id == receipt.id).unwrap();
    assert_eq!(current.advanced_payment_id, receipt.advanced_payment_id);
    assert_eq!(current.disbursement_id, selected.id);
    assert_eq!(current.amount, receipt.amount);
    assert_eq!(current.status.as_deref(), Some("approved"));

    let requests = server.await.unwrap();
    let [create, capture, update, refund, list] = requests.as_slice() else {
        panic!("expected five requests")
    };
    for (name, value) in [
        ("x-platform-id", "platform-fixture"),
        ("x-integrator-id", "integrator-fixture"),
        ("x-corporation-id", "corporation-fixture"),
    ] {
        for request in [create, capture, update, refund] {
            assert_eq!(request.headers[name], value);
        }
        assert!(!list.headers.contains_key(name));
    }
    check(
        create,
        "POST",
        "/v1/advanced_payments",
        Some("split-reserve"),
        Some(serde_json::from_str(body).unwrap()),
    );
    check(
        capture,
        "PUT",
        "/v1/advanced_payments/43",
        Some("split-capture"),
        Some(json!({"capture":true})),
    );
    check(
        update,
        "POST",
        "/v1/advanced_payments/43/disburses",
        Some("split-release"),
        Some(json!({"money_release_date":release})),
    );
    check(
        refund,
        "POST",
        "/v1/advanced_payments/43/disbursements/412/refunds",
        Some("split-refund"),
        Some(serde_json::from_str(r#"{"amount":2.30}"#).unwrap()),
    );
    read(list, "/v1/advanced_payments/43/refunds");
}

#[tokio::test]
async fn pending_advanced_payment_is_located_patched_and_reconciled_after_ambiguous_cancel() {
    let (client, listener) = common::listener();
    let server = tokio::spawn(sequence::serve(listener, vec![
        (200, r#"{"results":[{"id":44,"external_reference":"split_02","status":"pending","capture":false}]}"#.into()),
        (200, r#"{"id":44,"status":"pending","capture":false,"description":"Updated"}"#.into()),
        (503, r#"{"error":"temporarily_unavailable"}"#.into()),
        (200, r#"{"id":44,"status":"cancelled","external_reference":"split_02","capture":false}"#.into()),
    ]));
    let client = client
        .with_options(Options {
            read_retry: Some(cobrizo::ReadRetry {
                max_retries: 1,
                ..Default::default()
            }),
            ..Default::default()
        })
        .unwrap();
    let api = client.advanced_payment();
    let query = advanced_payment::Search {
        external_reference: Some("split_02".into()),
        status: Some("pending".into()),
        ..Default::default()
    };
    let page = api.search(&query).await.unwrap();
    let held = single(page.results.as_deref());
    assert_eq!(held.external_reference, query.external_reference);
    assert_eq!(held.status, query.status);
    assert_eq!(held.capture, Some(false));
    let update = advanced_payment::Update {
        description: Field::Value("Updated".into()),
        ..Default::default()
    };
    let revised = api
        .update(&held.id, &update, &key("split-description"))
        .await
        .unwrap();
    assert_eq!(revised.id, held.id);
    assert_eq!(revised.description.as_deref(), Some("Updated"));
    assert_eq!(revised.status, held.status);
    let error = api
        .cancel(&revised.id, &key("split-cancel"))
        .await
        .unwrap_err();
    assert!(error.is_indeterminate());
    assert!(matches!(
        error,
        Error::Request {
            kind: Failure::Server,
            status: Some(503),
            ..
        }
    ));
    let current = api.get(&revised.id).await.unwrap();
    assert_eq!(current.id, held.id);
    assert_eq!(current.external_reference, held.external_reference);
    assert_eq!(current.capture, Some(false));
    assert_eq!(current.status.as_deref(), Some("cancelled"));

    let requests = server.await.unwrap();
    let [search, update, cancel, current] = requests.as_slice() else {
        panic!("expected four requests")
    };
    read(
        search,
        "/v1/advanced_payments/search?external_reference=split_02&status=pending&limit=30&offset=0",
    );
    check(
        update,
        "PUT",
        "/v1/advanced_payments/44",
        Some("split-description"),
        Some(json!({"description":"Updated"})),
    );
    check(
        cancel,
        "PUT",
        "/v1/advanced_payments/44",
        Some("split-cancel"),
        Some(json!({"status":"cancelled"})),
    );
    read(current, "/v1/advanced_payments/44");
}

#[tokio::test]
async fn oauth_pkce_exchange_and_rotation_keep_the_pooled_client_isolated() {
    use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
    use sha2::{Digest, Sha256};
    use std::collections::BTreeMap;

    // Deterministic fixtures only. No external navigation, sign-in or token use.
    let verifier = "EXAMPLE-offline-authorization-code-verifier_0123456789";
    let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
    let request = oauth::Authorization {
        client_id: Some("76".into()),
        state: Some("fixture&scope=extra".into()),
        redirect_uri: Some("https://example.invalid/return".into()),
        code_challenge: Some(challenge.clone()),
        code_challenge_method: Some("S256".into()),
    };
    let url = request.url().unwrap();
    let parsed = url::Url::parse(url.as_str()).unwrap();
    assert_eq!(
        parsed.origin().ascii_serialization(),
        "https://auth.mercadopago.com"
    );
    assert_eq!(parsed.path(), "/authorization");
    let fields = parsed.query_pairs().collect::<BTreeMap<_, _>>();
    assert_eq!(fields.len(), 7);
    assert_eq!(fields["code_challenge"], challenge);
    assert_eq!(fields["code_challenge_method"], "S256");
    assert_eq!(fields["response_type"], "code");
    assert_eq!(fields["platform_id"], "mp");
    assert_eq!(fields["state"], "fixture&scope=extra");
    assert_eq!(fields["client_id"], "76");
    assert_eq!(fields["redirect_uri"], "https://example.invalid/return");
    assert!(!format!("{url:?}").contains("fixture"));

    let (client, listener) = common::listener();
    let server = tokio::spawn(sequence::serve(listener, vec![
        (200, r#"{"access_token":"fixture-access-a","refresh_token":"fixture-rotate-a","user_id":51,"live_mode":false}"#.into()),
        (200, r#"{"access_token":"fixture-access-b","refresh_token":"fixture-rotate-b","user_id":51,"live_mode":false}"#.into()),
        (200, r#"{"data":{"terminals":[]}}"#.into()),
    ]));
    let code = oauth::Create {
        client_id: request.client_id,
        client_secret: Some("fixture-client".into()),
        test_token: Some(true),
        code: Some("fixture-code".into()),
        redirect_uri: request.redirect_uri,
        code_verifier: Some(verifier.into()),
    };
    let grants = client.oauth();
    let first = grants.create(&code, &key("exchange")).await.unwrap();
    assert_eq!(first.user_id, Some(51));
    assert_eq!(first.live_mode, Some(false));
    let renewal = oauth::Refresh {
        client_id: code.client_id.clone(),
        client_secret: code.client_secret.clone(),
        refresh_token: first.refresh_token.clone(),
        test_token: code.test_token,
    };
    let rotated = grants.refresh(&renewal, &key("renew")).await.unwrap();
    assert_eq!(rotated.user_id, first.user_id);
    assert_eq!(rotated.live_mode, Some(false));
    assert_eq!(rotated.refresh_token.as_deref(), Some("fixture-rotate-b"));
    assert_ne!(rotated.access_token, first.access_token);
    let debug = format!("{code:?} {first:?} {renewal:?} {rotated:?}");
    assert!(!debug.contains("fixture"));
    assert!(!debug.contains(verifier));
    client.terminals().list(&Default::default()).await.unwrap();

    let requests = server.await.unwrap();
    let [exchange, refresh, ordinary] = requests.as_slice() else {
        panic!("expected three requests")
    };
    check(
        exchange,
        "POST",
        "/oauth/token",
        Some("exchange"),
        Some(json!({
            "client_id":"76","client_secret":"fixture-client","grant_type":"authorization_code",
            "code":"fixture-code","redirect_uri":"https://example.invalid/return",
            "code_verifier":verifier,"test_token":true
        })),
    );
    check(
        refresh,
        "POST",
        "/oauth/token",
        Some("renew"),
        Some(json!({
            "client_id":"76","client_secret":"fixture-client","grant_type":"refresh_token",
            "refresh_token":"fixture-rotate-a","test_token":true
        })),
    );
    read(ordinary, "/terminals/v1/list");
}

#[tokio::test]
async fn aggregate_refunds_distinguish_explicit_amounts_from_full_balance() {
    let (client, listener) = common::listener();
    let api = client.disbursement_refund();
    let partial = r#"{"id":100,"advanced_payment_id":60,"amount":4.70,"status":"approved"}"#;
    let full = r#"{"id":101,"advanced_payment_id":61,"amount":70.00,"status":"approved"}"#;
    let server = tokio::spawn(sequence::serve(
        listener,
        vec![
            (201, partial.into()),
            (200, format!(r#"{{"refunds":[{partial}]}}"#)),
            (201, full.into()),
            (200, format!(r#"{{"refunds":[{full}]}}"#)),
        ],
    ));
    let first = "60".parse().unwrap();
    let zero = disbursement_refund::CreateAll {
        amount: "0.00".parse().unwrap(),
    };
    assert!(matches!(
        api.create_all(&first, &zero, &key("reject-zero")).await,
        Err(Error::InvalidInput(_))
    ));
    let amount = disbursement_refund::CreateAll {
        amount: "4.70".parse().unwrap(),
    };
    let receipt = api
        .create_all(&first, &amount, &key("partial-all"))
        .await
        .unwrap();
    assert_eq!(receipt.amount.as_ref(), Some(&amount.amount));
    let list = api.list_all(&first).await.unwrap();
    let entry = single(list.refunds.as_deref());
    assert_eq!(entry.id, receipt.id);
    assert_eq!(entry.advanced_payment_id, Some(60));
    assert_eq!(entry.amount, receipt.amount);

    let second = "61".parse().unwrap();
    let receipt = api.total_all(&second, &key("total-all")).await.unwrap();
    let list = api.list_all(&second).await.unwrap();
    let entry = single(list.refunds.as_deref());
    assert_eq!(entry.id, receipt.id);
    assert_eq!(entry.advanced_payment_id, Some(61));
    assert_eq!(entry.amount, receipt.amount);
    assert_eq!(entry.amount.as_ref().unwrap().as_str(), "70.00");

    let requests = server.await.unwrap();
    let [partial, first, full, second] = requests.as_slice() else {
        panic!("expected four requests")
    };
    check(
        partial,
        "POST",
        "/v1/advanced_payments/60/refunds",
        Some("partial-all"),
        Some(serde_json::from_str(r#"{"amount":4.70}"#).unwrap()),
    );
    read(first, "/v1/advanced_payments/60/refunds");
    check(
        full,
        "POST",
        "/v1/advanced_payments/61/refunds",
        Some("total-all"),
        Some(json!({})),
    );
    read(second, "/v1/advanced_payments/61/refunds");
}
