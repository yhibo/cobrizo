//! Reconcile a canceled Point payment intent for an existing legacy integration.
//! For new Point integrations see Orders. No physical device is contacted here.
#[path = "support/server.rs"]
pub mod server;

use cobrizo::{Amount, Id, point};
use serde_json::json;
use server::Step;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

async fn select_register(api: point::Api<'_>) -> Result<Id> {
    let filters = point::DeviceSearch {
        store_id: Some("31".into()),
        pos_id: Some("8".into()),
        ..Default::default()
    };
    let devices = api.get_devices(&filters).await?;
    let Some([device]) = devices.devices.as_deref() else {
        return Err("expected one device at this register".into());
    };
    let id = device.id.as_ref().ok_or("missing device ID")?;
    if device.store_id.as_ref().map(Id::as_str) != filters.store_id.as_deref()
        || device.pos_id != Some(8)
        || device.operating_mode.as_deref() != Some("STANDALONE")
    {
        return Err("unexpected register or mode".into());
    }

    let request = point::ChangeDeviceOperatingMode {
        operating_mode: Some("PDV".into()),
    };
    let mode = api
        .change_device_operating_mode(id, &request, &"local-mode".parse()?)
        .await?;
    // The PATCH receipt has no device ID. Read the same register again.
    let after = api.get_devices(&filters).await?;
    let Some([current]) = after.devices.as_deref() else {
        return Err("could not confirm the selected device".into());
    };
    if current.id != device.id
        || current.pos_id != device.pos_id
        || current.store_id != device.store_id
        || mode.operating_mode != "PDV"
        || current.operating_mode.as_deref() != Some("PDV")
    {
        return Err("could not verify integrated mode".into());
    }
    Ok(id.clone())
}

fn check_open(current: &point::PaymentIntentResponse, device: &Id, amount: u64) -> Result<()> {
    let reference = current
        .additional_info
        .as_ref()
        .and_then(|info| info.external_reference.as_deref());
    if current.device_id.as_deref() != Some(device.as_str())
        || current.amount != Some(amount)
        || current.state.as_deref() != Some("OPEN")
        || reference != Some("purchase-33")
    {
        return Err("not the expected open intent".into());
    }
    Ok(())
}

async fn withdraw_intent(api: point::Api<'_>, device: &Id) -> Result<Id> {
    // The legacy API takes integer minor units. This synthetic sale uses ARS.
    let amount = "25.50"
        .parse::<Amount>()?
        .to_minor_units(2)
        .ok_or("invalid ARS amount")?;
    let request = point::CreatePaymentIntent {
        amount: Some(amount),
        additional_info: Some(point::AdditionalInfo {
            external_reference: Some("purchase-33".into()),
            print_on_terminal: Some(false),
            ..Default::default()
        }),
        ..Default::default()
    };
    let created = api
        .create_payment_intent(device, &request, &"local-intent".parse()?)
        .await?;
    let current = api.search_payment_intent(&created.id).await?;
    if current.id != created.id
        || created.amount != request.amount
        || created.device_id.as_deref() != Some(device.as_str())
    {
        return Err("intent lookup disagrees with creation".into());
    }
    check_open(&current, device, amount)?;
    let receipt = api
        .cancel_payment_intent(device, &current.id, &"local-cancel".parse()?)
        .await?;
    if receipt.id != created.id {
        return Err("unexpected cancellation receipt".into());
    }
    Ok(receipt.id)
}

async fn reconcile_events(api: point::Api<'_>, id: &Id) -> Result<()> {
    let feed = api
        .get_payment_intent_list(&point::IntentSearch {
            start_date: Some("2030-06-01T09:00:00Z".into()),
            end_date: Some("2030-06-01T10:00:00Z".into()),
            ..Default::default()
        })
        .await?;
    let latest = api.get_payment_intent_status(id).await?;
    let events = feed.events.ok_or("missing events")?;
    if latest.status.as_deref() != Some("CANCELED")
        || latest.created_on.is_none()
        || !events.iter().any(|event| {
            event.payment_intent_id.as_deref() == Some(id.as_str())
                && event.status == latest.status
                && event.created_on == latest.created_on
        })
    {
        return Err("cancellation is still unresolved".into());
    }
    Ok(())
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    // Persist independent keys for mode change, creation and cancellation outside loopback.
    let (client, server) = server::simulate(fixtures()?).await?;
    let api = client.point();
    let device = select_register(api).await?;
    let intent = withdraw_intent(api, &device).await?;
    reconcile_events(api, &intent).await?;
    server.await??;
    println!("Verified a simulated legacy Point cancellation against the device event feed.");
    Ok(())
}

fn fixtures() -> Result<Vec<Step>> {
    let devices = "/point/integration-api/devices?store_id=31&pos_id=8";
    let device = |mode: &str| {
        json!({
            "devices":[{"id":"LOCAL__31","store_id":"31","pos_id":8,"operating_mode":mode}]
        })
    };
    let open = json!({
        "id":"INT33","device_id":"LOCAL__31","amount":2550,"state":"OPEN",
        "additional_info":{"external_reference":"purchase-33"}
    });
    let events = concat!(
        "/point/integration-api/payment-intents/events?",
        "startDate=2030-06-01T09%3A00%3A00Z&endDate=2030-06-01T10%3A00%3A00Z"
    );
    Ok(vec![
        Step::get(devices, device("STANDALONE")),
        Step::json(
            "PATCH",
            "/point/integration-api/devices/LOCAL__31",
            Some(&"local-mode".parse()?),
            json!({"operating_mode":"PDV"}),
            json!({"operating_mode":"PDV"}),
        ),
        Step::get(devices, device("PDV")),
        Step::json(
            "POST",
            "/point/integration-api/devices/LOCAL__31/payment-intents",
            Some(&"local-intent".parse()?),
            json!({
                "amount":2550,
                "additional_info":{"external_reference":"purchase-33","print_on_terminal":false}
            }),
            open.clone(),
        )
        .status(201),
        Step::get("/point/integration-api/payment-intents/INT33", open),
        Step::request(
            "DELETE",
            "/point/integration-api/devices/LOCAL__31/payment-intents/INT33",
            Some(&"local-cancel".parse()?),
            Vec::new(),
            Some(json!({"id":"INT33"})),
        ),
        Step::get(
            events,
            json!({"events":[
                {"payment_intent_id":"INT32","status":"OPEN"},
                {"payment_intent_id":"INT33","status":"CANCELED","created_on":"2030-06-01T09:22:00Z"}
            ]}),
        ),
        Step::get(
            "/point/integration-api/payment-intents/INT33/events",
            json!({"status":"CANCELED","created_on":"2030-06-01T09:22:00Z"}),
        ),
    ])
}

#[test]
fn amount_mismatch_blocks_cancellation() -> Result<()> {
    let current = serde_json::from_value(json!({
        "id":"INT33","device_id":"LOCAL__31","amount":2550,"state":"OPEN",
        "additional_info":{"external_reference":"purchase-33"}
    }))?;
    let device = "LOCAL__31".parse()?;
    check_open(&current, &device, 2550)?;
    assert!(check_open(&current, &device, 2551).is_err());
    Ok(())
}
