//! Create a plan, enroll a member, reconcile one invoice and pause future billing.
//! The simulator owns the entire timeline. Fixed keys are for local use only.
#[path = "support/server.rs"]
pub mod server;

use cobrizo::{
    Client, Field, Id, invoice, pre_approval as subscription, pre_approval_plan as plan,
};
use serde_json::json;
use server::Step;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

async fn monthly_plan(client: &Client) -> Result<Id> {
    let plans = client.pre_approval_plan();
    let terms = plan::AutoRecurring {
        frequency: Some(1),
        frequency_type: Some("months".into()),
        transaction_amount: Some("2500".parse()?),
        currency_id: Some("ARS".parse()?),
        ..plan::AutoRecurring::default()
    };
    let request = plan::Create {
        reason: Some("Reading room".into()),
        back_url: Some("https://example.invalid/return".into()),
        auto_recurring: Some(terms),
        ..plan::Create::default()
    };
    let created = plans.create(&request, &"local-plan".parse()?).await?;
    let rename = plan::Update {
        reason: Field::Value("Monthly reading room".into()),
        ..plan::Update::default()
    };
    let renamed = plans
        .update(&created.id, &rename, &"local-rename".parse()?)
        .await?;
    let current = plans.get(&created.id).await?;
    let terms = current.auto_recurring.ok_or("plan has no terms")?;
    if renamed.id != created.id
        || current.id != created.id
        || current.reason != renamed.reason
        || current.reason.as_deref() != Some("Monthly reading room")
        || current.status.as_deref() != Some("active")
        || terms.frequency != Some(1)
        || terms.frequency_type.as_deref() != Some("months")
        || terms.currency_id.as_ref().map(|c| c.as_str()) != Some("ARS")
        || terms.transaction_amount.and_then(|n| n.to_minor_units(2)) != Some(250_000)
    {
        return Err("unexpected monthly plan".into());
    }

    // Inspect the first page, then start an independent cursor that spans both pages.
    let query = plan::Search {
        status: Some("active".into()),
        limit: Some(1),
        ..plan::Search::default()
    };
    let first = plans.search(&query).await?;
    if first.paging.and_then(|p| p.total) != Some(2) {
        return Err("expected two active plans".into());
    }
    let mut active = plans.search_all(&query);
    while let Some(row) = active.next().await? {
        if row.id == current.id && row.status == current.status && row.reason == current.reason {
            return Ok(row.id);
        }
    }
    Err("missing monthly plan in search".into())
}

async fn enroll(client: &Client, plan_id: &Id) -> Result<Id> {
    // The plan supplies the schedule. The member's token is single-use.
    let subscriptions = client.pre_approval();
    let request = subscription::Create {
        preapproval_plan_id: Some(plan_id.as_str().into()),
        payer_email: Some("reader@example.invalid".into()),
        card_token_id: Some("fixture-enrollment".into()),
        external_reference: Some("club-21".into()),
        back_url: Some("https://example.invalid/return".into()),
        status: Some("authorized".into()),
        ..subscription::Create::default()
    };
    let member = subscriptions
        .create(&request, &"local-enroll".parse()?)
        .await?;
    let current = subscriptions.get(&member.id).await?;
    if current.id != member.id
        || current.preapproval_plan_id != request.preapproval_plan_id
        || current.external_reference != request.external_reference
        || current.status != request.status
    {
        return Err("unexpected enrollment".into());
    }
    let query = subscription::Search {
        preapproval_plan_id: request.preapproval_plan_id,
        status: request.status,
        ..subscription::Search::default()
    };
    let page = subscriptions.search(&query).await?;
    let Some([hit]) = page.results.as_deref() else {
        return Err("expected one member".into());
    };
    if hit.id.as_ref() != Some(&current.id) || hit.external_reference != current.external_reference
    {
        return Err("unexpected member in search".into());
    }
    Ok(current.id)
}

async fn reconcile_debit(client: &Client, member: &Id) -> Result<()> {
    let invoices = client.invoice();
    let query = invoice::Search {
        preapproval_id: Some(member.as_str().into()),
        ..invoice::Search::default()
    };
    let page = invoices.search(&query).await?;
    let Some([row]) = page.results.as_deref() else {
        return Err("expected the first billing cycle".into());
    };
    let bill = invoices.get(&row.id).await?;
    if bill.id != row.id
        || bill.preapproval_id != query.preapproval_id
        || bill.external_reference.as_deref() != Some("club-21")
        || bill.status.as_deref() != Some("processed")
        || bill.currency_id.as_ref().map(|c| c.as_str()) != Some("ARS")
        || bill
            .transaction_amount
            .as_ref()
            .and_then(|n| n.to_minor_units(2))
            != Some(250_000)
    {
        return Err("unexpected invoice".into());
    }

    // A processed invoice can have a rejected payment. Read the payment separately.
    let linked = bill.payment.ok_or("invoice has no payment")?;
    let payment_id = linked.id.ok_or("missing payment ID")?;
    let payment = client.payment().get(&payment_id).await?;
    if payment.id != payment_id
        || payment.live_mode != Some(false)
        || payment.status != linked.status
        || payment.status.as_deref() != Some("approved")
        || payment.status_detail.as_deref() != Some("accredited")
        || payment.external_reference != bill.external_reference
        || payment.currency_id != bill.currency_id
        || payment.transaction_amount.and_then(|n| n.to_minor_units(2)) != Some(250_000)
        || payment
            .transaction_amount_refunded
            .and_then(|n| n.to_minor_units(2))
            != Some(0)
    {
        return Err("could not confirm the invoice payment".into());
    }
    Ok(())
}

async fn pause(client: &Client, member: &Id, plan_id: &Id) -> Result<()> {
    let subscriptions = client.pre_approval();
    let patch = subscription::Update {
        status: Field::Value("paused".into()),
        ..subscription::Update::default()
    };
    let paused = subscriptions
        .update(member, &patch, &"local-pause".parse()?)
        .await?;
    if paused.id != *member || paused.status.as_deref() != Some("paused") {
        return Err("unexpected pause receipt".into());
    }
    let mut rows = subscriptions.search_all(&subscription::Search {
        preapproval_plan_id: Some(plan_id.as_str().into()),
        status: paused.status,
        ..subscription::Search::default()
    });
    let row = rows.next().await?.ok_or("paused member missing")?;
    if row.id.as_ref() != Some(member)
        || row.status.as_deref() != Some("paused")
        || row.preapproval_plan_id.as_deref() != Some(plan_id.as_str())
    {
        return Err("could not verify the pause".into());
    }
    Ok(())
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    let (client, server) = server::simulate(fixtures()?).await?;
    let plan = monthly_plan(&client).await?;
    let member = enroll(&client, &plan).await?;
    reconcile_debit(&client, &member).await?;
    pause(&client, &member, &plan).await?;
    server.await??;
    println!("Checked one simulated monthly debit and paused the local subscription.");
    Ok(())
}

fn billing_cycle(status: &str, detail: &str) -> Vec<Step> {
    let bill = json!({
        "id":701,"preapproval_id":"SUB1","external_reference":"club-21","status":"processed",
        "payment":{"id":850,"status":status},"currency_id":"ARS","transaction_amount":"2500.00"
    });
    vec![
        Step::get(
            "/authorized_payments/search?limit=12&offset=0&preapproval_id=SUB1",
            json!({"results":[{"id":701}]}),
        ),
        Step::get("/authorized_payments/701", bill),
        Step::get(
            "/v1/payments/850",
            json!({
                "id":850,"live_mode":false,"status":status,"status_detail":detail,
                "external_reference":"club-21","currency_id":"ARS",
                "transaction_amount":2500,"transaction_amount_refunded":0
            }),
        ),
    ]
}

fn fixtures() -> Result<Vec<Step>> {
    let terms = json!({
        "frequency":1,"frequency_type":"months","transaction_amount":2500,"currency_id":"ARS"
    });
    let plan = json!({
        "id":"PLAN1","reason":"Monthly reading room","status":"active","auto_recurring":terms
    });
    let page_one = "/preapproval_plan/search?limit=1&offset=0&status=active";
    let first = json!({"paging":{"total":2},"results":[{"id":"PLAN0","status":"active"}]});
    let mut member = json!({
        "id":"SUB1","preapproval_plan_id":"PLAN1","external_reference":"club-21","status":"authorized"
    });
    let mut steps = vec![
        Step::json(
            "POST",
            "/preapproval_plan",
            Some(&"local-plan".parse()?),
            json!({
                "reason":"Reading room","back_url":"https://example.invalid/return",
                "auto_recurring":terms
            }),
            json!({"id":"PLAN1","status":"active"}),
        )
        .status(201),
        Step::json(
            "PUT",
            "/preapproval_plan/PLAN1",
            Some(&"local-rename".parse()?),
            json!({"reason":"Monthly reading room"}),
            plan.clone(),
        ),
        Step::get("/preapproval_plan/PLAN1", plan.clone()),
        Step::get(page_one, first.clone()),
        Step::get(page_one, first),
        Step::get(
            "/preapproval_plan/search?limit=1&offset=1&status=active",
            json!({"paging":{"total":2},"results":[plan]}),
        ),
        Step::json(
            "POST",
            "/preapproval",
            Some(&"local-enroll".parse()?),
            json!({
                "preapproval_plan_id":"PLAN1","payer_email":"reader@example.invalid",
                "card_token_id":"fixture-enrollment","status":"authorized",
                "back_url":"https://example.invalid/return","external_reference":"club-21"
            }),
            member.clone(),
        )
        .status(201),
        Step::get("/preapproval/SUB1", member.clone()),
        Step::get(
            "/preapproval/search?limit=30&offset=0&preapproval_plan_id=PLAN1&status=authorized",
            json!({"results":[member]}),
        ),
    ];
    steps.extend(billing_cycle("approved", "accredited"));
    member["status"] = json!("paused");
    steps.push(Step::json(
        "PUT",
        "/preapproval/SUB1",
        Some(&"local-pause".parse()?),
        json!({"status":"paused"}),
        member.clone(),
    ));
    steps.push(Step::get(
        "/preapproval/search?limit=100&offset=0&preapproval_plan_id=PLAN1&status=paused",
        json!({"paging":{"total":1},"results":[member]}),
    ));
    Ok(steps)
}

#[tokio::test]
async fn a_processed_invoice_can_have_a_rejected_payment() -> Result<()> {
    let (client, server) =
        server::simulate(billing_cycle("rejected", "cc_rejected_insufficient_amount")).await?;
    let error = reconcile_debit(&client, &"SUB1".parse()?)
        .await
        .expect_err("the payment was rejected");
    server.await??;
    assert_eq!(error.to_string(), "could not confirm the invoice payment");
    Ok(())
}
