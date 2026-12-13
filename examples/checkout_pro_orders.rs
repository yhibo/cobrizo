//! Start a synthetic Checkout Pro order, then read its state without opening a browser.
#[path = "support/server.rs"]
mod server;

use cobrizo::{Amount, IdempotencyKey, order};
use serde_json::{Value, json};
use server::Step;

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // One ARS line. In a cart, also use checked_add across all lines.
    let price: Amount = "1250.50".parse()?;
    let quantity = 2;
    let cents = price
        .to_minor_units(2)
        .and_then(|v| v.checked_mul(quantity))
        .ok_or("invalid ARS line total")?;
    let request = order::Create {
        kind: Some("online".into()),
        processing_mode: Some("manual".into()),
        external_reference: Some("sale-42".into()),
        total_amount: Some(format!("{}.{:02}", cents / 100, cents % 100).parse()?),
        items: Some(vec![order::Item {
            title: Some("A5 notebook".into()),
            quantity: Some(quantity),
            unit_price: Some(price),
            ..Default::default()
        }]),
        payer: Some(order::PayerRequest {
            email: Some("buyer@example.invalid".into()),
            ..Default::default()
        }),
        config: Some(order::CreateOrderConfig {
            online: Some(order::OnlineConfigRequest {
                auto_return: Some("approved".into()),
                success_url: Some("https://shop.example.invalid/return".into()),
                pending_url: Some("https://shop.example.invalid/pending".into()),
                failure_url: Some("https://shop.example.invalid/failure".into()),
                ..Default::default()
            }),
            ..Default::default()
        }),
        ..Default::default()
    };

    let body = serde_json::to_vec(&request)?;
    let expected = json!({
        "type":"online","processing_mode":"manual","external_reference":"sale-42",
        "total_amount":"2501.00","items":[{"title":"A5 notebook","quantity":2,"unit_price":"1250.50"}],
        "payer":{"email":"buyer@example.invalid"},
        "config":{"online":{
            "auto_return":"approved","success_url":"https://shop.example.invalid/return",
            "pending_url":"https://shop.example.invalid/pending",
            "failure_url":"https://shop.example.invalid/failure"
        }}
    });
    if serde_json::from_slice::<Value>(&body)? != expected {
        return Err("unexpected online order JSON".into());
    }
    let key: IdempotencyKey = "local-order-only".parse()?;
    let pending = json!({
        "id":"ORDTST42","type":"online","processing_mode":"manual",
        "external_reference":"sale-42","country_code":"ARG","currency":"ARS",
        "user_id":"901","integration_data":{"application_id":"902"},
        "status":"created","total_amount":"2501","total_paid_amount":"0"
    });
    let mut opened = pending.clone();
    opened["checkout_url"] = json!("https://checkout.example.invalid/start?order_id=ORDTST42");
    let (client, server) = server::simulate(vec![
        Step::post("/v1/orders", &key, body, Some(opened)),
        Step::get("/v1/orders/ORDTST42", pending),
    ])
    .await?;

    let orders = client.order();
    let created = orders.create(&request, &key).await?;
    // Persist the ID with the original sale before handing off the URL.
    // Never reconstruct a URL from the ID or assume GET returns the URL again.
    let current = orders.get(&created.id).await?;
    server.await??;
    for receipt in [&created, &current] {
        if receipt.id != created.id
            || receipt.kind != request.kind
            || receipt.processing_mode != request.processing_mode
            || receipt.external_reference != request.external_reference
            || receipt.user_id.as_ref().map(|id| id.as_str()) != Some("901")
            || receipt
                .integration_data
                .as_ref()
                .and_then(|d| d.application_id.as_ref())
                .map(|id| id.as_str())
                != Some("902")
            || receipt.currency.as_ref().map(|v| v.as_str()) != Some("ARS")
            || receipt
                .total_amount
                .as_ref()
                .and_then(|v| v.to_minor_units(2))
                != Some(cents)
            || receipt.status.as_deref() != Some("created")
            || receipt
                .total_paid_amount
                .as_ref()
                .and_then(|v| v.to_minor_units(2))
                != Some(0)
        {
            return Err("reconcile the order before proceeding".into());
        }
    }
    // This comparison is specific to the loopback fixture. Never log a real URL.
    if created.checkout_url.as_deref()
        != Some("https://checkout.example.invalid/start?order_id=ORDTST42")
    {
        return Err("missing or unexpected checkout URL".into());
    }
    println!("Verified a local Checkout Pro order in ARS. Order created. No payment received.");
    Ok(())
}
