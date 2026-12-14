//! A self-contained HTTP receiver. Both the sender and the Orders API are local.
//! The public signing key is ONLY for this fixture. Never expose this router.
//! QR signature availability varies across provider guides. This example simulates
//! a signed delivery and rejects unsigned input. See docs/notifications.md.
pub mod support;

use axum::{
    Router,
    body::Bytes,
    extract::{DefaultBodyLimit, State},
    http::{HeaderMap, StatusCode, Uri},
    routing::post,
};
use cobrizo::{
    Client, Id,
    webhook::{Delivery, Notification},
};
use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;
use std::{
    sync::Arc,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use support::{Result, Step, accredited, paid_fixture, simulate};
use tokio::{
    net::TcpListener,
    sync::{Mutex, oneshot},
};

const FIXTURE_KEY: &[u8] = b"public-loopback-vector";
const NOTICE: &str = r#"{"type":"order","data":{"id":"ORD1","type":"qr"},"live_mode":false}"#;

// This route has exactly one known sale and one possible transition.
// A real inbox needs durable deduplication and a transaction or outbox.
#[derive(Clone)]
struct Sale {
    client: Client,
    order: Id,
    payment: Id,
    credited: Arc<Mutex<bool>>,
}

fn values<'a>(headers: &'a HeaderMap, name: &str) -> Result<Vec<&'a str>> {
    headers
        .get_all(name)
        .iter()
        .map(|h| Ok(h.to_str()?))
        .collect()
}

fn verify(sale: &Sale, headers: &HeaderMap, uri: &Uri, body: &[u8]) -> Result<()> {
    let signatures = values(headers, "x-signature")?;
    let requests = values(headers, "x-request-id")?;
    let query = uri.query().unwrap_or_default();
    let ids: Vec<_> = url::form_urlencoded::parse(query.as_bytes())
        .filter_map(|(name, value)| (name == "data.id").then_some(value))
        .collect();
    let borrowed: Vec<&str> = ids.iter().map(AsRef::as_ref).collect();
    let delivery = Delivery::from_values(&signatures, &requests, &borrowed)?;
    let manifest = delivery.verify(FIXTURE_KEY, Duration::from_secs(60))?;
    let notice = Notification::parse(body)?;
    if !manifest.matches_resource_id(sale.order.as_str())
        || requests.len() != 1
        || requests[0].trim().is_empty()
        || notice.resource_id != sale.order.as_str()
        || notice.topic != "order"
        || notice.product.as_deref() != Some("qr")
        || notice.live_mode == Some(true)
    {
        return Err("unexpected notification".into());
    }
    Ok(())
}

async fn receive(
    State(sale): State<Sale>,
    uri: Uri,
    headers: HeaderMap,
    body: Bytes,
) -> StatusCode {
    if verify(&sale, &headers, &uri, &body).is_err() {
        return StatusCode::UNAUTHORIZED;
    }
    let mut credited = sale.credited.lock().await;
    if !*credited {
        // Never derive the API path, seller or amount from the unsigned body.
        let Ok(snapshot) = sale.client.qr().get(&sale.order).await else {
            return StatusCode::SERVICE_UNAVAILABLE;
        };
        if !accredited(&snapshot, &sale.order, &sale.payment) {
            return StatusCode::CONFLICT;
        }
        *credited = true;
    }
    StatusCode::OK
}

// The mock sender computes a current timestamp. No real credentials or public URL.
fn signature() -> Result<String> {
    use std::fmt::Write;
    let ts = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
    let mut mac = Hmac::<Sha256>::new_from_slice(FIXTURE_KEY)?;
    mac.update(format!("id:ord1;request-id:Req-7;ts:{ts};").as_bytes());
    let mut signature = format!("ts={ts},v1=");
    for byte in mac.finalize().into_bytes() {
        write!(&mut signature, "{byte:02x}")?;
    }
    Ok(signature)
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    let (client, worker) = simulate(vec![Step::get("/v1/orders/ORD1", paid_fixture())]).await?;
    let sale = Sale {
        client,
        order: "ORD1".parse()?,
        payment: "PAY1".parse()?,
        credited: Arc::default(),
    };
    let router = Router::new()
        .route("/hooks/qr", post(receive))
        .layer(DefaultBodyLimit::max(16 * 1024))
        .with_state(sale.clone());
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let url = format!("http://{}/hooks/qr?data.id=ord1", listener.local_addr()?);
    let (shutdown, stop) = oneshot::channel();
    let receiver = tokio::spawn(async move {
        axum::serve(listener, router)
            .with_graceful_shutdown(async {
                let _ = stop.await;
            })
            .await
    });
    // reqwest also needs a TLS provider when sending plain loopback HTTP.
    // Keep it scoped to the mock sender, with no trusted external roots.
    let tls = rustls::ClientConfig::builder_with_provider(
        rustls::crypto::aws_lc_rs::default_provider().into(),
    )
    .with_safe_default_protocol_versions()?
    .with_root_certificates(rustls::RootCertStore::empty())
    .with_no_client_auth();
    let sender = reqwest::Client::builder()
        .tls_backend_preconfigured(tls)
        .retry(reqwest::retry::never())
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(5))
        .build()?;
    let tag = signature()?;
    let request = |target: &str| {
        sender
            .post(target)
            .header("x-signature", &tag)
            .header("x-request-id", "Req-7")
            .header("content-type", "application/json")
            .body(NOTICE)
    };
    for invalid in [
        request(&url).header("x-signature", &tag),
        request(&url).header("x-request-id", "Req-7"),
        request(&format!("{url}&data%2Eid=ord1")),
        request(&url.replace("ord1", "ord2")),
        request(&url).body(NOTICE.replace("ORD1", "ORD2")),
        request(&url).body(NOTICE.replace("false", "true")),
    ] {
        assert_eq!(invalid.send().await?.status(), StatusCode::UNAUTHORIZED);
    }
    assert!(!*sale.credited.lock().await);
    // Two concurrent deliveries, one authenticated order lookup.
    let (a, b) = tokio::try_join!(request(&url).send(), request(&url).send())?;
    assert_eq!((a.status(), b.status()), (StatusCode::OK, StatusCode::OK));
    assert!(*sale.credited.lock().await);
    shutdown.send(()).map_err(|()| "receiver stopped")?;
    drop(sender);
    receiver.await??;
    worker.await??;
    println!("Axum rejected invalid deliveries and reconciled one local payment.");
    Ok(())
}

#[tokio::test]
async fn unsigned_body_cannot_turn_an_open_order_into_a_payment() -> Result<()> {
    let (client, worker) =
        simulate(vec![Step::get("/v1/orders/ORD1", support::order_fixture())]).await?;
    let sale = Sale {
        client,
        order: "ORD1".parse()?,
        payment: "PAY1".parse()?,
        credited: Arc::default(),
    };
    let mut headers = HeaderMap::new();
    headers.insert("x-signature", signature()?.parse()?);
    headers.insert("x-request-id", "Req-7".parse()?);
    let body = NOTICE.replace("false", r#"false,"status":"processed""#);
    let status = receive(
        State(sale.clone()),
        "/hooks/qr?data.id=ord1".parse()?,
        headers,
        body.into(),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert!(!*sale.credited.lock().await);
    worker.await??;
    Ok(())
}
