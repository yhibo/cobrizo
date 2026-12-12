use crate::{Client, Error, Failure, IdempotencyKey, Options};
use reqwest::Method;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

async fn serve(reply: impl Into<String>) -> (Client, tokio::task::JoinHandle<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let client = Client::loopback(listener.local_addr().unwrap()).unwrap();
    let reply = reply.into();
    let capture = tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        let mut buf = [0; 4096];
        let mut n = 0;
        while !buf[..n].ends_with(b"\r\n\r\n[1]") {
            let read = socket.read(&mut buf[n..]).await.unwrap();
            assert!(read > 0);
            n += read;
        }
        socket.write_all(reply.as_bytes()).await.unwrap();
        String::from_utf8(buf[..n].to_vec()).unwrap()
    });
    (client, capture)
}
async fn write(client: &Client) -> Result<serde_json::Value, Error> {
    let key: IdempotencyKey = "intent".parse()?;
    client
        .send(
            Method::POST,
            &["v1", "a/b?#%"],
            Some(&[("name", "a+b /")]),
            Some(&[1]),
            Some(&key),
        )
        .await
}
#[tokio::test]
async fn wire_preserves_segments_headers_and_exact_query() {
    let (client, rx) = serve("HTTP/1.1 201 OK\r\nContent-Length: 2\r\n\r\n{}").await;
    let changed = client
        .with_options(Options {
            platform_id: Some("merchant".into()),
            ..Default::default()
        })
        .unwrap();
    write(&changed).await.unwrap();
    let raw = rx.await.unwrap();
    assert!(
        raw.starts_with("POST /v1/a%2Fb%3F%23%25?name=a%2Bb+%2F HTTP/1.1"),
        "{raw}"
    );
    for header in [
        "authorization: Bearer fixture",
        "x-idempotency-key: intent",
        "x-platform-id: merchant",
    ] {
        assert!(raw.contains(header));
    }
    assert!(raw.ends_with("[1]"));
    assert!(!format!("{changed:?}").contains("merchant"));
}
#[tokio::test]
async fn errors_are_safe_even_for_hostile_bodies() {
    for (status, kind, uncertain) in [
        (400, Failure::BadRequest, false),
        (409, Failure::Conflict, true),
        (423, Failure::Locked, true),
        (429, Failure::RateLimited, false),
        (503, Failure::Server, true),
        (307, Failure::UnexpectedStatus, true),
        (200, Failure::Decode, true),
    ] {
        let reply = format!(
            "HTTP/1.1 {status} Status\r\nContent-Length: 6\r\nX-Request-Id: secret\r\nLocation: http://127.0.0.1:1/secret\r\nRetry-After: 9\r\n\r\nsecret"
        );
        let (client, _) = serve(reply).await;
        let err = write(&client).await.unwrap_err();
        assert_eq!(err.is_indeterminate(), uncertain);
        assert!(!format!("{err:?} {err}").contains("secret"));
        assert!(
            matches!(err,Error::Request{kind:k,status:Some(s),request_id:None,retry_after,..} if k==kind && s==status && retry_after==matches!(status,429|503|408).then_some(Duration::from_secs(9))),
            "{err:?}"
        );
    }
}
#[tokio::test]
async fn lost_reply_or_cancellation_does_not_replay_writes() {
    for action in ["eof", "timeout", "cancel"] {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let client = Client::loopback(listener.local_addr().unwrap())
            .unwrap()
            .with_options(Options {
                timeout: Some(Duration::from_millis(150)),
                ..Default::default()
            })
            .unwrap();
        let task = tokio::spawn(async move { write(&client).await });
        let (mut socket, _) = listener.accept().await.unwrap();
        let mut buf = [0; 4096];
        assert!(socket.read(&mut buf).await.unwrap() > 0);
        if action == "eof" {
            drop(socket);
        }
        if action == "cancel" {
            task.abort();
            assert!(task.await.unwrap_err().is_cancelled());
        } else {
            let e = task.await.unwrap().unwrap_err();
            assert!(e.is_indeterminate());
        }
        assert!(
            tokio::time::timeout(Duration::from_millis(50), listener.accept())
                .await
                .is_err()
        );
    }
}
#[test]
fn no_external_mock_or_injected_headers() {
    assert!(Client::loopback("192.0.2.1:443".parse().unwrap()).is_err());
    assert!(Client::new("secret\r\nx: header").is_err());
    assert!(Client::new("").is_err());
}
