//! Create and retrieve a synthetic Checkout Pro preference on loopback.
#[path = "support/server.rs"]
mod server;

use cobrizo::{
    IdempotencyKey, NumberAmount,
    preference::{Create, Items},
};
use serde_json::{Value, json};
use server::Step;

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let unit_price: NumberAmount = "1250.50".parse()?;
    let item = Items {
        id: Some("NOTE-A5".parse()?),
        title: Some("A5 notebook".into()),
        quantity: Some(2),
        currency_id: Some("ARS".parse()?),
        unit_price: Some(unit_price),
        ..Items::default()
    };
    let request = Create {
        external_reference: Some("demo-42".into()),
        items: Some(vec![item]),
        ..Create::default()
    };

    // Check the exact numeric price against independent JSON, without a Rust float.
    let body = serde_json::to_vec(&request)?;
    let mut expected: Value = serde_json::from_str(
        r#"{
            "external_reference": "demo-42",
            "items": [{
                "id": "NOTE-A5", "title": "A5 notebook", "quantity": 2,
                "currency_id": "ARS", "unit_price": 1250.50
            }]
        }"#,
    )?;
    if serde_json::from_slice::<Value>(&body)? != expected {
        return Err("unexpected preference JSON".into());
    }

    // This fixed key is for loopback only. Persist a unique key per new intent.
    let key: IdempotencyKey = "local-preference-only".parse()?;
    expected["id"] = json!("PREF1");
    let redirect = "https://checkout.example.invalid/start?pref_id=PREF1";
    expected["init_point"] = json!(redirect);
    expected["sandbox_init_point"] = json!("https://legacy.example.invalid/start?pref_id=PREF1");
    let (client, server) = server::simulate(vec![
        Step::post("/checkout/preferences", &key, body, Some(expected.clone())),
        Step::get("/checkout/preferences/PREF1", expected),
    ])
    .await?;

    let preferences = client.preference();
    let created = preferences.create(&request, &key).await?;
    let current = preferences.get(&created.id).await?;
    server.await??;
    // Wallet uses the preference ID. A direct redirect uses init_point even in tests.
    if created.init_point.as_deref() != Some(redirect)
        || current.init_point.as_deref() != Some(redirect)
        || current.id != created.id
        || current.external_reference != request.external_reference
        || serde_json::to_value(&current.items)? != serde_json::to_value(&request.items)?
    {
        return Err("retrieved preference does not match the local sale".into());
    }
    println!("Verified a local Checkout Pro preference in ARS.");
    Ok(())
}
