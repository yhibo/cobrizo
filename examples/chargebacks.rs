//! Look up a grouped dispute in Argentina and compare the legacy read format.
#[path = "support/server.rs"]
pub mod server;

use cobrizo::{Client, chargeback::Search};
use serde_json::json;
use server::Step;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

async fn inspect_case(client: &Client) -> Result<()> {
    // Bind the authenticated seller from trusted configuration, never a notification.
    let seller = client.chargeback().for_seller(501)?;
    let payment_id = 92;
    let page = seller
        .search(&Search {
            payment_id: Some(payment_id),
            ..Search::default()
        })
        .await?;
    let Some([hit]) = page.results.as_deref() else {
        return Err("expected one dispute for this fixture".into());
    };
    let case = seller.get(&hit.id).await?;
    if case.id != hit.id
        || case.live_mode != Some(false)
        || !case
            .payments
            .as_deref()
            .is_some_and(|ids| ids.contains(&payment_id))
        || case.currency_id.as_ref().map(|c| c.as_str()) != Some("ARS")
        || case.amount.as_ref().and_then(|a| a.to_minor_units(2)) != Some(48_050)
    {
        return Err("the case does not match the disputed purchase".into());
    }

    // Eligibility alone does not settle a dispute. Leave supporting files private.
    if case.coverage_eligible() != Some(true)
        || case.coverage_applied != Some(false)
        || case.documentation_required != Some(true)
        || case.date_documentation_deadline.is_none()
    {
        return Err("unexpected case review requirements".into());
    }
    Ok(())
}

// A separate historical record illustrates the original unscoped SDK methods.
// Never use these as a fallback when a seller-scoped request fails.
async fn inspect_legacy_case(client: &Client) -> Result<()> {
    let legacy = client.chargeback();
    let query = Search {
        payment_id: Some(61),
        ..Search::default()
    };
    let page = legacy.search(&query).await?;
    let Some([hit]) = page.results.as_deref() else {
        return Err("expected one historical case".into());
    };
    let detail = legacy.get(&hit.id).await?;
    if detail.id != hit.id
        || detail.payment_id != query.payment_id
        || detail.live_mode != Some(false)
        || detail.coverage_eligible() != Some(false)
    {
        return Err("unexpected historical case".into());
    }
    Ok(())
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    let grouped = json!({
        "id":721, "payments":[91,92], "amount":"480.50", "currency":"ARS",
        "coverage_eligible":true, "coverage_applied":false, "live_mode":false,
        "documentation_required":true, "date_documentation_deadline":"2030-05-20T12:00:00Z"
    });
    let legacy = json!({"id":630, "payment_id":61, "coverage_elegible":false, "live_mode":false});
    let (client, server) = server::simulate(vec![
        Step::get(
            "/v1/chargebacks/search?limit=10&offset=0&payment_id=92",
            json!({"results":[{"id":721,"payments":[91,92]}]}),
        )
        .caller("501"),
        Step::get("/v1/chargebacks/721", grouped).caller("501"),
        Step::get(
            "/v1/chargebacks/search?limit=30&offset=0&payment_id=61",
            json!({"results":[legacy]}),
        ),
        Step::get("/v1/chargebacks/630", legacy),
    ])
    .await?;
    inspect_case(&client).await?;
    inspect_legacy_case(&client).await?;
    server.await??;
    println!(
        "Checked a grouped dispute awaiting documentation and a separate legacy case on loopback."
    );
    Ok(())
}

#[tokio::test]
async fn forbidden_case_stops_without_an_unscoped_retry() -> Result<()> {
    let (client, server) = server::simulate(vec![
        Step::get(
            "/v1/chargebacks/search?limit=10&offset=0&payment_id=92",
            json!({"results":[{"id":721,"payments":[91,92]}]}),
        )
        .caller("501"),
        Step::get("/v1/chargebacks/721", json!({"error":"forbidden"}))
            .caller("501")
            .status(403),
    ])
    .await?;
    let error = inspect_case(&client)
        .await
        .expect_err("a forbidden case must stop the lookup");
    server.await??;
    assert!(matches!(
        error.downcast_ref::<cobrizo::Error>(),
        Some(cobrizo::Error::Request {
            kind: cobrizo::Failure::Forbidden,
            ..
        })
    ));
    Ok(())
}
