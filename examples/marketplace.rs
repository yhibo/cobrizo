//! Simulate a two-seller advanced payment, distinct refund scopes and a cancellation.
//! Partner access and real settlement are outside this example. The local fixture uses
//! two decimal places and a distinct fixed key for each write intent.
#[path = "support/server.rs"]
pub mod server;

use cobrizo::{Client, Field, Id, advanced_payment as payment, disbursement_refund as refund};
use serde_json::json;
use server::Step;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

const RELEASE: &str = "2030-06-12T10:00:00Z";

async fn reserve_and_capture(client: &Client) -> Result<payment::AdvancedPaymentResponse> {
    let payments = client.advanced_payment();
    let request = payment::Create {
        application_id: Some("101".into()),
        external_reference: Some("market-1".into()),
        capture: Some(false),
        payments: Some(vec![payment::AdvancedPaymentPaymentRequest {
            transaction_amount: Some("1000".parse()?),
            payment_method_id: Some("visa".into()),
            token: Some("fixture-payment".into()),
            installments: Some(1),
            ..Default::default()
        }]),
        disbursements: Some(vec![
            payment::AdvancedPaymentDisbursementRequest {
                collector_id: Some(81),
                amount: Some("700".parse()?),
                ..Default::default()
            },
            payment::AdvancedPaymentDisbursementRequest {
                collector_id: Some(82),
                amount: Some("300".parse()?),
                ..Default::default()
            },
        ]),
        payer: Some(payment::AdvancedPaymentPayerRequest {
            kind: Some("guest".into()),
            email: Some("buyer@example.invalid".into()),
            ..Default::default()
        }),
        ..payment::Create::default()
    };
    let held = payments.create(&request, &"local-reserve".parse()?).await?;
    if held.status.as_deref() != Some("authorized")
        || held.capture != Some(false)
        || held.external_reference != request.external_reference
    {
        return Err("could not confirm the reservation".into());
    }
    let paid = payments
        .capture(&held.id, &"local-capture".parse()?)
        .await?;
    if paid.id != held.id
        || paid.external_reference != held.external_reference
        || paid.status.as_deref() != Some("approved")
        || paid.capture != Some(true)
    {
        return Err("could not confirm capture".into());
    }
    let scheduled = payments
        .update_release_date(&paid.id, RELEASE, &"local-release".parse()?)
        .await?;
    if scheduled.id != paid.id || scheduled.external_reference != paid.external_reference {
        return Err("unexpected payment on the release schedule".into());
    }
    Ok(scheduled)
}

fn allocation(
    rows: &[payment::AdvancedPaymentDisbursement],
    seller: u64,
    cents: u64,
) -> Result<u64> {
    let item = rows
        .iter()
        .find(|r| r.collector_id == Some(seller))
        .ok_or("missing seller")?;
    if item.amount.as_ref().and_then(|n| n.to_minor_units(2)) != Some(cents)
        || item.money_release_date.as_deref() != Some(RELEASE)
    {
        return Err("unexpected allocation or release date".into());
    }
    item.id.ok_or_else(|| "missing disbursement ID".into())
}

fn check_refund(
    receipt: &refund::DisbursementRefundResponse,
    parent: &Id,
    part: Option<u64>,
    cents: u64,
) -> Result<()> {
    if receipt.advanced_payment_id != Some(parent.as_str().parse()?)
        || receipt.disbursement_id != part
        || receipt.amount.as_ref().and_then(|a| a.to_minor_units(2)) != Some(cents)
        || receipt.status.as_deref() != Some("approved")
    {
        return Err("unexpected payment, allocation, amount or refund status".into());
    }
    Ok(())
}

async fn refund_sellers(client: &Client, paid: &payment::AdvancedPaymentResponse) -> Result<()> {
    let Some(rows @ [_, _]) = paid.disbursements.as_deref() else {
        return Err("expected two disbursements".into());
    };
    // Resolve by collector ID. The provider can return disbursements in any order.
    let first = allocation(rows, 81, 70_000)?;
    let second = allocation(rows, 82, 30_000)?;
    if first == second {
        return Err("duplicate disbursement ID".into());
    }
    let refunds = client.disbursement_refund();
    let amount = refund::Create {
        amount: "150".parse()?,
    };
    let partial = refunds
        .create(
            &paid.id,
            &first.to_string().parse()?,
            &amount,
            &"local-first-part".parse()?,
        )
        .await?;
    check_refund(&partial, &paid.id, Some(first), 15_000)?;
    let total = refunds
        .total(
            &paid.id,
            &second.to_string().parse()?,
            &"local-second-full".parse()?,
        )
        .await?;
    check_refund(&total, &paid.id, Some(second), 30_000)?;
    if total.id == partial.id {
        return Err("duplicate refund ID".into());
    }
    let history = refunds
        .list_all(&paid.id)
        .await?
        .refunds
        .ok_or("missing refund history")?;
    for (receipt, part, cents) in [(partial, first, 15_000), (total, second, 30_000)] {
        let found = history
            .iter()
            .find(|r| r.id == receipt.id)
            .ok_or("refund not yet listed")?;
        check_refund(found, &paid.id, Some(part), cents)?;
    }
    Ok(())
}

async fn refund_whole_payments(client: &Client) -> Result<()> {
    // These two previously captured fixture sales are independent of the first sale.
    // Choose an explicit amount on one and the full outstanding balance on the other.
    let refunds = client.disbursement_refund();
    let first = "302".parse()?;
    let part = refund::CreateAll {
        amount: "100".parse()?,
    };
    let partial = refunds
        .create_all(&first, &part, &"local-basket-part".parse()?)
        .await?;
    check_refund(&partial, &first, None, 10_000)?;
    let second = "303".parse()?;
    let full = refunds
        .total_all(&second, &"local-basket-full".parse()?)
        .await?;
    check_refund(&full, &second, None, 90_000)
}

async fn cancel_pending(client: &Client) -> Result<()> {
    let payments = client.advanced_payment();
    let query = payment::Search {
        external_reference: Some("market-4".into()),
        status: Some("pending".into()),
        ..payment::Search::default()
    };
    let page = payments.search(&query).await?;
    let Some([held]) = page.results.as_deref() else {
        return Err("expected one open reservation".into());
    };
    if held.id.as_str() != "304"
        || held.external_reference != query.external_reference
        || held.capture != Some(false)
        || held.status != query.status
    {
        return Err("unexpected reservation".into());
    }
    let patch = payment::Update {
        description: Field::Value("Withdrawn".into()),
        ..Default::default()
    };
    let updated = payments
        .update(&held.id, &patch, &"local-describe".parse()?)
        .await?;
    if updated.id != held.id
        || updated.status != held.status
        || updated.capture != held.capture
        || updated.description.as_deref() != Some("Withdrawn")
    {
        return Err("unexpected reservation update".into());
    }

    // A 503 can hide a successful cancellation. Reconcile by ID without repeating the write.
    match payments.cancel(&held.id, &"local-cancel".parse()?).await {
        Ok(receipt) if receipt.id != held.id => return Err("unexpected cancellation ID".into()),
        Err(error) if !error.is_indeterminate() => return Err(error.into()),
        _ => {}
    }
    let current = payments.get(&held.id).await?;
    if current.id != held.id
        || current.external_reference != held.external_reference
        || current.capture != Some(false)
        || current.status.as_deref() != Some("cancelled")
    {
        return Err("cancellation is still unresolved".into());
    }
    Ok(())
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    let (client, server) = server::simulate(fixtures()?).await?;
    let paid = reserve_and_capture(&client).await?;
    refund_sellers(&client, &paid).await?;
    refund_whole_payments(&client).await?;
    cancel_pending(&client).await?;
    server.await??;
    println!("Checked a local split, four refund scopes and an ambiguous cancellation.");
    Ok(())
}

fn fixtures() -> Result<Vec<Step>> {
    let first = json!({
        "id":910,"advanced_payment_id":301,"disbursement_id":440,"amount":150,"status":"approved"
    });
    let second = json!({
        "id":911,"advanced_payment_id":301,"disbursement_id":441,"amount":300,"status":"approved"
    });
    let mut pending =
        json!({"id":304,"external_reference":"market-4","status":"pending","capture":false});
    let search = Step::get(
        "/v1/advanced_payments/search?external_reference=market-4&limit=30&offset=0&status=pending",
        json!({"results":[pending]}),
    );
    pending["description"] = json!("Withdrawn");
    let update = Step::json(
        "PUT",
        "/v1/advanced_payments/304",
        Some(&"local-describe".parse()?),
        json!({"description":"Withdrawn"}),
        pending.clone(),
    );
    pending["status"] = json!("cancelled");
    Ok(vec![
        Step::json(
            "POST",
            "/v1/advanced_payments",
            Some(&"local-reserve".parse()?),
            json!({
                "application_id":"101","external_reference":"market-1","capture":false,
                "payments":[{
                    "transaction_amount":1000,"payment_method_id":"visa",
                    "token":"fixture-payment","installments":1
                }],
                "disbursements":[{"collector_id":81,"amount":700},{"collector_id":82,"amount":300}],
                "payer":{"type":"guest","email":"buyer@example.invalid"}
            }),
            json!({"id":301,"status":"authorized","capture":false,"external_reference":"market-1"}),
        )
        .status(201),
        Step::json(
            "PUT",
            "/v1/advanced_payments/301",
            Some(&"local-capture".parse()?),
            json!({"capture":true}),
            json!({"id":301,"status":"approved","capture":true,"external_reference":"market-1"}),
        ),
        Step::json(
            "POST",
            "/v1/advanced_payments/301/disburses",
            Some(&"local-release".parse()?),
            json!({"money_release_date":RELEASE}),
            json!({
                "id":301,"external_reference":"market-1","disbursements":[
                    {"id":441,"collector_id":82,"amount":300,"money_release_date":RELEASE},
                    {"id":440,"collector_id":81,"amount":700,"money_release_date":RELEASE}
                ]
            }),
        ),
        Step::json(
            "POST",
            "/v1/advanced_payments/301/disbursements/440/refunds",
            Some(&"local-first-part".parse()?),
            json!({"amount":150}),
            first.clone(),
        )
        .status(201),
        Step::json(
            "POST",
            "/v1/advanced_payments/301/disbursements/441/refunds",
            Some(&"local-second-full".parse()?),
            json!({}),
            second.clone(),
        )
        .status(201),
        Step::get("/v1/advanced_payments/301/refunds", json!([second, first])),
        Step::json(
            "POST",
            "/v1/advanced_payments/302/refunds",
            Some(&"local-basket-part".parse()?),
            json!({"amount":100}),
            json!({"id":912,"advanced_payment_id":302,"amount":100,"status":"approved"}),
        )
        .status(201),
        Step::json(
            "POST",
            "/v1/advanced_payments/303/refunds",
            Some(&"local-basket-full".parse()?),
            json!({}),
            json!({"id":913,"advanced_payment_id":303,"amount":900,"status":"approved"}),
        )
        .status(201),
        search,
        update,
        Step::json(
            "PUT",
            "/v1/advanced_payments/304",
            Some(&"local-cancel".parse()?),
            json!({"status":"cancelled"}),
            json!({"error":"unavailable"}),
        )
        .status(503),
        Step::get("/v1/advanced_payments/304", pending),
    ])
}

#[test]
fn an_approved_refund_must_match_its_scope_and_amount() -> Result<()> {
    let receipt = serde_json::from_value(json!({
        "id":911,"advanced_payment_id":301,"disbursement_id":441,"amount":300,"status":"approved"
    }))?;
    let parent = "301".parse()?;
    check_refund(&receipt, &parent, Some(441), 30_000)?;
    assert!(check_refund(&receipt, &parent, Some(440), 30_000).is_err());
    assert!(check_refund(&receipt, &parent, None, 30_000).is_err());
    assert!(check_refund(&receipt, &parent, Some(441), 30_001).is_err());
    Ok(())
}
