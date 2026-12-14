//! Configure a simulated Point terminal and inspect two print actions.
//! Real setup changes device behavior and printing can consume paper.
//! No action in this example reaches a terminal or establishes payment status.
#[path = "support/server.rs"]
pub mod server;

use base64::{Engine, engine::general_purpose::STANDARD};
use cobrizo::{
    Id,
    terminals::{Action, Api, List, Mode, Print, Setup},
};
use serde_json::{Value, json};
use server::Step;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

const TICKET: &str = concat!(
    "{center}{b}Printer test{/b}{br}",
    "Check the alignment of this sample text.{br}",
    "Local simulation only. No purchase was made.{br}{/center}"
);
// An 8 × 8 monochrome X, included as Base64 to keep the fixture self-contained.
const SAMPLE_PNG: &str = concat!(
    "iVBORw0KGgoAAAANSUhEUgAAAAgAAAAIAQAAAADsdIMmAAAAFUlEQVR4",
    "nGOoY9jLcJvhORDeBrLqAC/gBftzh1jWAAAAAElFTkSuQmCC"
);

async fn configure(api: Api<'_>) -> Result<Id> {
    let filters = List {
        store_id: Some("40".parse()?),
        pos_id: Some("7".parse()?),
        ..List::default()
    };
    let page = api.list(&filters).await?;
    let [terminal] = page.data.terminals.as_slice() else {
        return Err("expected a single terminal for this register".into());
    };
    if terminal.store_id != filters.store_id
        || terminal.pos_id != filters.pos_id
        || terminal.operating_mode != "STANDALONE"
    {
        return Err("unexpected device assignment or operating mode".into());
    }

    // Setup takes no key. If the outcome is ambiguous, list again before making a change.
    let batch = api
        .setup(&[Setup {
            id: terminal.id.clone(),
            operating_mode: Mode::Pdv,
        }])
        .await?;
    let [updated] = batch.terminals.as_slice() else {
        return Err("expected one terminal in the setup receipt".into());
    };
    if updated.id != terminal.id || updated.operating_mode != "PDV" {
        return Err("unconfirmed mode change".into());
    }
    Ok(updated.id.clone())
}

fn verify_action(action: &Action, device: &Id, reference: &str, subtype: &str) -> Result<()> {
    let target = &action.config.as_ref().ok_or("missing print target")?.point;
    if &target.terminal_id != device
        || target.subtype != subtype
        || action.kind.as_deref() != Some("print")
        || action.external_reference.as_deref() != Some(reference)
    {
        return Err("unexpected print action".into());
    }
    Ok(())
}

async fn cancel_sample(api: Api<'_>, device: &Id) -> Result<()> {
    let print = Print::custom(device.clone(), "sample-text", TICKET)?;
    let created = api.create_action(&print, &"local-text".parse()?).await?;
    let current = api.get_action(&created.id).await?;
    verify_action(&current, device, "sample-text", "custom")?;
    if current.id != created.id || current.status != "created" {
        return Err("cannot cancel this print action".into());
    }
    // The state could still change between the read and cancellation.
    api.cancel_action(&current.id, &"local-cancel-text".parse()?)
        .await?;
    Ok(())
}

async fn check_image(api: Api<'_>, device: &Id) -> Result<()> {
    // Print::image accepts raw file bytes. The SDK handles the wire encoding.
    let png = STANDARD.decode(SAMPLE_PNG)?;
    let image = Print::image(device.clone(), "sample-image", &png)?;
    let created = api.create_action(&image, &"local-image".parse()?).await?;
    let current = api.get_action(&created.id).await?;
    verify_action(&current, device, "sample-image", "image")?;
    if current.id != created.id || current.status != "processed" {
        return Err("unconfirmed image print".into());
    }
    Ok(())
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    // Distinct fixed keys model three persisted write intents on loopback.
    let (client, server) = server::simulate(fixtures()?).await?;
    let api = client.terminals();
    let device = configure(api).await?;
    cancel_sample(api, &device).await?;
    check_image(api, &device).await?;
    server.await??;
    println!("Checked simulated terminal setup, text cancellation and PNG printing.");
    Ok(())
}

fn print_steps(
    id: &str,
    reference: &str,
    subtype: &str,
    content: &str,
    key: &str,
    status: &str,
) -> Result<[Step; 2]> {
    let config = json!({"point":{"terminal_id":"LOCAL__7","subtype":subtype}});
    let create = Step::json(
        "POST",
        "/terminals/v1/actions",
        Some(&key.parse()?),
        json!({"type":"print","external_reference":reference,"config":config,"content":content}),
        json!({"id":id,"status":"created"}),
    )
    .status(201);
    let read = Step::get(
        &format!("/terminals/v1/actions/{id}"),
        json!({"id":id,"type":"print","external_reference":reference,"status":status,"config":config}),
    );
    Ok([create, read])
}

fn fixtures() -> Result<Vec<Step>> {
    let mut steps = vec![
        Step::get(
            "/terminals/v1/list?store_id=40&pos_id=7",
            json!({"data":{"terminals":[{
                "id":"LOCAL__7","store_id":40,"pos_id":7,"operating_mode":"STANDALONE"
            }]}}),
        ),
        Step::json(
            "PATCH",
            "/terminals/v1/setup",
            None,
            json!({"terminals":[{"id":"LOCAL__7","operating_mode":"PDV"}]}),
            json!({"terminals":[{"id":"LOCAL__7","operating_mode":"PDV"}]}),
        ),
    ];
    steps.extend(print_steps(
        "A1",
        "sample-text",
        "custom",
        TICKET,
        "local-text",
        "created",
    )?);
    steps.push(
        Step::post(
            "/terminals/v1/actions/A1/cancel",
            &"local-cancel-text".parse()?,
            Vec::new(),
            Some(Value::Null),
        )
        .status(204),
    );
    steps.extend(print_steps(
        "A2",
        "sample-image",
        "image",
        SAMPLE_PNG,
        "local-image",
        "processed",
    )?);
    Ok(steps)
}

#[tokio::test]
async fn an_already_processed_print_cannot_be_canceled() -> Result<()> {
    let steps = print_steps(
        "A1",
        "sample-text",
        "custom",
        TICKET,
        "local-text",
        "processed",
    )?;
    let (client, server) = server::simulate(Vec::from(steps)).await?;
    let error = cancel_sample(client.terminals(), &"LOCAL__7".parse()?)
        .await
        .expect_err("processed prints must stop before cancellation");
    server.await??;
    assert_eq!(error.to_string(), "cannot cancel this print action");
    Ok(())
}
