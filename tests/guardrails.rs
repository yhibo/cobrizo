//! Monetary side effects must remain explicit even when inputs originate as JSON.
mod common;
use cobrizo::{Error, Id, IdempotencyKey, Options, ReadRetry, advanced_payment, payment, point};
use std::time::Duration;

fn intent() -> (Id, IdempotencyKey) {
    ("123".parse().unwrap(), "synthetic-intent".parse().unwrap())
}

#[test]
fn patch_typos_cannot_turn_partial_capture_into_total() {
    let bad = r#"{"capture":true,"transactionAmount":12.34}"#;
    assert!(serde_json::from_str::<payment::Update>(bad).is_err());
    assert!(serde_json::from_str::<advanced_payment::Update>(bad).is_err());
}

#[tokio::test]
async fn payment_capture_requires_a_positive_patch_amount_or_explicit_total_helper() {
    let (id, key) = intent();
    for input in [
        r#"{"capture":true}"#,
        r#"{"capture":true,"transaction_amount":null}"#,
        r#"{"capture":true,"transaction_amount":0}"#,
        r#"{"capture":null}"#,
    ] {
        let (client, _) = common::mock(200, r#"{"id":123}"#);
        let patch: payment::Update = serde_json::from_str(input).unwrap();
        assert!(matches!(
            client.payment().update(&id, &patch, &key).await,
            Err(Error::InvalidInput(_))
        ));
    }
    let (client, rx) = common::mock(200, r#"{"id":123}"#);
    let patch = serde_json::from_str(r#"{"capture":true,"transaction_amount":12.30}"#).unwrap();
    client.payment().update(&id, &patch, &key).await.unwrap();
    let req = rx.await.unwrap();
    assert_eq!(req.method, "PUT");
    assert_eq!(req.target, "/v1/payments/123");
    assert_eq!(req.headers["x-idempotency-key"], key.as_str());
    assert!(req.body.contains(r#""transaction_amount":12.30"#));
}

#[tokio::test]
async fn advanced_capture_must_use_dedicated_helper() {
    let (id, key) = intent();
    for input in [
        r#"{"capture":true}"#,
        r#"{"capture":true,"transaction_amount":0.01}"#,
        r#"{"capture":null}"#,
    ] {
        let (client, _) = common::mock(200, r#"{"id":123}"#);
        let patch: advanced_payment::Update = serde_json::from_str(input).unwrap();
        assert!(matches!(
            client.advanced_payment().update(&id, &patch, &key).await,
            Err(Error::InvalidInput(_))
        ));
    }
}

#[tokio::test]
async fn point_intent_rejects_missing_or_zero_minor_units() {
    let (id, key) = intent();
    for amount in [None, Some(0)] {
        let (client, _) = common::mock(201, r#"{"id":123}"#);
        let patch = point::CreatePaymentIntent {
            amount,
            ..Default::default()
        };
        assert!(matches!(
            client
                .point()
                .create_payment_intent(&id, &patch, &key)
                .await,
            Err(Error::InvalidInput(_))
        ));
    }
}

#[tokio::test]
async fn read_backoff_never_shortens_server_delay() {
    use tokio::{io::AsyncWriteExt, net::TcpListener};
    for (code, delay) in [
        (503, "120"),
        (429, "Wed, 01 Jan 2098 00:00:00 GMT"),
        (503, "invalid"),
        (429, "0\r\nRetry-After: 5"),
    ] {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let client = cobrizo::Client::loopback(listener.local_addr().unwrap())
            .unwrap()
            .with_options(Options {
                read_retry: Some(ReadRetry {
                    max_retries: 1,
                    initial_delay: Duration::ZERO,
                    max_delay: Duration::from_secs(1),
                    ..Default::default()
                }),
                ..Default::default()
            })
            .unwrap();
        let server = tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            common::read(&mut stream).await;
            drop(listener);
            let msg = format!(
                "HTTP/1.1 {code} Error\r\nContent-Length: 0\r\nRetry-After: {delay}\r\nConnection: close\r\n\r\n"
            );
            stream.write_all(msg.as_bytes()).await.unwrap();
        });
        let e = client.payment().get(&intent().0).await.unwrap_err();
        server.await.unwrap();
        assert!(
            matches!(e,Error::Request{status:Some(s),..} if s==code),
            "{e:?}"
        );
    }
}

#[tokio::test]
async fn recovery_search_keeps_numeric_seller_and_application_ids() {
    let (client, rx) = common::mock(
        200,
        r#"{"data":[{"id":"ORD1","type":"qr","status":"created","user_id":42,"integration_data":{"application_id":123},"external_reference":"local-intent","total_amount":"29.99"}]}"#,
    );
    let q = cobrizo::order::Search {
        external_reference: Some("local-intent".into()),
        ..Default::default()
    };
    let mut items = client.order().search(&q).await.unwrap().data.unwrap();
    assert!(
        rx.await
            .unwrap()
            .target
            .contains("external_reference=local-intent")
    );
    let item = items.pop().unwrap();
    assert_eq!(item.user_id.unwrap().as_str(), "42");
    assert_eq!(
        item.integration_data
            .unwrap()
            .application_id
            .unwrap()
            .as_str(),
        "123"
    );
    assert_eq!(item.total_amount.unwrap().as_str(), "29.99");
}

#[test]
fn authorization_only_flags_must_not_silently_disappear() {
    for input in [r#"{"Capture":false}"#, r#"{"capture":null}"#] {
        assert!(serde_json::from_str::<payment::Create>(input).is_err());
        assert!(serde_json::from_str::<advanced_payment::Create>(input).is_err());
    }
    for input in [
        r#"{"captureMode":"manual"}"#,
        r#"{"capture_mode":null}"#,
        r#"{"processing_mode":null}"#,
    ] {
        assert!(serde_json::from_str::<cobrizo::order::Create>(input).is_err());
    }
    let draft: payment::Create = serde_json::from_str(r#"{"capture":false}"#).unwrap();
    assert_eq!(
        serde_json::to_string(&draft).unwrap(),
        r#"{"capture":false}"#
    );
    assert!(
        serde_json::from_str::<payment::PaymentResponse>(r#"{"id":123,"new_field":true}"#).is_ok()
    );
}

#[test]
fn malformed_success_cannot_supply_an_empty_oauth_token() {
    for token in ["", "  ", "malformed token"] {
        let body = serde_json::json!({"access_token":token});
        assert!(serde_json::from_value::<cobrizo::oauth::OAuthResponse>(body).is_err());
    }
}

#[tokio::test]
async fn empty_transaction_receipts_leave_writes_unresolved() {
    let (id, key) = intent();
    for body in [
        "{}",
        r#"{"error":"private"}"#,
        r#"{"payments":[{}]}"#,
        r#"{"status":"error"}"#,
        r#"{"refunds":[{"id":"R1"}]}"#,
    ] {
        let (client, _) = common::mock(200, body);
        let input = serde_json::from_str(r#"{"payments":[{"amount":"5.20"}]}"#).unwrap();
        let error = client
            .order()
            .create_transaction(&id, &input, &key)
            .await
            .unwrap_err();
        assert!(error.is_indeterminate());
        assert!(!format!("{error:?}").contains("private"));
        let (client, _) = common::mock(200, body);
        let update = serde_json::from_str(r#"{"amount":"5.20"}"#).unwrap();
        let error = client
            .order()
            .update_transaction(&id, &id, &update, &key)
            .await
            .unwrap_err();
        assert!(error.is_indeterminate());
    }
}

#[tokio::test]
async fn point_change_requires_a_returned_mode() {
    let (id, key) = intent();
    let (client, _) = common::mock(200, "{}");
    let input = serde_json::from_str(r#"{"operating_mode":"PDV"}"#).unwrap();
    let error = client
        .point()
        .change_device_operating_mode(&id, &input, &key)
        .await
        .unwrap_err();
    assert!(error.is_indeterminate());
}
