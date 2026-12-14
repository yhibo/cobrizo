//! Synthetic customer, subscription and authorized-payment flows on loopback.
mod common;
#[path = "common/sequence.rs"]
mod sequence;

use cobrizo::{
    Client, Error, Failure, Field, IdempotencyKey, customer, customer_card, invoice, pre_approval,
    pre_approval_plan,
};
use common::Request;
use serde_json::{Value, json};
use tokio::task::JoinHandle;

fn key(intent: &str) -> IdempotencyKey {
    intent.parse().unwrap()
}

fn simulate(replies: Vec<(u16, Value)>) -> (Client, JoinHandle<Vec<Request>>) {
    let (client, listener) = common::listener();
    let replies = replies
        .into_iter()
        .map(|(s, body)| (s, body.to_string()))
        .collect();
    (client, tokio::spawn(sequence::serve(listener, replies)))
}

#[track_caller]
fn read(request: &Request, path: &str) {
    assert_eq!(request.method, "GET");
    assert_eq!(request.target, path);
    assert!(request.body.is_empty());
    assert!(!request.headers.contains_key("x-idempotency-key"));
}

#[track_caller]
fn write(request: &Request, route: &str, intent: &str, expected: Value) {
    assert_eq!(format!("{} {}", request.method, request.target), route);
    assert_eq!(request.headers["x-idempotency-key"], intent);
    assert_eq!(
        serde_json::from_str::<Value>(&request.body).unwrap(),
        expected
    );
}

#[track_caller]
fn single<T>(items: Option<&[T]>) -> &T {
    let Some([item]) = items else {
        panic!("expected exactly one result")
    };
    item
}

#[tokio::test]
async fn cardless_customer_lifecycle_tracks_one_profile_by_email_and_id() {
    let email = "Buyer+isolated@example.invalid";
    let empty = json!({"paging":{"total":0,"limit":2,"offset":0},"results":[]});
    let profile = json!({"id":"CU-42","email":email,"live_mode":false});
    let mut changed = profile.clone();
    changed["description"] = json!("Updated profile");
    // Node and Go return a customer on DELETE. The two subsequent reads
    // simulate absence without assuming immediate consistency at the provider.
    let (client, server) = simulate(vec![
        (200, empty.clone()),
        (201, profile.clone()),
        (200, profile.clone()),
        (
            200,
            json!({"paging":{"total":1,"limit":2,"offset":0},"results":[profile]}),
        ),
        (200, json!([])),
        (200, changed.clone()),
        (200, changed.clone()),
        (200, changed),
        (404, json!({"error":"not_found"})),
        (200, empty),
    ]);

    let customers = client.customer();
    let query = customer::Search {
        email: Some(email.into()),
        limit: Some(2),
        ..Default::default()
    };
    let before = customers.search(&query).await.unwrap();
    assert_eq!(before.paging.unwrap().total, Some(0));
    assert!(before.results.unwrap().is_empty());
    let input = customer::Create {
        email: Some(email.into()),
        ..Default::default()
    };
    let created = customers.create(&input, &key("create")).await.unwrap();
    let check_profile = |receipt: &customer::CustomerResponse| {
        assert_eq!(receipt.id.as_str(), "CU-42");
        assert_eq!(receipt.email.as_deref(), Some(email));
        assert_eq!(receipt.live_mode, Some(false));
    };
    check_profile(&created);
    let initial = customers.get(&created.id).await.unwrap();
    check_profile(&initial);
    assert!(initial.description.is_none());
    let found = customers.search(&query).await.unwrap();
    assert_eq!(found.paging.unwrap().total, Some(1));
    check_profile(single(found.results.as_deref()));
    assert!(customers.list_cards(&created.id).await.unwrap().is_empty());

    let patch = customer::Update {
        description: Field::Value("Updated profile".into()),
        ..Default::default()
    };
    let updated = customers
        .update(&created.id, &patch, &key("describe"))
        .await
        .unwrap();
    check_profile(&updated);
    assert_eq!(updated.description.as_deref(), Some("Updated profile"));
    let verified = customers.get(&created.id).await.unwrap();
    check_profile(&verified);
    assert_eq!(verified.description, updated.description);
    let removed = customers.remove(&created.id, &key("remove")).await.unwrap();
    check_profile(&removed);
    assert!(matches!(
        customers.get(&created.id).await,
        Err(Error::Request {
            kind: Failure::NotFound,
            status: Some(404),
            indeterminate: false,
            ..
        })
    ));
    let after = customers.search(&query).await.unwrap();
    assert_eq!(after.paging.unwrap().total, Some(0));
    assert!(after.results.unwrap().is_empty());

    let requests = server.await.unwrap();
    assert_eq!(requests.len(), 10);
    for index in [0, 3, 9] {
        read(
            &requests[index],
            "/v1/customers/search?email=Buyer%2Bisolated%40example.invalid&limit=2&offset=0",
        );
    }
    write(
        &requests[1],
        "POST /v1/customers",
        "create",
        json!({"email":email}),
    );
    for index in [2, 6, 8] {
        read(&requests[index], "/v1/customers/CU-42");
    }
    read(&requests[4], "/v1/customers/CU-42/cards");
    write(
        &requests[5],
        "PUT /v1/customers/CU-42",
        "describe",
        json!({"description":"Updated profile"}),
    );
    assert_eq!(requests[7].method, "DELETE");
    assert_eq!(requests[7].target, "/v1/customers/CU-42");
    assert_eq!(requests[7].headers["x-idempotency-key"], "remove");
    assert!(requests[7].body.is_empty());
}

#[tokio::test]
async fn customer_saves_a_token_once_then_selects_the_card_returned_by_the_api() {
    // Only an opaque token crosses the boundary. All identifiers are synthetic.
    let card = json!({
        "id":701, "customer_id":"CU1", "user_id":21, "live_mode":false,
        "first_six_digits":100000, "last_four_digits":1234,
        "cardholder":{"identification":{"type":"DNI","number":42}}
    });
    let profile = json!({
        "id":"CU1", "email":"member@example.invalid", "default_card":701,
        "cards":[card], "live_mode":false
    });
    let (client, server) = simulate(vec![
        (
            201,
            json!({
                "id":"CU1", "email":"member@example.invalid", "identification":{"number":42},
                "cards":[{}], "default_card":"", "live_mode":false
            }),
        ),
        (201, card.clone()),
        (200, json!([card])),
        (200, profile.clone()),
        (
            200,
            json!({"paging":{"total":1,"offset":0,"limit":2},"results":[profile]}),
        ),
    ]);

    let customers = client.customer();
    let input = customer::Create {
        email: Some("member@example.invalid".into()),
        ..Default::default()
    };
    let member = customers.create(&input, &key("customer")).await.unwrap();
    assert_eq!(member.email, input.email);
    assert_eq!(member.identification.unwrap().number.as_deref(), Some("42"));
    assert!(member.cards.is_none());
    let token = customer_card::Create {
        token: Some("fixture-save".into()),
        ..Default::default()
    };
    let saved = client
        .customer_card()
        .create(&member.id, &token, &key("save"))
        .await
        .unwrap();
    assert_eq!(saved.customer_id.as_deref(), Some(member.id.as_str()));
    assert_eq!(saved.user_id.as_deref(), Some("21"));
    assert_eq!(saved.first_six_digits.as_deref(), Some("100000"));
    assert_eq!(saved.last_four_digits.as_deref(), Some("1234"));
    let holder = saved.cardholder.unwrap().identification.unwrap();
    assert_eq!(holder.number.as_deref(), Some("42"));

    let cards = customers.list_cards(&member.id).await.unwrap();
    let [listed] = cards.as_slice() else {
        panic!("expected one saved card")
    };
    assert_eq!(listed.id, saved.id);
    assert_eq!(listed.customer_id, saved.customer_id);
    assert_eq!(listed.first_six_digits, saved.first_six_digits);
    assert_eq!(listed.last_four_digits, saved.last_four_digits);
    let patch = customer::Update {
        default_card: Field::Value(listed.id.as_str().to_owned()),
        ..Default::default()
    };
    let updated = customers
        .update(&member.id, &patch, &key("select"))
        .await
        .unwrap();
    assert_eq!(updated.default_card.as_deref(), Some(saved.id.as_str()));
    let search = customer::Search {
        email: member.email,
        limit: Some(2),
        ..Default::default()
    };
    let page = customers.search(&search).await.unwrap();
    let current = single(page.results.as_deref());
    assert_eq!(current.id, member.id);
    assert_eq!(current.default_card, updated.default_card);
    let linked = single(current.cards.as_deref());
    assert_eq!(linked.id, saved.id);
    assert_eq!(linked.user_id, saved.user_id);
    assert_eq!(current.live_mode, Some(false));
    assert_eq!(saved.live_mode, Some(false));
    assert_eq!(linked.live_mode, Some(false));

    let requests = server.await.unwrap();
    write(
        &requests[0],
        "POST /v1/customers",
        "customer",
        json!({"email":"member@example.invalid"}),
    );
    write(
        &requests[1],
        "POST /v1/customers/CU1/cards",
        "save",
        json!({"token":"fixture-save"}),
    );
    read(&requests[2], "/v1/customers/CU1/cards");
    write(
        &requests[3],
        "PUT /v1/customers/CU1",
        "select",
        json!({"default_card":"701"}),
    );
    read(
        &requests[4],
        "/v1/customers/search?email=member%40example.invalid&limit=2&offset=0",
    );
}

#[test]
fn only_the_documented_customer_placeholder_means_unavailable_card_details() {
    let decode = serde_json::from_str::<customer::CustomerResponse>;
    let missing = decode(r#"{"id":"CU1","cards":[ { } ]}"#).unwrap();
    assert!(missing.cards.is_none());
    let empty = decode(r#"{"id":"CU1","cards":[]}"#).unwrap();
    assert!(empty.cards.unwrap().is_empty());
    for invalid in [
        r#"{"id":"CU1","cards":[{},{"id":"71"}]}"#,
        r#"{"id":"CU1","cards":[{"last_four_digits":1234}]}"#,
        r#"{"id":"CU1","cards":[{"id":71,"user_id":-1}]}"#,
        r#"{"id":"CU1","default_card":0.5}"#,
    ] {
        assert!(decode(invalid).is_err(), "{invalid}");
    }
    assert!(serde_json::from_str::<customer_card::CustomerCardResponse>("{}").is_err());
    let card: customer_card::CustomerCardResponse =
        serde_json::from_str(r#"{"id":"71","last_four_digits":"0012"}"#).unwrap();
    assert_eq!(card.last_four_digits.as_deref(), Some("0012"));
}

#[tokio::test]
async fn a_subscription_inherits_the_updated_plan_and_keeps_the_external_reference() {
    let recurring = json!({
        "frequency":1, "frequency_type":"months", "transaction_amount":1250.75, "currency_id":"ARS"
    });
    let plan = json!({
        "id":"PLAN1", "reason":"Monthly access", "status":"active",
        "back_url":"https://example.invalid/return", "auto_recurring":recurring
    });
    let subscription = json!({
        "id":"SUB1", "preapproval_plan_id":"PLAN1", "external_reference":9007199254740993_u64,
        "status":"authorized", "payer_id":22, "card_id":702, "auto_recurring":recurring
    });
    let (client, server) = simulate(vec![
        (
            201,
            json!({"id":"PLAN1","reason":"Membership","status":"active"}),
        ),
        (200, plan.clone()),
        (200, plan),
        (201, subscription.clone()),
        (200, subscription),
    ]);

    let plans = client.pre_approval_plan();
    let body = json!({
        "reason":"Membership", "back_url":"https://example.invalid/return",
        "auto_recurring":recurring
    });
    let input = serde_json::from_value(body.clone()).unwrap();
    let created = plans.create(&input, &key("plan")).await.unwrap();
    let change = pre_approval_plan::Update {
        reason: Field::Value("Monthly access".into()),
        ..Default::default()
    };
    let updated = plans
        .update(&created.id, &change, &key("rename"))
        .await
        .unwrap();
    assert_eq!(updated.id, created.id);
    let current = plans.get(&updated.id).await.unwrap();
    assert_eq!(current.reason.as_deref(), Some("Monthly access"));
    assert_eq!(current.status.as_deref(), Some("active"));
    let terms = current.auto_recurring.unwrap();
    assert_eq!(
        terms.transaction_amount.as_ref().unwrap().as_str(),
        "1250.75"
    );

    // A new one-use token authorizes this subscription. The plan supplies the schedule.
    let enroll = pre_approval::Create {
        preapproval_plan_id: Some(current.id.as_str().to_owned()),
        payer_email: Some("member@example.invalid".into()),
        card_token_id: Some("fixture-enroll".into()),
        external_reference: Some("9007199254740993".into()),
        status: Some("authorized".into()),
        back_url: current.back_url,
        ..Default::default()
    };
    let subscriptions = client.pre_approval();
    let enrolled = subscriptions.create(&enroll, &key("enroll")).await.unwrap();
    assert_eq!(enrolled.external_reference, enroll.external_reference);
    assert_eq!(enrolled.preapproval_plan_id, enroll.preapproval_plan_id);
    let verified = subscriptions.get(&enrolled.id).await.unwrap();
    assert_eq!(verified.id, enrolled.id);
    assert_eq!(verified.status.as_deref(), Some("authorized"));
    assert_eq!(verified.external_reference, enroll.external_reference);
    assert_eq!(verified.card_id.unwrap().as_str(), "702");
    let actual = verified.auto_recurring.unwrap();
    assert_eq!(actual.frequency, terms.frequency);
    assert_eq!(actual.frequency_type, terms.frequency_type);
    assert_eq!(actual.currency_id, terms.currency_id);
    assert_eq!(actual.transaction_amount, terms.transaction_amount);

    let requests = server.await.unwrap();
    write(&requests[0], "POST /preapproval_plan", "plan", body);
    write(
        &requests[1],
        "PUT /preapproval_plan/PLAN1",
        "rename",
        json!({"reason":"Monthly access"}),
    );
    read(&requests[2], "/preapproval_plan/PLAN1");
    write(
        &requests[3],
        "POST /preapproval",
        "enroll",
        json!({
            "preapproval_plan_id":"PLAN1", "payer_email":"member@example.invalid",
            "card_token_id":"fixture-enroll", "external_reference":"9007199254740993",
            "status":"authorized", "back_url":"https://example.invalid/return"
        }),
    );
    read(&requests[4], "/preapproval/SUB1");
}

fn status_patch(status: &str) -> pre_approval::Update {
    pre_approval::Update {
        status: Field::Value(status.into()),
        ..Default::default()
    }
}

#[tokio::test]
async fn ambiguous_pause_is_checked_before_resume_and_cancellation_is_final() {
    let paused = json!({
        "id":"SUB1", "payer_id":22, "preapproval_plan_id":"PLAN1",
        "external_reference":"membership-A", "status":"paused"
    });
    let cancelled = json!({"id":"SUB1","status":"cancelled"});
    let (client, server) = simulate(vec![
        (
            200,
            json!({"id":"SUB1","status":"authorized","payer_id":22,"preapproval_plan_id":"PLAN1"}),
        ),
        (503, json!({})),
        (
            200,
            json!({"paging":{"total":1,"limit":2,"offset":0},"results":[paused]}),
        ),
        (200, paused),
        (
            200,
            json!({"id":"SUB1","status":"authorized","next_payment_date":"2030-03-02T00:00:00Z"}),
        ),
        (200, cancelled.clone()),
        (400, json!({"message":"subscription already cancelled"})),
        (200, cancelled),
    ]);
    let subscriptions = client.pre_approval();
    let id = "SUB1".parse().unwrap();
    let start = subscriptions.get(&id).await.unwrap();
    assert_eq!(start.status.as_deref(), Some("authorized"));
    let error = subscriptions
        .update(&start.id, &status_patch("paused"), &key("pause"))
        .await
        .unwrap_err();
    assert!(matches!(
        error,
        Error::Request {
            kind: Failure::Server,
            status: Some(503),
            indeterminate: true,
            ..
        }
    ));
    let search = pre_approval::Search {
        status: Some("paused".into()),
        payer_id: start.payer_id,
        preapproval_plan_id: start.preapproval_plan_id.clone(),
        limit: Some(2),
        ..Default::default()
    };
    let matches = subscriptions.search(&search).await.unwrap();
    assert_eq!(matches.paging.unwrap().total, Some(1));
    let found = single(matches.results.as_deref());
    assert_eq!(found.id.as_ref(), Some(&start.id));
    let current = subscriptions.get(&start.id).await.unwrap();
    assert_eq!(current.status.as_deref(), Some("paused"));
    assert_eq!(current.status, found.status);
    assert_eq!(current.payer_id, start.payer_id);
    assert_eq!(current.preapproval_plan_id, start.preapproval_plan_id);
    assert_eq!(
        current.external_reference.as_deref(),
        Some(found.external_reference.as_ref().unwrap().as_str())
    );

    let resume = status_patch("authorized");
    let active = subscriptions
        .update(&current.id, &resume, &key("resume"))
        .await
        .unwrap();
    assert_eq!(active.status.as_deref(), Some("authorized"));
    assert_eq!(
        active.next_payment_date.unwrap().as_str(),
        "2030-03-02T00:00:00Z"
    );
    let ended = subscriptions
        .update(&active.id, &status_patch("cancelled"), &key("stop"))
        .await
        .unwrap();
    assert_eq!(ended.status.as_deref(), Some("cancelled"));
    // A simulated stale writer tries a forbidden transition. Only the provider knows the current status.
    let error = subscriptions
        .update(&ended.id, &resume, &key("stale"))
        .await
        .unwrap_err();
    assert!(matches!(
        error,
        Error::Request {
            kind: Failure::BadRequest,
            status: Some(400),
            indeterminate: false,
            ..
        }
    ));
    let final_state = subscriptions.get(&id).await.unwrap();
    assert_eq!(final_state.status, ended.status);

    let requests = server.await.unwrap();
    for index in [0, 3, 7] {
        read(&requests[index], "/preapproval/SUB1");
    }
    read(
        &requests[2],
        "/preapproval/search?limit=2&offset=0&payer_id=22&preapproval_plan_id=PLAN1&status=paused",
    );
    for (index, intent, status) in [
        (1, "pause", "paused"),
        (4, "resume", "authorized"),
        (5, "stop", "cancelled"),
        (6, "stale", "authorized"),
    ] {
        write(
            &requests[index],
            "PUT /preapproval/SUB1",
            intent,
            json!({"status":status}),
        );
    }
}

// Pausing stops future charges. An existing one can still settle or exhaust retries.
// See https://www.mercadopago.com.ar/developers/es/docs/subscriptions/subscription-management
#[tokio::test]
async fn processed_invoice_does_not_imply_an_approved_payment() {
    for (state, detail) in [
        ("approved", "accredited"),
        ("rejected", "cc_rejected_insufficient_amount"),
    ] {
        let charge = json!({
            "id":301, "preapproval_id":"SUB1", "type":"scheduled", "currency_id":"ARS",
            "external_reference":9007199254740993_u64, "transaction_amount":"1250.75",
            "status":"processed", "summarized":"done", "retry_attempt":4,
            "payment":{"id":901,"status":state,"status_detail":detail}
        });
        let (client, server) = simulate(vec![
            (
                200,
                json!({"id":"SUB1","status":"paused","external_reference":"9007199254740993"}),
            ),
            (
                200,
                json!({"paging":{"offset":0,"limit":12,"total":1},"results":[charge]}),
            ),
            (200, charge),
            (
                200,
                json!({
                    "id":901, "status":state, "status_detail":detail, "currency_id":"ARS",
                    "transaction_amount":1250.75, "live_mode":false
                }),
            ),
        ]);
        let sub = client
            .pre_approval()
            .get(&"SUB1".parse().unwrap())
            .await
            .unwrap();
        assert_eq!(sub.status.as_deref(), Some("paused"));
        let invoices = client.invoice();
        let query = invoice::Search {
            preapproval_id: Some(sub.id.as_str().into()),
            ..Default::default()
        };
        let page = invoices.search(&query).await.unwrap();
        assert_eq!(page.paging.unwrap().total, Some(1));
        let row = single(page.results.as_deref());
        assert_eq!(row.preapproval_id, query.preapproval_id);
        assert_eq!(row.external_reference, sub.external_reference);
        let invoice = invoices.get(&row.id).await.unwrap();
        assert_eq!(invoice.id, row.id);
        assert_eq!(invoice.external_reference, row.external_reference);
        assert_eq!(invoice.preapproval_id, row.preapproval_id);
        assert_eq!(invoice.status.as_deref(), Some("processed"));
        assert_eq!(invoice.summarized.as_deref(), Some("done"));
        let linked = invoice.payment.unwrap();
        assert_eq!(linked.id, row.payment.as_ref().unwrap().id);
        let payment = client
            .payment()
            .get(linked.id.as_ref().unwrap())
            .await
            .unwrap();
        assert_eq!(Some(payment.id), linked.id);
        assert_eq!(payment.status, linked.status);
        assert_eq!(payment.status.as_deref(), Some(state));
        assert_eq!(payment.status_detail.as_deref(), Some(detail));
        assert_eq!(payment.currency_id, invoice.currency_id);
        assert_eq!(payment.transaction_amount, invoice.transaction_amount);

        let requests = server.await.unwrap();
        read(&requests[0], "/preapproval/SUB1");
        read(
            &requests[1],
            "/authorized_payments/search?limit=12&offset=0&preapproval_id=SUB1",
        );
        read(&requests[2], "/authorized_payments/301");
        read(&requests[3], "/v1/payments/901");
    }
}

#[tokio::test]
async fn invoice_search_validates_the_merged_query_before_dispatch() {
    let (client, request) = common::mock(200, r#"{"results":[]}"#);
    let invoices = client.invoice();
    for input in [
        json!({}),
        json!({"limit":7,"offset":1}),
        json!({"filters":{"status":"processed"}}),
        json!({"preapproval_id":" "}),
        json!({"payment_id":32,"limit":0}),
        json!({"id":42,"limit":16}),
        json!({"filters":{"PAYER_ID":"-1"}}),
        json!({"filters":{"Payment_Id":"3.2"}}),
        json!({"filters":{"ID":"18446744073709551616"}}),
        json!({"filters":{"PreApproval_Id":"","payer_id":"22"}}),
        json!({"id":42,"filters":{"token":"fixture"}}),
    ] {
        let query = serde_json::from_value(input.clone()).unwrap();
        assert!(
            matches!(invoices.search(&query).await, Err(Error::InvalidInput(_))),
            "{input}"
        );
    }
    let mixed = invoice::Search {
        filters: [
            ("PAYER_ID".into(), "7".into()),
            ("PreApproval_Id".into(), "SUB1".into()),
        ]
        .into(),
        payer_id: Some(22),
        limit: Some(15),
        offset: Some(15),
        ..Default::default()
    };
    let page = invoices.search(&mixed).await.unwrap();
    assert!(page.results.unwrap().is_empty());
    read(
        &request.await.unwrap(),
        "/authorized_payments/search?limit=15&offset=15&payer_id=22&preapproval_id=SUB1",
    );
}

#[tokio::test]
async fn invoice_search_accepts_each_identifier_alone_as_a_field_or_filter() {
    for (name, value) in [
        ("id", json!(301)),
        ("payment_id", json!(901)),
        ("payer_id", json!(22)),
        ("preapproval_id", json!("SUB1")),
    ] {
        let raw = value
            .as_str()
            .map(str::to_owned)
            .unwrap_or_else(|| value.to_string());
        let field: invoice::Search =
            serde_json::from_value(json!({(name):value, "limit":1})).unwrap();
        let filter = invoice::Search {
            filters: [(name.to_uppercase(), raw.clone())].into(),
            limit: Some(1),
            ..Default::default()
        };
        let (client, server) = simulate(vec![
            (200, json!({"results":[]})),
            (200, json!({"results":[]})),
        ]);
        client.invoice().search(&field).await.unwrap();
        client.invoice().search(&filter).await.unwrap();
        let requests = server.await.unwrap();
        assert_eq!(requests[0].target, requests[1].target);
        let (path, query) = requests[0].target.split_once('?').unwrap();
        assert_eq!(path, "/authorized_payments/search");
        let mut pairs: Vec<_> = query.split('&').collect();
        let identifier = format!("{name}={raw}");
        let mut expected = ["limit=1", "offset=0", identifier.as_str()];
        pairs.sort_unstable();
        expected.sort_unstable();
        assert_eq!(pairs, expected);
    }
}

#[test]
fn recurring_references_keep_leading_zeros_and_reject_non_integer_numbers() {
    for raw in [r#""0012""#, "null", "-1", "1.5", "2e3", "true", "{}"] {
        let payload = format!(r#"{{"id":"fixture","external_reference":{raw}}}"#);
        let charge = serde_json::from_str::<invoice::InvoiceResponse>(&payload);
        let subscription = serde_json::from_str::<pre_approval::PreApprovalResponse>(&payload);
        match raw {
            r#""0012""# | "null" => {
                let expected = (raw != "null").then_some("0012");
                assert_eq!(charge.unwrap().external_reference.as_deref(), expected);
                assert_eq!(
                    subscription.unwrap().external_reference.as_deref(),
                    expected
                );
            }
            _ => {
                assert!(charge.is_err(), "{raw}");
                assert!(subscription.is_err(), "{raw}");
            }
        }
    }
}

#[test]
fn only_provider_receipts_accept_numeric_identity_fields() {
    let customer = json!({"identification":{"number":42}});
    assert!(serde_json::from_value::<customer::Create>(customer.clone()).is_err());
    assert!(serde_json::from_value::<customer::Update>(customer.clone()).is_err());
    let holder = json!({"cardholder": customer});
    assert!(serde_json::from_value::<customer_card::Update>(holder).is_err());
    let input = json!({"cardholder":{"identification":{"number":"0042"}}});
    let update: customer_card::Update = serde_json::from_value(input.clone()).unwrap();
    assert_eq!(serde_json::to_value(update).unwrap(), input);

    let response: customer::CustomerResponse = serde_json::from_value(json!({
        "id":"42","identification":{"number":42},
        "cards":[{"id":"1","cardholder":{"identification":{"number":42}}}]
    }))
    .unwrap();
    assert_eq!(
        response.identification.unwrap().number.as_deref(),
        Some("42")
    );
    let holder = response.cards.unwrap().pop().unwrap().cardholder.unwrap();
    assert_eq!(holder.identification.unwrap().number.as_deref(), Some("42"));
    let card: customer_card::CustomerCardResponse = serde_json::from_value(json!({
        "id":"1","cardholder":{"identification":{"number":42}}
    }))
    .unwrap();
    assert_eq!(
        card.cardholder
            .unwrap()
            .identification
            .unwrap()
            .number
            .as_deref(),
        Some("42")
    );
}

#[tokio::test]
async fn a_token_lookup_tracks_the_saved_card_even_if_the_token_is_no_longer_active() {
    // The caller already holds a synthetic saved-card ID. No raw card data.
    let (client, server) = simulate(vec![
        (
            201,
            json!({"id":"one-use","card_id":"C7","status":"active","live_mode":false}),
        ),
        (
            200,
            json!({"id":"one-use","card_id":"C7","status":"used","live_mode":false}),
        ),
    ]);
    let input = cobrizo::card_token::Create {
        card_id: Some("C7".into()),
        customer_id: Some("CU1".into()),
        ..Default::default()
    };
    let tokens = client.card_token();
    let fresh = tokens.create(&input, &key("saved-card")).await.unwrap();
    assert_eq!(fresh.card_id, input.card_id);
    assert_eq!(fresh.status.as_deref(), Some("active"));
    assert!(!format!("{fresh:?}").contains("one-use"));
    let readback = tokens.get(&fresh.id).await.unwrap();
    assert_eq!(readback.id, fresh.id);
    assert_eq!(readback.card_id, fresh.card_id);
    assert_eq!(readback.live_mode, Some(false));
    assert_eq!(readback.status.as_deref(), Some("used"));
    let requests = server.await.unwrap();
    write(
        &requests[0],
        "POST /v1/card_tokens",
        "saved-card",
        json!({"card_id":"C7","customer_id":"CU1"}),
    );
    read(&requests[1], "/v1/card_tokens/one-use");
}

#[test]
fn subscription_reference_and_date_types_agree_across_endpoints() {
    use pre_approval::{PreApprovalResponse, PreApprovalResults, PreApprovalUpdateResponse};
    fn read<T: serde::de::DeserializeOwned + serde::Serialize>(body: &str) -> Option<Value> {
        let decoded: T = serde_json::from_str(body).ok()?;
        Some(serde_json::to_value(decoded).unwrap())
    }
    let observations = |body: &str| {
        [
            read::<PreApprovalResponse>(body),
            read::<PreApprovalUpdateResponse>(body),
            read::<PreApprovalResults>(body),
        ]
    };
    for (input, expected) in [
        (json!(""), Some(json!(""))),
        (json!("."), Some(json!("."))),
        (json!(".."), Some(json!(".."))),
        (json!("0012"), Some(json!("0012"))),
        (json!(9007199254740993_u64), Some(json!("9007199254740993"))),
        (Value::Null, None),
    ] {
        let mut body = json!({"id":"sub","external_reference":input,"date_created":"2026-12-13T00:00:00Z","next_payment_date":"2027-01-13T00:00:00Z","last_modified":"2026-12-13T00:01:00Z"});
        let observed = observations(&body.to_string());
        if let Some(text) = expected {
            body["external_reference"] = text;
        } else {
            body.as_object_mut().unwrap().remove("external_reference");
        }
        assert!(
            observed.iter().all(|item| item.as_ref() == Some(&body)),
            "{observed:?}"
        );
    }
    let minimal = json!({"id":"sub"});
    for item in observations(&minimal.to_string()) {
        assert_eq!(item.as_ref(), Some(&minimal));
    }
    for body in [
        json!({"id":"sub","date_created":42}),
        json!({"id":"sub","last_modified":42}),
        json!({"id":"sub","next_payment_date":42}),
        json!({"id":"sub","external_reference":-7}),
        json!({"id":"sub","external_reference":2.5}),
    ] {
        assert!(observations(&body.to_string()).iter().all(Option::is_none));
    }
}

#[test]
fn customer_pages_and_saved_cards_require_named_identifiers() {
    // Positional values could supply both an identifier and a test-mode flag.
    let mut profile = vec![Value::Null; 21];
    profile[0] = json!("CU1");
    profile[16] = json!(false);
    let mut card = vec![Value::Null; 16];
    card[0] = json!("CARD1");
    card[1] = json!("CU1");
    card[13] = json!(false);
    let accepted = [
        serde_json::from_value::<customer::CustomerSearchResultsPage>(json!([[], null])).is_ok(),
        serde_json::from_value::<customer::CustomerSearchResultsPage>(
            json!({"results":[],"paging":[0,0,1]}),
        )
        .is_ok(),
        serde_json::from_value::<customer::CustomerSearchResultsPage>(json!({"results":[profile]}))
            .is_ok(),
        serde_json::from_value::<customer::CustomerResponse>(json!({"id":"CU1","cards":[card]}))
            .is_ok(),
        serde_json::from_value::<customer::CustomerCardResponse>(json!(card)).is_ok(),
        serde_json::from_value::<customer_card::CustomerCardResponse>(json!(card)).is_ok(),
    ];
    assert_eq!(accepted, [false; 6]);
}

#[test]
fn customer_and_card_receipts_reject_duplicate_ids_and_mode_flags() {
    // Parse bytes directly. A JSON map would discard repeated keys before decoding.
    for body in [
        r#"{"id":"A","id":"B"}"#,
        r#"{"id":"A","live_mode":true,"live_mode":false}"#,
    ] {
        assert!(serde_json::from_str::<customer::CustomerResponse>(body).is_err());
        assert!(serde_json::from_str::<customer::CustomerCardResponse>(body).is_err());
        assert!(serde_json::from_str::<customer_card::CustomerCardResponse>(body).is_err());
        let nested = format!(r#"{{"id":"CU1","cards":[{body}]}}"#);
        assert!(serde_json::from_str::<customer::CustomerResponse>(&nested).is_err());
    }
}

#[tokio::test]
async fn email_only_customer_search_uses_go_defaults_and_preserves_reported_mode() {
    let email = "Buyer+alias@example.invalid";
    let query = customer::Search {
        email: Some(email.into()),
        ..Default::default()
    };
    for results in [
        vec![],
        vec![json!({"id":"CU1","email":email})],
        vec![json!({"id":"CU1","email":email,"live_mode":false})],
        vec![json!({"id":"CU1","email":email,"live_mode":true})],
    ] {
        let response = json!({
            "paging":{"limit":10,"offset":0,"total":results.len()},
            "results":results
        });
        let (client, rx) = common::mock(200, &response.to_string());
        let page = client.customer().search(&query).await.unwrap();
        read(
            &rx.await.unwrap(),
            "/v1/customers/search?email=Buyer%2Balias%40example.invalid&limit=30&offset=0",
        );
        assert_eq!(serde_json::to_value(page).unwrap(), response);
    }
}

#[tokio::test]
async fn empty_customer_search_preserves_the_exact_email_and_page() {
    let response = json!({"paging":{"limit":1,"offset":0,"total":0},"results":[]});
    let (client, rx) = common::mock(200, &response.to_string());
    let query = customer::Search {
        email: Some("buyer+demo@example.invalid".into()),
        limit: Some(1),
        offset: Some(0),
        ..Default::default()
    };
    let page = client.customer().search(&query).await.unwrap();
    read(
        &rx.await.unwrap(),
        "/v1/customers/search?email=buyer%2Bdemo%40example.invalid&limit=1&offset=0",
    );
    assert!(page.results.as_ref().is_some_and(Vec::is_empty));
    assert_eq!(serde_json::to_value(page).unwrap(), response);
    assert!(!format!("{query:?}").contains("buyer+demo"));
    for body in [r#"{}"#, r#"{"results":null}"#] {
        let page: customer::CustomerSearchResultsPage = serde_json::from_str(body).unwrap();
        assert!(page.results.is_none());
    }
}
