//! Find an active card method and quote installments for a synthetic Argentine seller.
//! The simulator never receives card details or an identification number.
#[path = "support/server.rs"]
pub mod server;

use cobrizo::{Options, ReadRetry, installments::Query};
use serde_json::json;
use server::Step;
use std::time::Duration;

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let quote_path = "/v1/payment_methods/installments?payment_method_id=visa&amount=1200.00";
    let (client, server) = server::simulate(vec![
        Step::get(
            "/users/me",
            json!({"id":42,"site_id":"MLA","country_id":"AR"}),
        ),
        Step::get(
            "/v1/identification_types",
            json!([{"id":"DNI","type":"number"}]),
        ),
        Step::get(
            "/v1/payment_methods",
            json!([
                {"id":"rapipago","payment_type_id":"ticket","status":"active"},
                {"id":"visa","payment_type_id":"credit_card","status":"active"}
            ]),
        ),
        Step::get(quote_path, json!({})).status(503),
        Step::get(
            quote_path,
            json!([{
                "payment_method_id":"visa","payment_type_id":"credit_card",
                "payer_costs":[
                    {"installments":1,"total_amount":1200,"installment_amount":1200},
                    {"installments":3,"total_amount":1260,"installment_amount":420}
                ]
            }]),
        ),
    ])
    .await?;

    let seller = client.user().get().await?;
    if seller.id.as_str() != "42"
        || seller.site_id.as_deref() != Some("MLA")
        || seller.country_id.as_deref() != Some("AR")
    {
        return Err("unexpected seller or site".into());
    }
    let documents = client.identification_type().list().await?;
    if !documents.iter().any(|doc| doc.id.as_str() == "DNI") {
        return Err("DNI unavailable for this site".into());
    }
    let method = client
        .payment_method()
        .get()
        .await?
        .into_iter()
        .find(|method| {
            method.id.as_str() == "visa"
                && method.status.as_deref() == Some("active")
                && method.payment_type_id.as_deref() == Some("credit_card")
        })
        .ok_or("card method unavailable")?;

    // Scope one extra GET attempt to this view of the same connection pool.
    let pricing = client.with_options(Options {
        timeout: Some(Duration::from_secs(3)),
        read_retry: Some(ReadRetry {
            max_retries: 1,
            initial_delay: Duration::from_millis(50),
            ..Default::default()
        }),
        ..Default::default()
    })?;
    let query = Query::new(method.id, "1200.00".parse()?);
    let quotes = pricing.installments().get(&query).await?;
    server.await??;

    // This fixture has a single issuer option. Preserve both quoted amounts.
    let [quote] = quotes.as_slice() else {
        return Err("expected a single quote for the local cart".into());
    };
    if quote.payment_method_id != query.payment_method_id
        || quote.payment_type_id != method.payment_type_id
    {
        return Err("quote belongs to another method".into());
    }
    let plan = quote
        .payer_costs
        .iter()
        .find(|cost| cost.installments == 3)
        .ok_or("requested installment plan unavailable")?;
    if plan.total_amount.to_minor_units(2) != Some(126_000)
        || plan.installment_amount.to_minor_units(2) != Some(42_000)
    {
        return Err("unexpected financing terms".into());
    }
    println!(
        "Local quote for ARS 1,200.00 with three installments of ARS 420.00. Total ARS 1,260.00."
    );
    Ok(())
}
