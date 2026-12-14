//! Create and retrieve a synthetic Checkout Pro preference on loopback.
#[path = "support/server.rs"]
pub mod server;

use cobrizo::{
    Client, IdempotencyKey, NumberAmount,
    preference::{Create, Items, PreferenceResponse},
};
use serde_json::{Value, json};
use server::Step;

// Loopback isolates this example. A missing live_mode cannot confirm test mode.
async fn create_and_read(
    client: &Client,
    request: &Create,
    key: &IdempotencyKey,
) -> Result<(PreferenceResponse, PreferenceResponse), Box<dyn std::error::Error>> {
    let preferences = client.preference();
    let created = preferences.create(request, key).await?;
    if created.live_mode == Some(true) {
        return Err("preference creation reported live mode".into());
    }
    let current = preferences.get(&created.id).await?;
    if current.live_mode == Some(true) {
        return Err("preference lookup reported live mode".into());
    }
    Ok((created, current))
}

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

    let (created, current) = create_and_read(&client, &request, &key).await?;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn live_mode_stops_before_lookup_or_handoff() {
        let key = "local-preference-only".parse().unwrap();
        let live = json!({"id":"PREF1","live_mode":true});
        let post = |response| {
            Step::post(
                "/checkout/preferences",
                &key,
                b"{}".to_vec(),
                Some(response),
            )
        };
        for (steps, expected) in [
            (
                vec![post(live.clone())],
                "preference creation reported live mode",
            ),
            (
                vec![
                    post(json!({"id":"PREF1","live_mode":false})),
                    Step::get("/checkout/preferences/PREF1", live),
                ],
                "preference lookup reported live mode",
            ),
        ] {
            let (client, server) = server::simulate(steps).await.unwrap();
            let error = create_and_read(&client, &Create::default(), &key)
                .await
                .unwrap_err();
            server.await.unwrap().unwrap();
            assert_eq!(error.to_string(), expected);
        }
    }

    #[test]
    fn exercise_both_http_calls() {
        main().unwrap();
    }
}
