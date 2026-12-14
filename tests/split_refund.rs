//! Synthetic Orders refunds. No provider credentials or financial operations.
mod common;

use cobrizo::{
    Error, Id, IdempotencyKey, Options, ReadRetry,
    order::{Refund, SplitTarget},
};
use serde_json::{Value, json};

fn order() -> Id {
    "order-local".parse().unwrap()
}
fn key() -> IdempotencyKey {
    "intent-local".parse().unwrap()
}

#[tokio::test]
async fn total_for_one_participant_omits_the_amount_but_never_the_body() {
    const UUID: &str = "32d617cb-86e9-41fa-8a39-95501a22cf44";
    for (target, expected) in [
        (SplitTarget::Receiver(UUID), json!({"receiver_id":UUID})),
        (SplitTarget::Receiver("7"), json!({"receiver_id":"7"})),
        (SplitTarget::User(7), json!({"user_id":7})),
    ] {
        let (client, rx) = common::mock(
            200,
            r#"{"id":"order-local","status_detail":"partially_refunded"}"#,
        );
        let key: IdempotencyKey = "z".repeat(128).parse().unwrap();
        let receipt = client
            .order()
            .refund_split_total(&order(), target, &key)
            .await
            .unwrap();
        assert_eq!(receipt.id, order());
        let req = rx.await.unwrap();
        assert_eq!(req.method, "POST");
        assert_eq!(req.target, "/v1/orders/order-local/refund");
        assert_eq!(req.headers["x-idempotency-key"], key.as_str());
        assert_eq!(
            serde_json::from_str::<Value>(&req.body).unwrap(),
            json!({"splits":[expected]})
        );
    }
    assert!("z".repeat(129).parse::<IdempotencyKey>().is_err());
}

#[tokio::test]
async fn invalid_recipients_do_not_fall_back_to_an_order_refund() {
    let (client, rx) = common::mock(200, r#"{"id":"order-local"}"#);
    for target in [
        SplitTarget::Receiver(""),
        SplitTarget::Receiver(" "),
        SplitTarget::Receiver("7 "),
        SplitTarget::Receiver("id\n42"),
        SplitTarget::Receiver("7 8"),
        SplitTarget::User(0),
    ] {
        assert!(matches!(
            client
                .order()
                .refund_split_total(&order(), target, &key())
                .await,
            Err(Error::InvalidInput(_))
        ));
    }
    client.order().refund_total(&order(), &key()).await.unwrap();
    assert!(rx.await.unwrap().body.is_empty());
    assert!(!format!("{:?}", SplitTarget::Receiver("private")).contains("private"));
    assert!(!format!("{:?}", SplitTarget::User(873)).contains("873"));
}

#[tokio::test]
async fn partial_refunds_keep_multiple_explicit_amounts_and_identifiers() {
    for body in [
        json!({"splits":[{"user_id":8,"amount":"1.00"},{"user_id":9,"amount":"2.15"}]}),
        json!({"splits":[{"receiver_id":"8","amount":"1.00"},{"receiver_id":"9","amount":"2.15"}]}),
    ] {
        let partial: Refund = serde_json::from_value(body.clone()).unwrap();
        let (client, rx) = common::mock(200, r#"{"id":"order-local"}"#);
        client
            .order()
            .refund(&order(), &partial, &key())
            .await
            .unwrap();
        assert_eq!(
            serde_json::from_str::<Value>(&rx.await.unwrap().body).unwrap(),
            body
        );
    }
}

#[tokio::test]
async fn lost_split_reply_does_not_trigger_a_second_post() {
    let (client, listener) = common::listener();
    let client = client
        .with_options(Options {
            read_retry: Some(ReadRetry {
                max_retries: 2,
                initial_delay: std::time::Duration::ZERO,
                ..Default::default()
            }),
            ..Default::default()
        })
        .unwrap();
    let first = tokio::spawn(async move {
        let (mut conn, _) = listener.accept().await.unwrap();
        let req = common::read(&mut conn).await;
        drop(conn);
        (listener, req)
    });
    let result = tokio::time::timeout(
        std::time::Duration::from_secs(3),
        client
            .order()
            .refund_split_total(&order(), SplitTarget::User(7), &key()),
    )
    .await
    .unwrap();
    assert!(result.unwrap_err().is_indeterminate());
    let (listener, req) = first.await.unwrap();
    assert_eq!(req.headers["x-idempotency-key"], key().as_str());
    assert!(
        tokio::time::timeout(std::time::Duration::from_millis(20), listener.accept())
            .await
            .is_err()
    );
}

#[test]
fn refund_instructions_require_named_records_and_a_single_recipient_kind() {
    for body in [
        r#"[null,[{"user_id":7,"amount":"2.00"}]]"#,
        r#"{"splits":[[null,7,"2.00"]]}"#,
        r#"{"transactions":[["P1","2.00"]]}"#,
        r#"{"splits":[{"user_id":7,"receiver_id":"7","amount":"2.00"}]}"#,
        r#"{"splits":[{"user_id":7,"target":"other","amount":"2.00"}]}"#,
        r#"{"splits":[{"user_id":7,"user_id":8,"amount":"2.00"}]}"#,
    ] {
        assert!(
            serde_json::from_str::<Refund>(body).is_err(),
            "accepted {body}"
        );
    }
}

#[tokio::test]
async fn a_split_in_progress_stays_indeterminate() {
    let (client, rx) = common::mock(409, r#"{"error":"order_refund_already_in_process"}"#);
    let error = client
        .order()
        .refund_split_total(&order(), SplitTarget::User(7), &key())
        .await
        .unwrap_err();
    assert!(matches!(
        error,
        Error::Request {
            status: Some(409),
            indeterminate: true,
            ..
        }
    ));
    let req = rx.await.unwrap();
    assert_eq!(req.method, "POST");
    assert_eq!(req.headers["x-idempotency-key"], key().as_str());
}
