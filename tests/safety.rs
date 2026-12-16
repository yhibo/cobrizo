mod common;
#[path = "common/sequence.rs"]
mod sequence;

use cobrizo::{
    Client, Error, Failure, Id, IdempotencyKey, Options,
    order::{Events, Refund},
};
use serde_json::json;
use std::time::Duration;
use tokio::io::AsyncWriteExt;
fn id() -> Id {
    "ORD1".parse().unwrap()
}
fn key() -> IdempotencyKey {
    "one-intent".parse().unwrap()
}

#[tokio::test]
async fn point_only_simulation_rejects_invalid_combinations_before_dispatch() {
    let (client, rx) = common::mock(204, "");
    for data in [
        json!({"status":"not_known"}),
        json!({"status":"processed","status_detail":"insufficient_amount"}),
        json!({"status":"failed","status_detail":"accredited"}),
        json!({"status":"canceled","payment_method_id":"visa"}),
        json!({"status":"expired","status_detail":"accredited"}),
        json!({"status":"processed","payment_method_id":"unknown"}),
        json!({"status":"processed","payment_method_type":"credit_card","installments":0}),
        json!({"status":"processed","payment_method_type":"debit_card","installments":2}),
        json!({"status":"processed","payment_method_type":"unknown"}),
    ] {
        let e: Events = serde_json::from_value(data).unwrap();
        assert!(matches!(
            client.order().events(&id(), &e, &key()).await,
            Err(Error::InvalidInput(_))
        ));
    }
    let e:Events=serde_json::from_value(json!({"status":"failed","status_detail":"insufficient_amount","payment_method_type":"credit_card","installments":2,"payment_method_id":"visa"})).unwrap();
    client.order().events(&id(), &e, &key()).await.unwrap();
    let request = rx.await.unwrap();
    assert_eq!(request.method, "POST");
    assert_eq!(request.target, "/v1/orders/ORD1/events");
    assert_eq!(request.headers["x-idempotency-key"], "one-intent");
    assert!(request.body.contains("insufficient_amount"));
}
#[tokio::test]
async fn online_partial_refunds_preserve_scale_and_send_one_payment() {
    let payment = || "PAY1".parse().unwrap();
    for amount in ["0", "0.00", "1.2", "1.230", "0.001"] {
        assert!(matches!(
            Refund::online_partial(payment(), amount.parse().unwrap()),
            Err(Error::InvalidInput(_))
        ));
    }
    for amount in ["1", "0.01", "501.00", "1.20"] {
        let (client, request) = common::mock(201, r#"{"id":"ORD1"}"#);
        let partial = Refund::online_partial(payment(), amount.parse().unwrap()).unwrap();
        client
            .order()
            .refund(&id(), &partial, &key())
            .await
            .unwrap();
        let sent = request.await.unwrap();
        assert_eq!(sent.method, "POST");
        assert_eq!(sent.target, "/v1/orders/ORD1/refund");
        assert_eq!(sent.headers["x-idempotency-key"], "one-intent");
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&sent.body).unwrap(),
            json!({"transactions":[{"id":"PAY1","amount":amount}]})
        );
    }
}

#[tokio::test]
async fn partial_refunds_cannot_fall_back_to_full() {
    let (c, rx) = common::mock(201, r#"{"id":"ORD1"}"#);
    for data in [
        json!({}),
        json!({"transactions":[]}),
        json!({"transactions":[{}]}),
        json!({"transactions":[{"id":"x","amount":"0.00"}]}),
        json!({"transactions":[{"id":"x","amount":"1"},{"id":"x","amount":"1"}]}),
        json!({"splits":[]}),
        json!({"splits":[{"user_id":0,"amount":"1"}]}),
        json!({"splits":[{"user_id":5}]}),
        json!({"splits":[{"receiver_id":"5","amount":null}]}),
        json!({"splits":[{"receiver_id":" 5","amount":"1"}]}),
        json!({"splits":[{"receiver_id":"a","amount":"1"},{"user_id":5,"amount":"2"}]}),
        json!({"splits":[{"receiver_id":"a","amount":"1"},{"receiver_id":"a","amount":"2"}]}),
        json!({"splits":[{"user_id":5,"amount":"1"},{"user_id":5,"amount":"2"}]}),
        json!({"splits":[{"user_id":2,"amount":"1"}],"transactions":[]}),
    ] {
        let body: Refund = serde_json::from_value(data).unwrap();
        assert!(matches!(
            c.order().refund(&id(), &body, &key()).await,
            Err(Error::InvalidInput(_))
        ));
    }
    c.order().refund_total(&id(), &key()).await.unwrap();
    assert!(rx.await.unwrap().body.is_empty());
    for data in ["{}", r#"{"amount":null}"#, r#"{"value":10}"#] {
        assert!(serde_json::from_str::<cobrizo::payment_refund::Create>(data).is_err());
    }
}
#[tokio::test]
async fn invalid_success_cannot_confirm_a_write() {
    for body in ["", "null", "{}", r#"{"error":"bad"}"#] {
        let (c, _) = common::mock(201, body);
        let err = c
            .payment()
            .create(&Default::default(), &key())
            .await
            .unwrap_err();
        assert!(err.is_indeterminate());
        let (c, _) = common::mock(201, body);
        assert!(
            c.order()
                .create(&Default::default(), &key())
                .await
                .unwrap_err()
                .is_indeterminate()
        );
        let (c, _) = common::mock(201, body);
        assert!(
            c.oauth()
                .refresh(&Default::default(), &key())
                .await
                .unwrap_err()
                .is_indeterminate()
        );
    }
    let (c, _) = common::mock(200, "");
    let event: Events = serde_json::from_str(r#"{"status":"processed"}"#).unwrap();
    assert!(
        c.order()
            .events(&id(), &event, &key())
            .await
            .unwrap_err()
            .is_indeterminate()
    );
}
#[tokio::test]
async fn parallel_writes_and_terminal_header_are_isolated() {
    let (client, listener) = common::listener();
    let mut jobs = tokio::task::JoinSet::new();
    for i in 0..12 {
        let client = client
            .with_options(Options {
                meli_session_id: Some(format!("session-{i}")),
                ..Default::default()
            })
            .unwrap();
        jobs.spawn(async move {
            let k = format!("intent-{i}").parse().unwrap();
            let id = format!("ORD{i}").parse().unwrap();
            if i % 2 == 0 {
                client.order().cancel_at_terminal(&id, &k).await
            } else {
                client.order().cancel(&id, &k).await
            }
        });
    }
    for _ in 0..12 {
        let (mut socket, _) = listener.accept().await.unwrap();
        let req = common::read(&mut socket).await;
        let n = req
            .target
            .trim_start_matches("/v1/orders/ORD")
            .trim_end_matches("/cancel")
            .parse::<u32>()
            .unwrap();
        assert_eq!(req.headers["x-idempotency-key"], format!("intent-{n}"));
        assert_eq!(req.headers["x-meli-session-id"], format!("session-{n}"));
        assert_eq!(
            req.headers
                .get("x-allow-cancelable-status")
                .map(String::as_str),
            (n % 2 == 0).then_some("at_terminal")
        );
        socket
            .write_all(
                b"HTTP/1.1 200 OK\r\nContent-Length: 10\r\nConnection: close\r\n\r\n{\"id\":\"1\"}",
            )
            .await
            .unwrap();
    }
    while let Some(result) = jobs.join_next().await {
        result.unwrap().unwrap();
    }
}
#[tokio::test]
async fn same_intent_preserves_payload_and_reconciles_conflict() {
    let (client, server) = common::listener();
    let task = tokio::spawn(async move {
        let mut requests = Vec::new();
        for status in [503, 409] {
            let (mut s, _) = server.accept().await.unwrap();
            requests.push(common::read(&mut s).await);
            s.write_all(format!("HTTP/1.1 {status} Error\r\nContent-Length: 0\r\nConnection: close\r\nx-request-id: 12345678-1234-1234-1234-123456789abc\r\n\r\n").as_bytes()).await.unwrap();
        }
        requests
    });
    for expected in [Failure::Server, Failure::Conflict] {
        let error = client.payment().cancel(&id(), &key()).await.unwrap_err();
        assert!(
            matches!(error,Error::Request{kind,indeterminate:true,request_id:Some(_),..} if kind==expected)
        );
    }
    let r = task.await.unwrap();
    assert_eq!(r[0].body, r[1].body);
    assert_eq!(
        r[0].headers["x-idempotency-key"],
        r[1].headers["x-idempotency-key"]
    );
}
#[tokio::test]
async fn search_all_advances_by_actual_count_without_prefetch() {
    let (c, listener) = common::listener();
    let server = tokio::spawn(async move {
        for i in 0..2 {
            let (mut s, _) = listener.accept().await.unwrap();
            let r = common::read(&mut s).await;
            assert!(r.target.contains(&format!("offset={i}")));
            assert!(r.target.contains("limit=100"));
            let body = format!(r#"{{"results":[{{"id":{i}}}],"paging":{{"total":2}}}}"#);
            s.write_all(
                format!(
                    "HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{body}",
                    body.len()
                )
                .as_bytes(),
            )
            .await
            .unwrap();
        }
    });
    let mut items = c.customer().search_all(&Default::default());
    for i in 0..2 {
        assert_eq!(
            items.next().await.unwrap().unwrap().id.as_str(),
            i.to_string()
        );
    }
    assert!(items.next().await.unwrap().is_none());
    server.await.unwrap();
}
#[test]
fn subscription_and_fractional_fee_shapes() {
    let sub:cobrizo::pre_approval::PreApprovalResponse=serde_json::from_str(r#"{"id":"sub","auto_recurring":{"free_trial":{"frequency":1,"frequency_type":"months"}},"first_invoice_offset":7,"payment_method_id":"account_money","summarized":{"quotas":6,"last_charged_amount":100}}"#).unwrap();
    assert_eq!(
        sub.auto_recurring.unwrap().free_trial.unwrap().frequency,
        Some(1)
    );
    let fees: cobrizo::payment::Amounts =
        serde_json::from_str(r#"{"original":1.23,"refunded":0.17}"#).unwrap();
    assert_eq!(fees.refunded.unwrap().as_str(), "0.17");
}
#[test]
fn options_are_bounded() {
    let c = Client::loopback("127.0.0.1:1".parse().unwrap()).unwrap();
    for timeout in [Duration::ZERO, Duration::MAX] {
        assert!(
            c.with_options(Options {
                timeout: Some(timeout),
                ..Default::default()
            })
            .is_err()
        );
    }
}

#[test]
fn orders_decode_both_discount_forms_and_explicit_split_targets() {
    for value in [
        r#"{"type":"account_money"}"#,
        r#"[{"type":"account_money"}]"#,
    ] {
        let raw =
            format!(r#"{{"id":"ORD1","transactions":{{"payments":[{{"discounts":{value}}}]}}}}"#);
        let order: cobrizo::order::OrderResponse = serde_json::from_str(&raw).unwrap();
        assert_eq!(
            order.transactions.unwrap().payments.unwrap()[0]
                .discounts
                .as_ref()
                .unwrap()[0]
                .kind
                .as_deref(),
            Some("account_money")
        );
    }
    let body: Refund =
        serde_json::from_str(r#"{"splits":[{"receiver_id":"seller1","amount":"1.25"}]}"#).unwrap();
    assert_eq!(
        serde_json::to_string(&body).unwrap(),
        r#"{"splits":[{"receiver_id":"seller1","amount":"1.25"}]}"#
    );
}

#[tokio::test]
async fn bounded_read_retries_never_extend_to_writes() {
    use cobrizo::ReadRetry;
    use std::sync::{Arc, Mutex};
    let (c, listener) = common::listener();
    let attempts = Arc::new(Mutex::new(Vec::new()));
    let record = Arc::clone(&attempts);
    let c = c
        .with_options(Options {
            read_retry: Some(ReadRetry {
                max_retries: 2,
                initial_delay: Duration::from_millis(1),
                max_delay: Duration::from_millis(10),
                jitter: false,
                on_retry: Some(Arc::new(move |n, k| record.lock().unwrap().push((n, k)))),
                ..Default::default()
            }),
            ..Default::default()
        })
        .unwrap();
    let server = tokio::spawn(async move {
        for status in [503, 429, 200, 503] {
            let (mut s, _) = listener.accept().await.unwrap();
            let r = common::read(&mut s).await;
            if r.method == "GET" {
                assert!(!r.headers.contains_key("x-idempotency-key"));
            }
            s.write_all(format!("HTTP/1.1 {status} Status\r\nConnection: close\r\nContent-Length: 10\r\nRetry-After: 0\r\n\r\n{{\"id\":\"1\"}}").as_bytes()).await.unwrap();
        }
    });
    assert_eq!(c.payment().get(&id()).await.unwrap().id.as_str(), "1");
    assert!(
        c.payment()
            .cancel(&id(), &key())
            .await
            .unwrap_err()
            .is_indeterminate()
    );
    server.await.unwrap();
    assert_eq!(
        *attempts.lock().unwrap(),
        [(1, Failure::Server), (2, Failure::RateLimited)]
    );
}

#[tokio::test]
async fn payment_failure_can_leave_an_order_created_without_replaying_the_write() {
    let (client, listener) = common::listener();
    let client = client
        .with_options(Options {
            read_retry: Some(cobrizo::ReadRetry {
                max_retries: 1,
                on_retry: Some(std::sync::Arc::new(|_, _| panic!("unexpected 402 retry"))),
                ..Default::default()
            }),
            ..Default::default()
        })
        .unwrap();
    let body = r#"{"id":"ORD1","message":"sensitive-response","status":"failed"}"#;
    let server = tokio::spawn(sequence::serve(listener, vec![(402, body.to_owned()); 2]));
    let draft = serde_json::from_value(json!({
        "type":"online", "external_reference":"sensitive-request", "total_amount":"10.00",
        "transactions":{"payments":[{"amount":"10.00"}]}
    }))
    .unwrap();
    let write = client.order().create(&draft, &key()).await.unwrap_err();
    let read = client.order().get(&id()).await.unwrap_err();

    let requests = server.await.unwrap();
    assert_eq!(requests[0].method, "POST");
    assert_eq!(requests[0].target, "/v1/orders");
    assert_eq!(requests[0].headers["x-idempotency-key"], "one-intent");
    assert_eq!(requests[1].method, "GET");
    assert_eq!(requests[1].target, "/v1/orders/ORD1");
    for error in [&write, &read] {
        assert!(matches!(
            error,
            Error::Request {
                kind: Failure::Payment,
                status: Some(402),
                ..
            }
        ));
        let rendered = format!("{error:?} {error}");
        assert!(!rendered.contains("sensitive-"));
        assert!(!rendered.contains("one-intent"));
    }
    assert!(!read.is_indeterminate());
    assert!(write.is_indeterminate());
}

#[tokio::test]
async fn refund_422_requires_reconciliation_without_replaying_the_write() {
    let (client, listener) = common::listener();
    let client = client
        .with_options(Options {
            read_retry: Some(cobrizo::ReadRetry {
                max_retries: 1,
                on_retry: Some(std::sync::Arc::new(|_, _| panic!("unexpected 422 retry"))),
                ..Default::default()
            }),
            ..Default::default()
        })
        .unwrap();
    let rejection = (422, r#"{"message":"sensitive-response"}"#.to_owned());
    let receipt = json!({
        "id":"ORD1", "status":"processed", "status_detail":"accredited",
        "transactions":{"refunds":[{
            "id":"REF1", "transaction_id":"PAY1", "amount":"2.50", "status":"failed"
        }]}
    });
    let server = tokio::spawn(sequence::serve(
        listener,
        vec![rejection.clone(), rejection, (200, receipt.to_string())],
    ));
    let expected = json!({
        "transactions":[{"id":"PAY1", "amount":"2.50"}]
    });
    let partial = Refund::online_partial("PAY1".parse().unwrap(), "2.50".parse().unwrap()).unwrap();
    let orders = client.order();
    let write = orders.refund(&id(), &partial, &key()).await.unwrap_err();
    let read = orders.get(&id()).await.unwrap_err();
    for error in [&write, &read] {
        assert!(matches!(
            error,
            Error::Request {
                kind: Failure::Validation,
                status: Some(422),
                ..
            }
        ));
        let rendered = format!("{error:?} {error}");
        assert!(!rendered.contains("sensitive-response"));
        assert!(!rendered.contains("one-intent"));
    }
    assert!(write.is_indeterminate());
    assert!(!read.is_indeterminate());

    let order = orders.get(&id()).await.unwrap();
    assert_eq!(order.id, id());
    assert_eq!(order.status.as_deref(), Some("processed"));
    assert_eq!(order.status_detail.as_deref(), Some("accredited"));
    let refunds = order.transactions.unwrap().refunds.unwrap();
    assert_eq!(refunds.len(), 1);
    assert_eq!(refunds[0].id.as_ref().unwrap().as_str(), "REF1");
    assert_eq!(refunds[0].transaction_id.as_deref(), Some("PAY1"));
    assert_eq!(refunds[0].amount.as_ref().unwrap().as_str(), "2.50");
    assert_eq!(refunds[0].status.as_deref(), Some("failed"));
    let requests = server.await.unwrap();
    assert_eq!(requests[0].method, "POST");
    assert_eq!(requests[0].target, "/v1/orders/ORD1/refund");
    assert_eq!(requests[0].headers["x-idempotency-key"], "one-intent");
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&requests[0].body).unwrap(),
        expected
    );
    for request in &requests[1..] {
        assert_eq!(request.method, "GET");
        assert_eq!(request.target, "/v1/orders/ORD1");
        assert!(!request.headers.contains_key("x-idempotency-key"));
    }
}

#[tokio::test]
async fn every_status_maps_without_server_data() {
    for (status, expected) in [
        (400, Failure::BadRequest),
        (401, Failure::Authentication),
        (402, Failure::Payment),
        (403, Failure::Forbidden),
        (404, Failure::NotFound),
        (409, Failure::Conflict),
        (418, Failure::UnexpectedStatus),
        (422, Failure::Validation),
        (423, Failure::Locked),
        (424, Failure::Dependency),
        (429, Failure::RateLimited),
        (500, Failure::Server),
        (503, Failure::Server),
    ] {
        let (client, _) = common::mock(status, r#"{"message":"sensitive","cause":["sensitive"]}"#);
        let err = client.user().get().await.unwrap_err();
        assert!(
            matches!(err,Error::Request{kind,retry_after:None,indeterminate:false,..} if kind==expected)
        );
        assert!(!format!("{err:?} {err}").contains("sensitive"));
    }
}

#[tokio::test]
async fn empty_pages_stop_and_can_be_polled_again() {
    let (c, _) = common::mock(200, r#"{"results":[],"paging":{"total":20}}"#);
    let mut cursor = c.payment().search_all(&Default::default());
    assert!(cursor.next().await.unwrap().is_none());
    assert!(cursor.next().await.unwrap().is_none());
}

#[tokio::test]
async fn request_options_and_success_metadata_are_isolated() {
    use std::sync::{Arc, Mutex};
    let (c, rx) = common::mock(204, "");
    let statuses = Arc::new(Mutex::new(Vec::new()));
    let callback = Arc::clone(&statuses);
    let view = c
        .with_options(Options {
            platform_id: Some("platform".into()),
            corporation_id: Some("corporation".into()),
            integrator_id: Some("integrator".into()),
            meli_session_id: Some("session".into()),
            expand_response_nodes: Some("nodes".into()),
            card_validation: Some("validate".into()),
            test_token: Some(true),
            on_response: Some(Arc::new(move |info| {
                callback.lock().unwrap().push(info.status)
            })),
            ..Default::default()
        })
        .unwrap();
    let events: Events = serde_json::from_str(r#"{"status":"processed"}"#).unwrap();
    view.order().events(&id(), &events, &key()).await.unwrap();
    let req = rx.await.unwrap();
    for (name, val) in [
        ("platform-id", "platform"),
        ("corporation-id", "corporation"),
        ("integrator-id", "integrator"),
        ("meli-session-id", "session"),
        ("expand-response-nodes", "nodes"),
        ("card-validation", "validate"),
        ("test-token", "true"),
    ] {
        assert_eq!(req.headers[&format!("x-{name}")], val);
    }
    assert_eq!(*statuses.lock().unwrap(), [204]);
}
