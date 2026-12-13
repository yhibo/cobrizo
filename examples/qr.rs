//! Exercise the real client against two local HTTP fixtures without account access.
use std::{io, time::Duration};

use cobrizo::{
    Client, IdempotencyKey,
    qr::{CreateOrder, Item, Mode, Order, Payment},
};
use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
    net::TcpListener,
};

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let client = Client::loopback(listener.local_addr()?)?;
    let server = tokio::spawn(serve_fixtures(listener, &[201, 200]));

    // In an application persist both the request and its unique key before sending.
    let key: IdempotencyKey = "local-example-only".parse()?;
    let items = vec![Item::new("Sample", "24.99".parse()?, 2, "unit")];
    let mut request = CreateOrder::new("example_sale", "TESTPOS01", Mode::Hybrid, items)?;
    request.expiration_time = Some(Duration::from_secs(900));
    let qr = client.qr();
    let created = qr.create(&request, &key).await?;
    let payment = simulated_payment(&created)?;

    // Store both provider IDs. Encode the returned payload verbatim without logging it.
    assert!(created.qr_data().is_some());

    // Read with the stored ID. A scan or webhook alone cannot establish payment.
    let current = qr.get(&created.id).await?;
    let current_payment = simulated_payment(&current)?;
    assert_eq!(current.id, created.id);
    assert_eq!(current.external_reference.as_deref(), Some("example_sale"));
    assert_eq!(current.total_amount.as_ref(), Some(request.total_amount()));
    assert_eq!(current.currency.as_ref().map(|c| c.as_str()), Some("ARS"));
    assert_eq!(current_payment.id, payment.id);
    assert_eq!(current_payment.status, "created");
    assert_eq!(current.status, "created");
    server.await??;
    println!("Local QR order is still awaiting payment.");
    Ok(())
}

fn simulated_payment(order: &Order) -> Result<&Payment, &'static str> {
    if order.reports_live_mode() {
        return Err("unexpected live mode in the QR simulator");
    }
    let [payment] = order.transactions.payments.as_slice() else {
        return Err("expected a single payment");
    };
    Ok(payment)
}

async fn serve_fixtures(listener: TcpListener, statuses: &[u16]) -> io::Result<()> {
    let response = r#"{
        "id":"ORD1","status":"created","type":"qr","currency":"ARS",
        "external_reference":"example_sale","total_amount":"49.98",
        "type_response":{"qr_data":"synthetic-local-value"},
        "transactions":{"payments":[{"id":"PAY1","amount":"49.98","status":"created"}]}
    }"#;
    for status in statuses {
        let (mut stream, _) = listener.accept().await?;
        let mut reader = BufReader::new(&mut stream);
        let mut line = String::new();
        let mut len = 0;
        loop {
            line.clear();
            if reader.read_line(&mut line).await? == 0 || line == "\r\n" {
                break;
            }
            if let Some((name, value)) = line.split_once(':')
                && name.eq_ignore_ascii_case("content-length")
            {
                len = value.trim().parse().map_err(io::Error::other)?;
            }
        }
        tokio::io::copy(&mut reader.take(len), &mut tokio::io::sink()).await?;
        let reply = format!(
            "HTTP/1.1 {status} OK\r\nContent-Type: application/json\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{response}",
            response.len()
        );
        stream.write_all(reply.as_bytes()).await?;
    }
    Ok(())
}

#[test]
fn exercise_both_http_calls() {
    main().unwrap();
}

#[tokio::test]
async fn stop_on_live_order_or_payment() -> Result<(), Box<dyn std::error::Error>> {
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let client = Client::loopback(listener.local_addr()?)?;
    let server = tokio::spawn(serve_fixtures(listener, &[200]));
    let mut order = client.qr().get(&"ORD1".parse()?).await?;
    server.await??;
    assert!(simulated_payment(&order).is_ok());
    order.live_mode = Some(true);
    assert!(simulated_payment(&order).is_err());
    order.live_mode = Some(false);
    order.transactions.payments[0].live_mode = Some(true);
    assert!(simulated_payment(&order).is_err());
    Ok(())
}
