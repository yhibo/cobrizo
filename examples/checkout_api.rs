//! Checkout API via online Orders. Three independent sales on loopback.
//! Manual processing, manual capture and a refund to one split participant.
//! Tokens are inert placeholders for buyer-side tokenization. Persist the
//! request and a unique key per intent before each write outside this fixture.
//! Loopback provides isolation. Missing mode fields cannot establish test mode.
#[path = "support/online/checkout_api.rs"]
mod fixture;
#[path = "support/server.rs"]
pub mod server;

use cobrizo::{Amount, Client, Id, order};

type Result<T = ()> = std::result::Result<T, Box<dyn std::error::Error>>;

fn cents(value: Option<&Amount>) -> Option<u64> {
    value?.to_minor_units(2)
}

// These local sales each have one card payment for ARS 1,200.00.
fn payment<'a>(
    receipt: &'a order::OrderResponse,
    reference: &str,
) -> Result<&'a order::PaymentResponse> {
    let tx = receipt
        .transactions
        .as_ref()
        .ok_or("missing transactions")?;
    let Some([card]) = tx.payments.as_deref() else {
        return Err("expected a single card payment".into());
    };
    let method = card.payment_method.as_ref().ok_or("missing card method")?;
    if receipt.reports_live_mode()
        || receipt.kind.as_deref() != Some("online")
        || receipt.external_reference.as_deref() != Some(reference)
        || receipt.user_id.as_ref().map(Id::as_str) != Some("42")
        || receipt
            .integration_data
            .as_ref()
            .and_then(|d| d.application_id.as_ref())
            .map(Id::as_str)
            != Some("43")
        || receipt.country_code.as_deref() != Some("ARG")
        || receipt.currency.as_ref().map(|c| c.as_str()) != Some("ARS")
        || cents(receipt.total_amount.as_ref()) != Some(120_000)
        || card.id.is_none()
        || method.kind.as_deref() != Some("credit_card")
        || cents(card.amount.as_ref()) != Some(120_000)
        || tx.cash_outs.as_ref().is_some_and(|items| !items.is_empty())
        || tx
            .chargebacks
            .as_ref()
            .is_some_and(|items| !items.is_empty())
    {
        return Err("reconcile the online sale before proceeding".into());
    }
    Ok(card)
}

fn accredited<'a>(receipt: &'a order::OrderResponse, reference: &str, id: &Id) -> Result<&'a Id> {
    let card = payment(receipt, reference)?;
    if &receipt.id != id
        || receipt.status.as_deref() != Some("processed")
        || receipt.status_detail.as_deref() != Some("accredited")
        || card.status != receipt.status
        || card.status_detail != receipt.status_detail
        || cents(receipt.total_paid_amount.as_ref()) != Some(120_000)
        || cents(card.paid_amount.as_ref()) != Some(120_000)
        || cents(card.refunded_amount.as_ref()) != Some(0)
        || receipt
            .transactions
            .as_ref()
            .and_then(|tx| tx.refunds.as_ref())
            .is_some_and(|v| !v.is_empty())
    {
        return Err("expected one accredited payment without reversals".into());
    }
    card.id
        .as_ref()
        .ok_or_else(|| "missing card transaction ID".into())
}

// A gross paid total may survive a refund. Check the linked reversal itself.
async fn confirm_refund(
    client: &Client,
    original: &order::OrderResponse,
    receipt: &order::OrderResponse,
    amount: u64,
) -> Result {
    let reference = original
        .external_reference
        .as_deref()
        .ok_or("missing local sale")?;
    let transaction = payment(original, reference)?
        .id
        .as_ref()
        .ok_or("missing transaction")?;
    let refund = |order: &order::OrderResponse| -> Result<Id> {
        let card = payment(order, reference)?;
        let Some([refund]) = order
            .transactions
            .as_ref()
            .and_then(|tx| tx.refunds.as_deref())
        else {
            return Err("expected one refund".into());
        };
        let (status, detail) = if amount == 120_000 {
            ("refunded", "refunded")
        } else {
            ("processed", "partially_refunded")
        };
        if order.id != original.id
            || card.id.as_ref() != Some(transaction)
            || order.status.as_deref() != Some(status)
            || order.status_detail.as_deref() != Some(detail)
            || card.status != order.status
            || card.status_detail != order.status_detail
            || refund.transaction_id.as_deref() != Some(transaction.as_str())
            || refund.status.as_deref() != Some("processed")
            || cents(refund.amount.as_ref()) != Some(amount)
            || cents(card.refunded_amount.as_ref()) != Some(amount)
        {
            return Err("refund needs reconciliation".into());
        }
        refund.id.clone().ok_or_else(|| "missing refund ID".into())
    };
    let expected = refund(receipt)?;
    let current = client.order().get(&original.id).await?;
    if refund(&current)? != expected {
        return Err("refund ID changed on readback".into());
    }
    Ok(())
}

async fn manual_processing(client: &Client) -> Result {
    let orders = client.order();
    let draft = order::Create {
        kind: Some("online".into()),
        processing_mode: Some("manual".into()),
        external_reference: Some("card-1".into()),
        total_amount: Some("1200.00".parse()?),
        payer: Some(order::PayerRequest {
            email: Some("buyer@example.invalid".into()),
            ..Default::default()
        }),
        transactions: Some(order::TransactionsRequest {
            payments: Some(vec![order::PaymentRequest {
                amount: Some("1200.00".parse()?),
                payment_method: Some(order::CreatePaymentMethodRequest {
                    id: Some("visa".parse()?),
                    kind: Some("credit_card".into()),
                    installments: Some(1),
                    token: Some("fixture-first".into()),
                    ..Default::default()
                }),
                ..Default::default()
            }]),
            ..Default::default()
        }),
        ..Default::default()
    };
    let opened = orders.create(&draft, &"open-1".parse()?).await?;
    let initial = payment(&opened, "card-1")?;
    if opened.processing_mode != draft.processing_mode
        || opened.status.as_deref() != Some("created")
        || initial.status != opened.status
        || cents(opened.total_paid_amount.as_ref()) != Some(0)
    {
        return Err("expected an unprocessed manual order".into());
    }
    let old_id = initial
        .id
        .as_ref()
        .ok_or("missing original transaction ID")?;

    // Buyer changes the installment count, then replaces the card before processing.
    let edit = order::UpdateTransaction {
        amount: draft.total_amount.clone(),
        payment_method: Some(order::PaymentMethodRequest {
            id: Some("visa".parse()?),
            kind: Some("credit_card".into()),
            installments: Some(2),
            token: Some("fixture-edit".into()),
            ..Default::default()
        }),
        ..Default::default()
    };
    let changed = orders
        .update_transaction(&opened.id, old_id, &edit, &"edit-1".parse()?)
        .await?;
    if changed.id.as_ref() != Some(old_id)
        || changed.live_mode == Some(true)
        || changed.status.as_deref() != Some("created")
        || cents(changed.amount.as_ref()) != Some(120_000)
        || changed.payment_method.as_ref().and_then(|m| m.installments) != Some(2)
    {
        return Err("unexpected transaction edit".into());
    }
    orders
        .delete_transaction(&opened.id, old_id, &"remove-1".parse()?)
        .await?;
    let replacement = order::CreateTransaction {
        payments: Some(vec![order::UpdateTransaction {
            amount: draft.total_amount.clone(),
            payment_method: Some(order::PaymentMethodRequest {
                id: Some("master".parse()?),
                kind: Some("credit_card".into()),
                installments: Some(1),
                token: Some("fixture-replacement".into()),
                ..Default::default()
            }),
            ..Default::default()
        }]),
        ..Default::default()
    };
    let added = orders
        .create_transaction(&opened.id, &replacement, &"add-1".parse()?)
        .await?;
    let Some([new_card]) = added.payments.as_deref() else {
        return Err("expected a replacement payment".into());
    };
    let new_id = new_card.id.as_ref().ok_or("missing replacement ID")?;
    let method = new_card
        .payment_method
        .as_ref()
        .ok_or("missing replacement method")?;
    if new_id == old_id
        || new_card.live_mode == Some(true)
        || new_card.status.as_deref() != Some("created")
        || cents(new_card.amount.as_ref()) != Some(120_000)
        || method.id.as_ref().map(Id::as_str) != Some("master")
        || method.kind.as_deref() != Some("credit_card")
        || method.installments != Some(1)
    {
        return Err("replacement transaction unconfirmed".into());
    }
    let processed = orders.process(&opened.id, &"process-1".parse()?).await?;
    if accredited(&processed, "card-1", &opened.id)? != new_id {
        return Err("processed a different card".into());
    }
    let paid = orders.get(&opened.id).await?;
    if accredited(&paid, "card-1", &opened.id)? != new_id {
        return Err("card changed on readback".into());
    }

    // Separate decision by the simulated shop to return the entire purchase.
    let receipt = orders.refund_total(&paid.id, &"full-1".parse()?).await?;
    confirm_refund(client, &paid, &receipt, 120_000).await
}

async fn manual_capture(client: &Client) -> Result {
    let orders = client.order();
    // Another order was processed automatically with capture_mode set to manual.
    let id = "ORD2".parse()?;
    let hold = orders.get(&id).await?;
    let card = payment(&hold, "card-2")?;
    if hold.id != id
        || hold.processing_mode.as_deref() != Some("automatic")
        || hold.capture_mode.as_deref() != Some("manual")
        || hold.status.as_deref() != Some("action_required")
        || hold.status_detail.as_deref() != Some("waiting_capture")
        || card.status != hold.status
        || card.status_detail != hold.status_detail
        || cents(hold.total_paid_amount.as_ref()) != Some(0)
    {
        return Err("expected a card awaiting capture".into());
    }
    // The simulator returns 503 on capture. Never repeat an uncertain write.
    match orders.capture(&id, &"capture-2".parse()?).await {
        Ok(receipt) => {
            if Some(accredited(&receipt, "card-2", &id)?) != card.id.as_ref() {
                return Err("unexpected captured transaction".into());
            }
        }
        Err(error) if error.is_indeterminate() => {}
        Err(error) => return Err(error.into()),
    }
    let paid = orders.get(&id).await?;
    let transaction = accredited(&paid, "card-2", &id)?;
    if Some(transaction) != card.id.as_ref() {
        return Err("capture readback differs from the hold".into());
    }
    let partial = order::Refund {
        transactions: Some(vec![order::TransactionRefundRequest {
            id: Some(transaction.clone()),
            amount: Some("100.00".parse()?),
        }]),
        ..Default::default()
    };
    let receipt = orders.refund(&id, &partial, &"partial-2".parse()?).await?;
    confirm_refund(client, &paid, &receipt, 10_000).await
}

async fn one_participant(client: &Client) -> Result {
    let orders = client.order();
    let page = orders
        .search(&order::Search {
            external_reference: Some("card-3".into()),
            page: Some(1),
            page_size: Some(2),
            ..Default::default()
        })
        .await?;
    let Some([hit]) = page.data.as_deref() else {
        return Err("no unique order candidate".into());
    };
    let id = "ORD3".parse()?; // Stored with the original split allocation.
    if hit.id != id
        || hit.reports_live_mode()
        || hit.external_reference.as_deref() != Some("card-3")
        || page.paging.and_then(|p| p.total).as_deref() != Some("1")
    {
        return Err("unexpected split search result".into());
    }
    let paid = orders.get(&id).await?;
    accredited(&paid, "card-3", &id)?;
    let Some([first, second]) = paid.splits.as_deref() else {
        return Err("expected two allocations".into());
    };
    let receiver = first.receiver_id.as_deref().ok_or("missing receiver")?;
    if receiver != "51"
        || first.receiver_type.as_deref() != Some("user")
        || cents(first.amount.as_ref()) != Some(40_000)
        || second.receiver_id.as_deref() != Some("52")
        || second.receiver_type.as_deref() != Some("user")
        || cents(second.amount.as_ref()) != Some(80_000)
    {
        return Err("split allocations changed".into());
    }
    // Keep the original identifier kind. Only receiver 51 is refunded in full.
    let receipt = orders
        .refund_split_total(
            &id,
            order::SplitTarget::Receiver(receiver),
            &"split-3".parse()?,
        )
        .await?;
    // This verifies the transaction amount. Participant settlement needs a separate ledger.
    confirm_refund(client, &paid, &receipt, 40_000).await
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result {
    let (client, server) = server::simulate(fixture::steps()?).await?;
    manual_processing(&client).await?;
    manual_capture(&client).await?;
    one_participant(&client).await?;
    server.await??;
    println!("Verified local card processing, capture recovery and three refund scopes.");
    Ok(())
}
