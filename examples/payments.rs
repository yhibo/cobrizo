//! Payments API on loopback. Each sale has its own reference and card token.
//! Persist a different idempotency key per write. These fixed keys are local only.
//! The examples deliberately keep approvals, cancellations and declines separate.
#[path = "support/online/payments.rs"]
mod fixture;
#[path = "support/server.rs"]
pub mod server;

use cobrizo::{Client, Field, Id, NumberAmount, payment, payment_refund};

type Result<T = ()> = std::result::Result<T, Box<dyn std::error::Error>>;

fn authorization(reference: &str, token: &str) -> Result<payment::Create> {
    // Only a synthetic stand-in for the token supplied by a buyer-side form.
    Ok(payment::Create {
        external_reference: Some(reference.into()),
        transaction_amount: Some("1200".parse()?),
        capture: Some(false),
        payment_method_id: Some("visa".into()),
        installments: Some(1),
        token: Some(token.into()),
        payer: Some(payment::PayerRequest {
            email: Some("buyer@example.invalid".into()),
            ..Default::default()
        }),
        ..Default::default()
    })
}

fn cents(value: Option<&NumberAmount>) -> Option<u64> {
    value?.to_minor_units(2)
}

fn check_payment(
    receipt: &payment::PaymentResponse,
    reference: &str,
    amount: u64,
    status: &str,
) -> Result {
    if receipt.live_mode != Some(false)
        || receipt.collector_id != Some(42)
        || receipt.external_reference.as_deref() != Some(reference)
        || receipt.currency_id.as_ref().map(|v| v.as_str()) != Some("ARS")
        || cents(receipt.transaction_amount.as_ref()) != Some(amount)
        || receipt.status.as_deref() != Some(status)
        || receipt.captured != Some(status == "approved" || status == "refunded")
        || (status == "authorized" && receipt.status_detail.as_deref() != Some("pending_capture"))
    {
        return Err("payment differs from the local sale".into());
    }
    Ok(())
}

async fn partial_capture(client: &Client) -> Result {
    let payments = client.payment();
    let request = authorization("sale-101", "fixture-one")?;
    let hold = payments.create(&request, &"hold-101".parse()?).await?;
    check_payment(&hold, "sale-101", 120_000, "authorized")?;

    // Omitted fields stay unchanged. Only this description is serialized.
    let patch = payment::Update {
        description: Field::Value("Short shipment".into()),
        ..Default::default()
    };
    let updated = payments
        .update(&hold.id, &patch, &"edit-101".parse()?)
        .await?;
    check_payment(&updated, "sale-101", 120_000, "authorized")?;
    if updated.id != hold.id || updated.description.as_deref() != Some("Short shipment") {
        return Err("authorization update did not match".into());
    }
    let shipped = "950".parse()?;
    let paid = payments
        .capture_amount(&hold.id, &shipped, &"capture-101".parse()?)
        .await?;
    check_payment(&paid, "sale-101", 95_000, "approved")?;
    if paid.id != hold.id || paid.status_detail.as_deref() != Some("accredited") {
        return Err("unexpected capture receipt".into());
    }

    let refunds = client.payment_refund();
    let partial = payment_refund::Create {
        amount: "125".parse()?,
    };
    let receipt = refunds
        .create(&paid.id, &partial, &"refund-101".parse()?)
        .await?;
    let list = refunds.list(&paid.id).await?;
    let [entry] = list.as_slice() else {
        return Err("expected one refund for this synthetic payment".into());
    };
    let detail = refunds.get(&paid.id, &receipt.id).await?;
    for refund in [&receipt, entry, &detail] {
        if refund.id != receipt.id
            || refund.payment_id != Some(paid.id.as_str().parse()?)
            || cents(refund.amount.as_ref()) != Some(12_500)
            || refund.status.as_deref() != Some("approved")
        {
            return Err("reconcile the partial refund".into());
        }
    }
    // A partially refunded payment can still say approved.
    let after = payments.get(&paid.id).await?;
    check_payment(&after, "sale-101", 95_000, "approved")?;
    if after.id != paid.id
        || after.status_detail.as_deref() != Some("partially_refunded")
        || cents(after.transaction_amount_refunded.as_ref()) != Some(12_500)
    {
        return Err("partial refund missing from payment".into());
    }
    Ok(())
}

async fn full_capture(client: &Client) -> Result {
    let payments = client.payment();
    let id = "102".parse()?; // Previously stored with this independent sale.
    let hold = payments.get(&id).await?;
    check_payment(&hold, "sale-102", 120_000, "authorized")?;
    if hold.id != id {
        return Err("authorization ID changed".into());
    }
    let paid = payments.capture(&id, None, &"capture-102".parse()?).await?;
    check_payment(&paid, "sale-102", 120_000, "approved")?;
    if paid.id != id || paid.status_detail.as_deref() != Some("accredited") {
        return Err("full capture unconfirmed".into());
    }
    let refund = client
        .payment_refund()
        .total(&id, &"refund-102".parse()?)
        .await?;
    let after = payments.get(&id).await?;
    check_payment(&after, "sale-102", 120_000, "refunded")?;
    if refund.payment_id != Some(102)
        || refund.status.as_deref() != Some("approved")
        || cents(refund.amount.as_ref()) != Some(120_000)
        || after.id != id
        || cents(after.transaction_amount_refunded.as_ref()) != Some(120_000)
    {
        return Err("full refund unconfirmed".into());
    }
    Ok(())
}

async fn release_hold(client: &Client) -> Result {
    let payments = client.payment();
    // The shop lost a response. Locate a candidate, then verify it by ID.
    let query = payment::Search {
        external_reference: Some("sale-103".into()),
        limit: Some(2),
        ..Default::default()
    };
    let page = payments.search(&query).await?;
    let Some([hit]) = page.results.as_deref() else {
        return Err("expected a single authorization candidate".into());
    };
    if page.paging.and_then(|p| p.total) != Some(1)
        || hit.live_mode != Some(false)
        || hit.external_reference != query.external_reference
        || hit.collector_id.as_ref().map(Id::as_str) != Some("42")
        || hit.currency_id.as_ref().map(|c| c.as_str()) != Some("ARS")
        || cents(hit.transaction_amount.as_ref()) != Some(120_000)
        || hit.status.as_deref() != Some("authorized")
        || hit.captured != Some(false)
    {
        return Err("ambiguous payment search".into());
    }
    let id = hit.id.as_ref().ok_or("missing payment ID")?;
    let current = payments.get(id).await?;
    check_payment(&current, "sale-103", 120_000, "authorized")?;
    if &current.id != id {
        return Err("candidate ID mismatch".into());
    }
    let canceled = payments.cancel(id, &"release-103".parse()?).await?;
    check_payment(&canceled, "sale-103", 120_000, "cancelled")?;
    if &canceled.id != id {
        return Err("cancellation ID mismatch".into());
    }
    Ok(())
}

async fn declines(client: &Client) -> Result {
    let payments = client.payment();
    let request = authorization("sale-104", "fixture-two")?;
    // Creation returned HTTP 201. No capture or automatic retry follows.
    let declined = payments.create(&request, &"hold-104".parse()?).await?;
    check_payment(&declined, "sale-104", 120_000, "rejected")?;
    if declined.status_detail.as_deref() != Some("cc_rejected_insufficient_amount") {
        return Err("unexpected decline reason".into());
    }

    // Two declined sales, one per page. The cursor advances on demand.
    let mut cursor = payments.search_all(&payment::Search {
        status: Some("rejected".into()),
        limit: Some(1),
        ..Default::default()
    });
    let mut ids = std::collections::HashSet::new();
    while let Some(row) = cursor.next().await? {
        if row.live_mode != Some(false)
            || row.status.as_deref() != Some("rejected")
            || row.collector_id.as_ref().map(Id::as_str) != Some("42")
            || !ids.insert(row.id.ok_or("missing decline ID")?)
        {
            return Err("unexpected row in decline history".into());
        }
    }
    if ids.len() != 2 || !ids.contains(&declined.id) {
        return Err("decline history incomplete".into());
    }
    Ok(())
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result {
    let (client, server) = server::simulate(fixture::steps()?).await?;
    partial_capture(&client).await?;
    full_capture(&client).await?;
    release_hold(&client).await?;
    declines(&client).await?;
    server.await??;
    println!("Verified local captures, refunds, cancellation and paginated declines.");
    Ok(())
}
