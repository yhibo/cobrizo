//! Checkout API via online Orders. Independent sales on loopback.
//! Run `cargo run --frozen --example checkout_api` with dependencies cached.
//! Automatic Visa approval and decline, manual processing, manual capture and a split refund.
//! Tokens are inert placeholders for buyer-side tokenization. Persist the
//! request and a unique key per intent before each write outside this fixture.
//! Loopback provides isolation. Missing mode fields cannot establish test mode.
#[path = "support/online/checkout_api.rs"]
mod fixture;
#[path = "support/server.rs"]
pub mod server;

use cobrizo::{Amount, Client, Error, Failure, Id, order};

type Result<T = ()> = std::result::Result<T, Box<dyn std::error::Error>>;

fn cents(value: Option<&Amount>) -> Option<u64> {
    value?.to_minor_units(2)
}

// The successful refund examples start with a sale of ARS 1,200.00.
const REFUND_SALE_CENTS: u64 = 120_000;
// The Visa examples each request ARS 2,501.00 in one installment.
const VISA_CENTS: u64 = 250_100;
const DECLINE_REFERENCE: &str = "card-5";

fn application_id(receipt: &order::OrderResponse) -> Option<&Id> {
    receipt.integration_data.as_ref()?.application_id.as_ref()
}

fn check_sale(receipt: &order::OrderResponse, reference: &str, expected_cents: u64) -> Result {
    if receipt.reports_live_mode()
        || receipt.kind.as_deref() != Some("online")
        || receipt.external_reference.as_deref() != Some(reference)
        || receipt.user_id.as_ref().map(Id::as_str) != Some("42")
        || application_id(receipt).map(Id::as_str) != Some("43")
        || receipt.country_code.as_deref() != Some("ARG")
        || receipt.currency.as_ref().map(|c| c.as_str()) != Some("ARS")
        || cents(receipt.total_amount.as_ref()) != Some(expected_cents)
    {
        return Err("reconcile the online sale before proceeding".into());
    }
    Ok(())
}

fn payment<'a>(
    receipt: &'a order::OrderResponse,
    reference: &str,
    expected_cents: u64,
) -> Result<&'a order::PaymentResponse> {
    check_sale(receipt, reference, expected_cents)?;
    let tx = receipt
        .transactions
        .as_ref()
        .ok_or("missing transactions")?;
    let Some([card]) = tx.payments.as_deref() else {
        return Err("expected a single card payment".into());
    };
    let method = card.payment_method.as_ref().ok_or("missing card method")?;
    if card.id.is_none()
        || method.kind.as_deref() != Some("credit_card")
        || cents(card.amount.as_ref()) != Some(expected_cents)
        || tx.cash_outs.as_ref().is_some_and(|items| !items.is_empty())
        || tx
            .chargebacks
            .as_ref()
            .is_some_and(|items| !items.is_empty())
    {
        return Err("reconcile the card payment before proceeding".into());
    }
    Ok(card)
}

fn gross_matches(
    receipt: &order::OrderResponse,
    card: &order::PaymentResponse,
    total: u64,
) -> bool {
    cents(receipt.total_paid_amount.as_ref()) == Some(total)
        && cents(card.paid_amount.as_ref()) == Some(total)
        && card
            .confirmed_amount
            .as_ref()
            .is_none_or(|a| a.to_minor_units(2) == Some(total))
}

// An accredited payment can have a failed refund attempt. Verify the gross
// payment here, and always check the refund history for the expected outcome.
fn gross_payment<'a>(
    receipt: &'a order::OrderResponse,
    reference: &str,
    expected_cents: u64,
) -> Result<&'a order::PaymentResponse> {
    let card = payment(receipt, reference, expected_cents)?;
    if receipt.status.as_deref() != Some("processed")
        || receipt.status_detail.as_deref() != Some("accredited")
        || card.status != receipt.status
        || card.status_detail != receipt.status_detail
        || !gross_matches(receipt, card, expected_cents)
        || card
            .refunded_amount
            .as_ref()
            .is_some_and(|a| a.to_minor_units(2) != Some(0))
    {
        return Err("expected the original gross payment to remain accredited".into());
    }
    Ok(card)
}

fn accredited_card<'a>(
    receipt: &'a order::OrderResponse,
    reference: &str,
    expected_cents: u64,
) -> Result<&'a order::PaymentResponse> {
    let card = gross_payment(receipt, reference, expected_cents)?;
    // An omitted refunded_amount is not proof of a zero balance. This is a
    // first attempt on a known sale. Even a failed or pending entry stops it.
    if receipt
        .transactions
        .as_ref()
        .and_then(|tx| tx.refunds.as_ref())
        .is_some_and(|v| !v.is_empty())
    {
        return Err("unexpected refund history before the first attempt".into());
    }
    Ok(card)
}

fn accredited<'a>(
    receipt: &'a order::OrderResponse,
    reference: &str,
    id: &Id,
) -> Result<&'a order::PaymentResponse> {
    let card = accredited_card(receipt, reference, REFUND_SALE_CENTS)?;
    if &receipt.id != id {
        return Err("expected the original order".into());
    }
    Ok(card)
}

fn card_terms(card: &order::PaymentResponse) -> Result<(&Id, u64)> {
    let method = card.payment_method.as_ref().ok_or("missing card method")?;
    let brand = method.id.as_ref().ok_or("missing card brand")?;
    let installments = method
        .installments
        .filter(|n| *n > 0)
        .ok_or("missing installment count")?;
    Ok((brand, installments))
}

// Capture and refund acknowledgments can omit the sale metadata and card method.
// Reject conflicts here. Only the GET below can confirm the complete sale.
fn acknowledged_payment<'a>(
    original: &order::OrderResponse,
    receipt: &'a order::OrderResponse,
    original_card: &order::PaymentResponse,
) -> Result<Option<&'a order::PaymentResponse>> {
    fn conflicts<T: PartialEq>(reported: Option<&T>, expected: Option<&T>) -> bool {
        reported.is_some() && reported != expected
    }
    let total = cents(original.total_amount.as_ref()).ok_or("missing original amount")?;
    if receipt.id != original.id
        || receipt.reports_live_mode()
        || conflicts(receipt.kind.as_ref(), original.kind.as_ref())
        || conflicts(
            receipt.external_reference.as_ref(),
            original.external_reference.as_ref(),
        )
        || conflicts(receipt.user_id.as_ref(), original.user_id.as_ref())
        || conflicts(application_id(receipt), application_id(original))
        || conflicts(receipt.currency.as_ref(), original.currency.as_ref())
        || conflicts(
            receipt.country_code.as_ref(),
            original.country_code.as_ref(),
        )
        || conflicts(
            receipt.processing_mode.as_ref(),
            original.processing_mode.as_ref(),
        )
        || conflicts(
            receipt.capture_mode.as_ref(),
            original.capture_mode.as_ref(),
        )
        || receipt
            .total_amount
            .as_ref()
            .is_some_and(|a| a.to_minor_units(2) != Some(total))
    {
        return Err("write acknowledgment conflicts with the original sale".into());
    }
    let Some(tx) = receipt.transactions.as_ref() else {
        return Ok(None);
    };
    if tx.cash_outs.as_ref().is_some_and(|v| !v.is_empty())
        || tx.chargebacks.as_ref().is_some_and(|v| !v.is_empty())
    {
        return Err("unexpected activity on the sale".into());
    }
    let Some(cards) = tx.payments.as_deref() else {
        return Ok(None);
    };
    let [card] = cards else {
        return Err("expected one payment in the acknowledgment".into());
    };
    let (brand, installments) = card_terms(original_card)?;
    if card.id != original_card.id
        || card.status != receipt.status
        || card.status_detail != receipt.status_detail
        || cents(card.amount.as_ref()) != Some(total)
        || card.payment_method.as_ref().is_some_and(|m| {
            m.kind.as_deref() != Some("credit_card")
                || conflicts(m.id.as_ref(), Some(brand))
                || m.installments.is_some_and(|n| n != installments)
        })
    {
        return Err("write acknowledgment conflicts with the payment".into());
    }
    Ok(Some(card))
}

fn check_capture(
    hold: &order::OrderResponse,
    receipt: &order::OrderResponse,
    original_card: &order::PaymentResponse,
) -> Result {
    let card = acknowledged_payment(hold, receipt, original_card)?;
    let paid = match (receipt.status.as_deref(), receipt.status_detail.as_deref()) {
        (Some("processed"), Some("accredited")) => {
            cents(hold.total_amount.as_ref()).ok_or("missing authorized amount")?
        }
        (Some("processing"), Some("in_process")) => 0,
        _ => return Err("unexpected capture state".into()),
    };
    let inconsistent_amount = [
        receipt.total_paid_amount.as_ref(),
        card.and_then(|p| p.paid_amount.as_ref()),
    ]
    .into_iter()
    .flatten()
    .any(|a| a.to_minor_units(2) != Some(paid));
    if inconsistent_amount
        || (paid > 0
            && card
                .and_then(|p| p.confirmed_amount.as_ref())
                .is_some_and(|a| a.to_minor_units(2) != Some(paid)))
        || card
            .and_then(|p| p.refunded_amount.as_ref())
            .is_some_and(|a| a.to_minor_units(2) != Some(0))
        || receipt
            .transactions
            .as_ref()
            .and_then(|tx| tx.refunds.as_ref())
            .is_some_and(|v| !v.is_empty())
    {
        return Err("unexpected capture amount or refund".into());
    }
    Ok(())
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
    let total = cents(original.total_amount.as_ref()).ok_or("missing original amount")?;
    let original_card = payment(original, reference, total)?;
    let transaction = original_card.id.as_ref().ok_or("missing transaction")?;
    let refund = |order: &order::OrderResponse| -> Result<Id> {
        let Some([refund]) = order
            .transactions
            .as_ref()
            .and_then(|tx| tx.refunds.as_deref())
        else {
            return Err("expected one refund".into());
        };
        let (status, detail) = if amount == total {
            ("refunded", "refunded")
        } else {
            ("processed", "partially_refunded")
        };
        if order.id != original.id
            || order.status.as_deref() != Some(status)
            || order.status_detail.as_deref() != Some(detail)
            || refund.transaction_id.as_deref() != Some(transaction.as_str())
            || refund.status.as_deref() != Some("processed")
            || cents(refund.amount.as_ref()) != Some(amount)
        {
            return Err("refund needs reconciliation".into());
        }
        refund
            .id
            .as_ref()
            .filter(|id| *id != transaction && *id != &order.id)
            .cloned()
            .ok_or_else(|| "missing or conflicting refund ID".into())
    };
    if acknowledged_payment(original, receipt, original_card)?
        .and_then(|card| card.refunded_amount.as_ref())
        .is_some_and(|a| a.to_minor_units(2) != Some(amount))
    {
        return Err("unexpected refund amount in acknowledgment".into());
    }
    let expected = refund(receipt)?;
    let current = client.order().get(&original.id).await?;
    let card = payment(&current, reference, total)?;
    if refund(&current)? != expected
        || !gross_matches(&current, card, total)
        || current.processing_mode != original.processing_mode
        || current.capture_mode != original.capture_mode
        || card.id.as_ref() != Some(transaction)
        || card_terms(card)? != card_terms(original_card)?
        || card.status != current.status
        || card.status_detail != current.status_detail
        || cents(card.refunded_amount.as_ref()) != Some(amount)
    {
        return Err("refund or payment changed on readback".into());
    }
    Ok(())
}

fn visa_order(reference: &str, amount: &str, token: &str) -> Result<order::Create> {
    let amount: Amount = amount.parse()?;
    Ok(order::Create {
        kind: Some("online".into()),
        external_reference: Some(reference.into()),
        total_amount: Some(amount.clone()),
        payer: Some(order::PayerRequest {
            email: Some("buyer@example.invalid".into()),
            ..Default::default()
        }),
        transactions: Some(order::TransactionsRequest {
            payments: Some(vec![order::PaymentRequest {
                amount: Some(amount),
                payment_method: Some(order::CreatePaymentMethodRequest {
                    id: Some("visa".parse()?),
                    kind: Some("credit_card".into()),
                    installments: Some(1),
                    token: Some(token.into()),
                    ..Default::default()
                }),
                ..Default::default()
            }]),
            ..Default::default()
        }),
        ..Default::default()
    })
}

// Reject conflicts on the search summary as well as the direct reads.
// Neither automatic sale has line items or adjustments.
fn automatic_terms(receipt: &order::OrderResponse) -> Result {
    if receipt.processing_mode.as_deref() != Some("automatic")
        || receipt.capture_mode.as_deref() != Some("automatic")
        || receipt.items.as_ref().is_some_and(|v| !v.is_empty())
        || receipt.splits.as_ref().is_some_and(|v| !v.is_empty())
        || receipt.taxes.as_ref().is_some_and(|v| !v.is_empty())
        || receipt
            .discounts
            .as_ref()
            .and_then(|d| d.payment_methods.as_ref())
            .is_some_and(|v| !v.is_empty())
        || [
            receipt.marketplace_fee.as_ref(),
            receipt.shipment.as_ref().and_then(|s| s.cost.as_ref()),
        ]
        .into_iter()
        .flatten()
        .any(|a| a.to_minor_units(2) != Some(0))
    {
        return Err("unexpected automatic order terms".into());
    }
    Ok(())
}

// Missing optional amounts cannot establish a zero refund balance or authorize fulfillment.
fn visa_id<'a>(receipt: &order::OrderResponse, card: &'a order::PaymentResponse) -> Result<&'a Id> {
    automatic_terms(receipt)?;
    let method = card.payment_method.as_ref().ok_or("missing Visa method")?;
    if method.id.as_ref().map(Id::as_str) != Some("visa")
        || method.installments != Some(1)
        || card.attempt_number.is_some_and(|n| n != 1)
        || card.attempts.as_ref().is_some_and(|v| !v.is_empty())
        || card.discounts.as_ref().is_some_and(|v| !v.is_empty())
        || [
            card.installment_amount.as_ref(),
            method.installment_amount.as_ref(),
        ]
        .into_iter()
        .flatten()
        .any(|a| a.to_minor_units(2) != Some(VISA_CENTS))
        || [
            card.refunded_amount.as_ref(),
            card.tip_amount.as_ref(),
            card.taxes_amount.as_ref(),
        ]
        .into_iter()
        .flatten()
        .any(|a| a.to_minor_units(2) != Some(0))
    {
        return Err("unexpected automatic Visa payment".into());
    }
    card.id
        .as_ref()
        .filter(|id| fixture_id(id, "PAY"))
        .ok_or_else(|| "unexpected Visa payment ID".into())
}

fn fixture_id(id: &Id, prefix: &str) -> bool {
    id.as_str().strip_prefix(prefix).is_some_and(|suffix| {
        !suffix.is_empty()
            && id.as_str().len() <= 64
            && suffix.bytes().all(|b| b.is_ascii_alphanumeric())
    })
}

fn automatic_visa(receipt: &order::OrderResponse) -> Result<&Id> {
    let card = accredited_card(receipt, "card-4", VISA_CENTS)?;
    visa_id(receipt, card)
}

fn automatic_draft(reference: &str, token: &str) -> Result<order::Create> {
    Ok(order::Create {
        processing_mode: Some("automatic".into()),
        capture_mode: Some("automatic".into()),
        ..visa_order(reference, "2501.00", token)?
    })
}

struct VisaSale {
    order: Id,
    payment: Id,
}

async fn automatic_processing(client: &Client) -> Result<VisaSale> {
    let orders = client.order();
    let draft = automatic_draft("card-4", "fixture-automatic")?;
    let created = orders.create(&draft, &"open-4".parse()?).await?;
    // Save the returned IDs with the original intent before checking the status.
    // If a real order is still pending, reconcile it by ID without another POST.
    let original_payment = automatic_visa(&created)?;
    let current = orders.get(&created.id).await?;
    if current.id != created.id || automatic_visa(&current)? != original_payment {
        return Err("automatic order or payment changed on readback".into());
    }
    Ok(VisaSale {
        order: current.id,
        payment: original_payment.clone(),
    })
}

// This fixture models one OTHE test. Neither that label nor HTTP 402 alone
// establishes the issuer detail or even whether an order was created.
fn failed_order(receipt: &order::OrderResponse) -> bool {
    receipt.status.as_deref() == Some("failed")
        && receipt.status_detail.as_deref() == Some("failed")
        && cents(receipt.total_paid_amount.as_ref()) == Some(0)
}

fn decline_candidate(page: &order::OrderSearchResponse) -> Result<Option<&Id>> {
    let paging = page.paging.as_ref().ok_or("missing search metadata")?;
    if paging.offset.as_deref() != Some("0") || paging.limit.as_deref() != Some("2") {
        return Err("unexpected search window".into());
    }
    match (
        page.data.as_deref(),
        paging.total.as_deref(),
        paging.total_pages.as_deref(),
    ) {
        (Some([]), Some("0"), Some("0")) => Ok(None),
        (Some([hit]), Some("1"), Some("1")) => {
            // This synthetic summary omits transactions. The first verified
            // direct read supplies the payment ID.
            check_sale(hit, DECLINE_REFERENCE, VISA_CENTS)?;
            automatic_terms(hit)?;
            if !fixture_id(&hit.id, "ORDTST") || !failed_order(hit) || hit.transactions.is_some() {
                return Err("unexpected decline candidate".into());
            }
            Ok(Some(&hit.id))
        }
        _ => Err("ambiguous or incomplete order search".into()),
    }
}

fn declined_visa<'a>(receipt: &'a order::OrderResponse, id: &Id) -> Result<&'a Id> {
    let card = payment(receipt, DECLINE_REFERENCE, VISA_CENTS)?;
    if &receipt.id != id
        || !failed_order(receipt)
        || card.status.as_deref() != Some("failed")
        || card.status_detail.as_deref() != Some("rejected_by_issuer")
        || [card.paid_amount.as_ref(), card.confirmed_amount.as_ref()]
            .into_iter()
            .flatten()
            .any(|a| a.to_minor_units(2) != Some(0))
        || receipt
            .transactions
            .as_ref()
            .and_then(|tx| tx.refunds.as_ref())
            .is_some_and(|v| !v.is_empty())
    {
        return Err("inconsistent Visa decline".into());
    }
    visa_id(receipt, card)
}

async fn automatic_decline(client: &Client) -> Result {
    let orders = client.order();
    let draft = automatic_draft(DECLINE_REFERENCE, "fixture-decline")?;
    match orders.create(&draft, &"open-5".parse()?).await {
        Err(
            error @ Error::Request {
                kind: Failure::Payment,
                status: Some(402),
                ..
            },
        ) if error.is_indeterminate() => {}
        Err(error) => return Err(error.into()),
        Ok(_) => return Err("expected an indeterminate HTTP 402".into()),
    }

    // No order ID is available from the error. Advance only the simulated
    // clock after an empty page. Never replay the POST.
    for end in ["2026-01-15T12:01:00Z", "2026-01-15T12:02:00Z"] {
        let page = orders
            .search(&order::Search {
                begin_date: Some("2026-01-15T12:00:00Z".into()),
                end_date: Some(end.into()),
                external_reference: Some(DECLINE_REFERENCE.into()),
                kind: Some("online".into()),
                page: Some(1),
                page_size: Some(2),
                ..Default::default()
            })
            .await?;
        let Some(id) = decline_candidate(&page)? else {
            continue;
        };
        let first = orders.get(id).await?;
        let original_payment = declined_visa(&first, id)?;
        // Save this verified pair with the intent. From now on read by ID only.
        let current = orders.get(id).await?;
        if declined_visa(&current, id)? != original_payment {
            return Err("declined payment changed on readback".into());
        }
        return Ok(());
    }
    Err("creation unresolved after both searches".into())
}

async fn manual_processing(client: &Client) -> Result {
    let orders = client.order();
    let draft = order::Create {
        processing_mode: Some("manual".into()),
        ..visa_order("card-1", "1200.00", "fixture-first")?
    };
    let opened = orders.create(&draft, &"open-1".parse()?).await?;
    let initial = payment(&opened, "card-1", REFUND_SALE_CENTS)?;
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
        || cents(changed.amount.as_ref()) != Some(REFUND_SALE_CENTS)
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
        || cents(new_card.amount.as_ref()) != Some(REFUND_SALE_CENTS)
        || method.id.as_ref().map(Id::as_str) != Some("master")
        || method.kind.as_deref() != Some("credit_card")
        || method.installments != Some(1)
    {
        return Err("replacement transaction unconfirmed".into());
    }
    let processed = orders.process(&opened.id, &"process-1".parse()?).await?;
    if accredited(&processed, "card-1", &opened.id)?.id.as_ref() != Some(new_id) {
        return Err("processed a different card".into());
    }
    let paid = orders.get(&opened.id).await?;
    if accredited(&paid, "card-1", &opened.id)?.id.as_ref() != Some(new_id) {
        return Err("card changed on readback".into());
    }

    // Separate decision by the simulated shop to return the entire purchase.
    let receipt = orders.refund_total(&paid.id, &"full-1".parse()?).await?;
    confirm_refund(client, &paid, &receipt, REFUND_SALE_CENTS).await
}

#[derive(PartialEq, Eq)]
enum RefundOutcome {
    Processed,
    Failed,
}

// The HTTP error alone cannot establish which attempt failed. Reconcile one
// linked entry against the original sale before recording a failed attempt.
fn check_failed_refund(
    original: &order::OrderResponse,
    current: &order::OrderResponse,
    amount: u64,
) -> Result {
    let reference = original
        .external_reference
        .as_deref()
        .ok_or("missing local sale")?;
    let total = cents(original.total_amount.as_ref()).ok_or("missing original amount")?;
    let original_card = accredited_card(original, reference, total)?;
    let transaction = original_card.id.as_ref().ok_or("missing transaction")?;
    let card = gross_payment(current, reference, total)?;
    let Some([attempt]) = current
        .transactions
        .as_ref()
        .and_then(|tx| tx.refunds.as_deref())
    else {
        return Err("expected one refund attempt".into());
    };
    if original.capture_mode.as_deref() == Some("automatic") {
        visa_id(current, card)?;
    }
    if current.id != original.id
        || current.processing_mode != original.processing_mode
        || current.capture_mode != original.capture_mode
        || card.id.as_ref() != Some(transaction)
        || card_terms(card)? != card_terms(original_card)?
        || attempt
            .id
            .as_ref()
            .is_none_or(|id| id == transaction || id == &current.id)
        || attempt.transaction_id.as_deref() != Some(transaction.as_str())
        || attempt.status.as_deref() != Some("failed")
        || cents(attempt.amount.as_ref()) != Some(amount)
    {
        return Err("refund outcome needs reconciliation".into());
    }
    Ok(())
}

struct PartialRefund {
    request: order::Refund,
    cents: u64,
}

impl PartialRefund {
    fn new(payment: &Id, value: &str, total: u64) -> Result<Self> {
        let amount: Amount = value.parse()?;
        let cents = amount
            .to_minor_units(2)
            .filter(|v| (1..total).contains(v))
            .ok_or("expected a partial refund")?;
        let request = order::Refund::online_partial(payment.clone(), amount)?;
        Ok(Self { request, cents })
    }
}

async fn capture_and_refund(
    client: &Client,
    sale: u64,
    total: u64,
    refund: &str,
) -> Result<RefundOutcome> {
    let orders = client.order();
    // Another order was processed automatically with capture_mode set to manual.
    let id = format!("ORD{sale}").parse()?;
    let reference = format!("card-{sale}");
    let hold = orders.get(&id).await?;
    let card = payment(&hold, &reference, total)?;
    // The fixture records both IDs at authorization. Never derive a provider
    // payment ID from an order ID in a real integration.
    let original_payment = format!("PAY{sale}").parse::<Id>()?;
    let partial = PartialRefund::new(&original_payment, refund, total)?;
    let terms = card_terms(card)?;
    // The meaning of confirmed_amount during a hold is unknown. Check it at accreditation.
    if hold.id != id
        || card.id.as_ref() != Some(&original_payment)
        || hold.processing_mode.as_deref() != Some("automatic")
        || hold.capture_mode.as_deref() != Some("manual")
        || hold.status.as_deref() != Some("action_required")
        || hold.status_detail.as_deref() != Some("waiting_capture")
        || card.status != hold.status
        || card.status_detail != hold.status_detail
        || cents(hold.total_paid_amount.as_ref()) != Some(0)
        || [card.paid_amount.as_ref(), card.refunded_amount.as_ref()]
            .into_iter()
            .flatten()
            .any(|a| a.to_minor_units(2) != Some(0))
        || hold
            .transactions
            .as_ref()
            .and_then(|tx| tx.refunds.as_ref())
            .is_some_and(|v| !v.is_empty())
    {
        return Err("expected a card awaiting capture".into());
    }
    // An HTTP 200 can mean processing. A 503 leaves the outcome uncertain.
    // Neither authorizes a refund. Read the original order without replaying capture.
    match orders
        .capture(&id, &format!("capture-{sale}").parse()?)
        .await
    {
        Ok(receipt) => check_capture(&hold, &receipt, card)?,
        Err(error) if error.is_indeterminate() => {}
        Err(error) => return Err(error.into()),
    }
    let paid = orders.get(&id).await?;
    let captured = accredited_card(&paid, &reference, total)?;
    if paid.id != id
        || captured.id.as_ref() != Some(&original_payment)
        || card_terms(captured)? != terms
        || paid.capture_mode != hold.capture_mode
        || paid.processing_mode != hold.processing_mode
    {
        return Err("capture readback differs from the hold".into());
    }
    request_partial(client, sale, &paid, partial).await
}

// Use the same refund request and reconciliation for either capture mode.
async fn request_partial(
    client: &Client,
    sale: u64,
    paid: &order::OrderResponse,
    refund: PartialRefund,
) -> Result<RefundOutcome> {
    let orders = client.order();
    match orders
        .refund(
            &paid.id,
            &refund.request,
            &format!("partial-{sale}").parse()?,
        )
        .await
    {
        Ok(receipt) => {
            confirm_refund(client, paid, &receipt, refund.cents).await?;
            Ok(RefundOutcome::Processed)
        }
        Err(Error::Request {
            kind: Failure::Validation,
            status: Some(422),
            ..
        }) => {
            // Never repeat the POST or subtract the requested amount on 422.
            let current = orders.get(&paid.id).await?;
            check_failed_refund(paid, &current, refund.cents)?;
            Ok(RefundOutcome::Failed)
        }
        Err(error) => Err(error.into()),
    }
}

// A separate shop decision on the earlier automatic Visa sale. Revalidate
// both IDs against the original intent before sending the refund request.
async fn automatic_refund_control(client: &Client, sale: &VisaSale) -> Result {
    let paid = client.order().get(&sale.order).await?;
    let payment = automatic_visa(&paid)?;
    if paid.id != sale.order || payment != &sale.payment {
        return Err("automatic sale changed before refund".into());
    }
    let partial = PartialRefund::new(payment, "501.00", VISA_CENTS)?;
    if request_partial(client, 4, &paid, partial).await? != RefundOutcome::Failed {
        return Err("expected a failed automatic sale refund".into());
    }
    Ok(())
}

async fn manual_capture(client: &Client, sale: u64) -> Result {
    if capture_and_refund(client, sale, REFUND_SALE_CENTS, "100.00").await?
        != RefundOutcome::Processed
    {
        return Err("expected a processed partial refund".into());
    }
    Ok(())
}

async fn failed_partial_refund(client: &Client) -> Result {
    if capture_and_refund(client, 7, VISA_CENTS, "501.00").await? != RefundOutcome::Failed {
        return Err("expected a failed partial refund".into());
    }
    Ok(())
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

// A second hold gets brief acknowledgments instead of a lost response.
// The payment method, seller and application are available on the GETs.
mod brief {
    use super::{Result, server::Step};
    use serde_json::{Value, json};

    pub fn capture(status: &str, detail: &str) -> Value {
        json!({
            "id":"ORD6","status":status,"status_detail":detail,
            "transactions":{"payments":[{
                "id":"PAY6","amount":"1200.00","status":status,"status_detail":detail
            }]}
        })
    }

    pub fn refund() -> Value {
        json!({
            "id":"ORD6","status":"processed","status_detail":"partially_refunded",
            "transactions":{"refunds":[{
                "id":"REF6","transaction_id":"PAY6","amount":"100.00","status":"processed"
            }]}
        })
    }

    pub fn order(status: &str, detail: &str, paid: &str, refunded: &str) -> Value {
        json!({
            "id":"ORD6","type":"online","external_reference":"card-6",
            "country_code":"ARG","currency":"ARS","user_id":"42","integration_data":{"application_id":"43"},
            "processing_mode":"automatic","capture_mode":"manual",
            "status":status,"status_detail":detail,"total_amount":"1200.00","total_paid_amount":paid,
            "transactions":{"payments":[{
                "id":"PAY6","amount":"1200.00","paid_amount":paid,"refunded_amount":refunded,
                "payment_method":{"id":"master","type":"credit_card","installments":1},
                "status":status,"status_detail":detail
            }]}
        })
    }

    pub fn steps(capture: Value, refund_receipt: Value) -> Result<Vec<Step>> {
        let hold = order("action_required", "waiting_capture", "0", "0");
        let paid = order("processed", "accredited", "1200.00", "0");
        let mut current = order("processed", "partially_refunded", "1200.00", "100.00");
        current["transactions"]["refunds"] = refund()["transactions"]["refunds"].take();
        Ok(vec![
            Step::get("/v1/orders/ORD6", hold),
            Step::post(
                "/v1/orders/ORD6/capture",
                &"capture-6".parse()?,
                Vec::new(),
                Some(capture),
            ),
            Step::get("/v1/orders/ORD6", paid),
            Step::json(
                "POST",
                "/v1/orders/ORD6/refund",
                Some(&"partial-6".parse()?),
                json!({"transactions":[{"id":"PAY6","amount":"100.00"}]}),
                refund_receipt,
            )
            .status(201),
            Step::get("/v1/orders/ORD6", current),
        ])
    }
}

// Synthetic Visa receipts with optional balances omitted. Only the order
// read after the 422 contains the failed refund attempt.
mod failed {
    use super::{Result, server::Step};
    use serde_json::{Value, json};

    fn order(status: &str, detail: &str, paid: &str) -> Value {
        json!({
            "id":"ORD7","type":"online","external_reference":"card-7",
            "country_code":"ARG","currency":"ARS","user_id":"42","integration_data":{"application_id":"43"},
            "processing_mode":"automatic","capture_mode":"manual",
            "status":status,"status_detail":detail,"total_amount":"2501.00","total_paid_amount":paid,
            "transactions":{"payments":[{
                "id":"PAY7","amount":"2501.00","status":status,"status_detail":detail,
                "payment_method":{"id":"visa","type":"credit_card","installments":1}
            }]}
        })
    }

    pub fn paid() -> Value {
        let mut receipt = order("processed", "accredited", "2501.00");
        receipt["transactions"]["payments"][0]["paid_amount"] = json!("2501");
        receipt
    }

    pub fn current() -> Value {
        let mut receipt = paid();
        receipt["transactions"]["refunds"] = json!([{
            "id":"REF7","transaction_id":"PAY7","amount":"501.00","status":"failed"
        }]);
        receipt
    }

    fn rejection(path: &str, key: &str, payment: &str) -> Result<Step> {
        Ok(Step::json(
            "POST",
            path,
            Some(&key.parse()?),
            json!({"transactions":[{"id":payment,"amount":"501.00"}]}),
            json!({"errors":[{
                "code":"unprocessable_entity","message":"Post processing rejected the operation."
            }]}),
        )
        .status(422))
    }

    pub fn automatic_current() -> Value {
        let mut receipt = super::fixture::automatic();
        receipt["transactions"]["refunds"] = json!([{
            "id":"REFTST4","transaction_id":"PAYTST4","amount":"501.00","status":"failed"
        }]);
        receipt
    }

    pub fn automatic_steps(current: Value) -> Result<Vec<Step>> {
        Ok(vec![
            Step::get("/v1/orders/ORDTST4", super::fixture::automatic()),
            rejection("/v1/orders/ORDTST4/refund", "partial-4", "PAYTST4")?,
            Step::get("/v1/orders/ORDTST4", current),
        ])
    }

    pub fn steps(current: Value) -> Result<Vec<Step>> {
        let hold = order("action_required", "waiting_capture", "0");
        let capture = json!({
            "id":"ORD7","status":"processed","status_detail":"accredited",
            "transactions":{"payments":[{
                "id":"PAY7","amount":"2501","status":"processed","status_detail":"accredited"
            }]}
        });
        Ok(vec![
            Step::get("/v1/orders/ORD7", hold),
            Step::post(
                "/v1/orders/ORD7/capture",
                &"capture-7".parse()?,
                Vec::new(),
                Some(capture),
            ),
            Step::get("/v1/orders/ORD7", paid()),
            rejection("/v1/orders/ORD7/refund", "partial-7", "PAY7")?,
            Step::get("/v1/orders/ORD7", current),
        ])
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result {
    let mut steps = fixture::steps()?;
    steps.extend(brief::steps(
        brief::capture("processing", "in_process"),
        brief::refund(),
    )?);
    steps.extend(failed::steps(failed::current())?);
    steps.extend(failed::automatic_steps(failed::automatic_current())?);
    let (client, server) = server::simulate(steps).await?;
    let visa = automatic_processing(&client).await?;
    automatic_decline(&client).await?;
    manual_processing(&client).await?;
    manual_capture(&client, 2).await?;
    one_participant(&client).await?;
    manual_capture(&client, 6).await?;
    failed_partial_refund(&client).await?;
    automatic_refund_control(&client, &visa).await?;
    server.await??;
    println!(
        "Verified local card processing, decline and capture recovery, three refund scopes and HTTP 422 after manual and automatic capture."
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn seven_sales_follow_the_script() -> Result {
        main()
    }

    async fn rejected<T>(
        run: impl AsyncFn(&Client) -> Result<T>,
        steps: Vec<server::Step>,
    ) -> Result {
        let (client, server) = server::simulate(steps).await?;
        let result = run(&client).await;
        server.await??;
        // An extra GET after a rejected POST would hit a closed listener.
        // Transport and decoding failures cannot count as validation.
        match result {
            Err(error) if error.is::<cobrizo::Error>() => Err(error),
            Err(_) => Ok(()),
            Ok(_) => Err("accepted a conflicting receipt".into()),
        }
    }

    async fn brief_sale(client: &Client) -> Result {
        manual_capture(client, 6).await
    }

    #[tokio::test]
    async fn refund_422_requires_a_single_linked_failure_and_the_full_gross_payment() -> Result {
        let (client, server) = server::simulate(failed::steps(failed::current())?).await?;
        let outcome = capture_and_refund(&client, 7, VISA_CENTS, "501.00").await?;
        server.await??;
        assert!(outcome == RefundOutcome::Failed);

        let pay = "/transactions/payments/0";
        let attempt = "/transactions/refunds/0";
        let duplicate = &failed::current()["transactions"]["refunds"][0];
        for (path, field, value) in [
            ("", "id", json!("ORD8")),
            ("", "status_detail", json!("partially_refunded")),
            ("", "total_paid_amount", json!("2000")),
            ("", "external_reference", json!("another-sale")),
            ("", "capture_mode", json!("automatic")),
            (pay, "id", json!("PAY8")),
            (pay, "live_mode", json!(true)),
            (pay, "paid_amount", json!("2000")),
            (pay, "refunded_amount", json!("501")),
            (pay, "confirmed_amount", json!("2500.99")),
            ("/transactions", "refunds", json!([])),
            ("/transactions", "refunds", json!([duplicate, duplicate])),
            (attempt, "id", json!(null)),
            (attempt, "id", json!("PAY7")),
            (attempt, "id", json!("ORD7")),
            (attempt, "status", json!("processed")),
            (attempt, "status", json!("processing")),
            (attempt, "transaction_id", json!("PAY8")),
            (attempt, "amount", json!("500.99")),
        ] {
            let mut current = failed::current();
            current.pointer_mut(path).ok_or("missing refund field")?[field] = value;
            rejected(failed_partial_refund, failed::steps(current)?).await?;
        }
        Ok(())
    }

    async fn automatic_sale_and_refund(client: &Client) -> Result {
        let visa = automatic_processing(client).await?;
        automatic_refund_control(client, &visa).await
    }

    fn created_sale(paid: serde_json::Value) -> Result<Vec<server::Step>> {
        Ok(vec![
            fixture::automatic_post(paid.clone())?,
            server::Step::get("/v1/orders/ORDTST4", paid),
        ])
    }

    #[tokio::test]
    async fn a_different_payment_at_creation_blocks_the_later_refund() -> Result {
        let mut original = fixture::automatic();
        original["transactions"]["payments"][0]["id"] = json!("PAYTST9");
        let mut steps = created_sale(original)?;
        steps.push(server::Step::get(
            "/v1/orders/ORDTST4",
            fixture::automatic(),
        ));
        rejected(automatic_sale_and_refund, steps).await
    }

    #[tokio::test]
    async fn automatic_refund_checks_the_stored_payment_before_and_after_the_422() -> Result {
        for (path, value) in [
            ("/capture_mode", json!("manual")),
            ("/id", json!("ORDTST5")),
            ("/transactions/payments/0/id", json!("PAYTST5")),
            ("/transactions/payments/0/attempt_number", json!(2)),
            ("/transactions/payments/0/paid_amount", json!("2000.00")),
        ] {
            let mut before = fixture::automatic();
            *before.pointer_mut(path).ok_or("missing payment field")? = value.clone();
            let mut steps = created_sale(fixture::automatic())?;
            steps.push(server::Step::get("/v1/orders/ORDTST4", before));
            rejected(automatic_sale_and_refund, steps).await?;

            let mut after = failed::automatic_current();
            *after.pointer_mut(path).ok_or("missing payment field")? = value;
            let mut steps = created_sale(fixture::automatic())?;
            steps.extend(failed::automatic_steps(after)?);
            rejected(automatic_sale_and_refund, steps).await?;
        }
        Ok(())
    }

    #[tokio::test]
    async fn available_refund_evidence_blocks_a_second_attempt() -> Result {
        let mut refunded = failed::paid();
        refunded["transactions"]["payments"][0]["refunded_amount"] = json!("0.01");
        for prior in [refunded, failed::current()] {
            let mut steps = failed::steps(failed::current())?;
            steps[2] = server::Step::get("/v1/orders/ORD7", prior);
            steps.truncate(3);
            rejected(failed_partial_refund, steps).await?;
        }
        Ok(())
    }

    #[tokio::test]
    async fn another_payment_cannot_authorize_capture() -> Result {
        for id in ["PAY7", "ORD6"] {
            let mut hold = brief::order("action_required", "waiting_capture", "0", "0");
            hold["transactions"]["payments"][0]["id"] = json!(id);
            rejected(brief_sale, vec![server::Step::get("/v1/orders/ORD6", hold)]).await?;
        }
        Ok(())
    }

    #[tokio::test]
    async fn refund_readback_requires_consistent_gross_amounts() -> Result {
        for (path, field) in [
            ("", "total_paid_amount"),
            ("/transactions/payments/0", "paid_amount"),
            ("/transactions/payments/0", "confirmed_amount"),
        ] {
            let mut current = brief::order("processed", "partially_refunded", "1200.00", "100.00");
            current["transactions"]["refunds"] = brief::refund()["transactions"]["refunds"].take();
            current.pointer_mut(path).ok_or("missing receipt")?[field] = json!("1199.99");
            let mut steps =
                brief::steps(brief::capture("processing", "in_process"), brief::refund())?;
            steps[4] = server::Step::get("/v1/orders/ORD6", current);
            rejected(brief_sale, steps).await?;
        }
        Ok(())
    }

    #[tokio::test]
    async fn payment_or_refund_activity_blocks_capture() -> Result {
        let mut paid = brief::order("action_required", "waiting_capture", "0", "0");
        paid["transactions"]["payments"][0]["paid_amount"] = json!("0.01");
        let mut pending = brief::order("action_required", "waiting_capture", "0", "0");
        pending["transactions"]["refunds"] = json!([{"status":"processing"}]);
        let refunded = brief::order("action_required", "waiting_capture", "0", "0.01");
        for hold in [refunded, paid, pending] {
            rejected(brief_sale, vec![server::Step::get("/v1/orders/ORD6", hold)]).await?;
        }
        Ok(())
    }

    #[tokio::test]
    async fn changed_card_terms_or_confirmed_amount_block_refund() -> Result {
        for (path, field, value) in [
            ("", "confirmed_amount", json!("1199.99")),
            ("/payment_method", "id", json!("visa")),
            ("/payment_method", "installments", json!(2)),
            ("/payment_method", "id", json!(null)),
            ("/payment_method", "installments", json!(null)),
        ] {
            let mut receipt = brief::order("processed", "accredited", "1200.00", "0");
            receipt["transactions"]["payments"][0]
                .pointer_mut(path)
                .ok_or("missing card field")?[field] = value;
            let mut steps =
                brief::steps(brief::capture("processing", "in_process"), brief::refund())?;
            steps[2] = server::Step::get("/v1/orders/ORD6", receipt);
            steps.truncate(3);
            rejected(brief_sale, steps).await?;
        }
        Ok(())
    }

    #[tokio::test]
    async fn brief_accreditation_and_refund_both_require_readback() -> Result {
        let capture = brief::capture("processed", "accredited");
        let mut steps = brief::steps(capture.clone(), brief::refund())?;
        let mut paid = brief::order("processed", "accredited", "1200.00", "0");
        paid["transactions"]["payments"][0]["confirmed_amount"] = json!("1200.00");
        steps[2] = server::Step::get("/v1/orders/ORD6", paid);
        let (client, server) = server::simulate(steps).await?;
        brief_sale(&client).await?;
        server.await??;

        // A brief response is insufficient as the result of a direct read.
        for (index, response) in [(2, capture.clone()), (4, brief::refund())] {
            let mut steps = brief::steps(capture.clone(), brief::refund())?;
            steps[index] = server::Step::get("/v1/orders/ORD6", response);
            steps.truncate(index + 1);
            rejected(brief_sale, steps).await?;
        }
        Ok(())
    }

    #[tokio::test]
    async fn conflicting_capture_acknowledgments_stop_before_refund() -> Result {
        let pay = "/transactions/payments/0";
        for (path, field, value) in [
            ("", "id", json!("ORD7")),
            ("", "user_id", json!("49")),
            ("", "integration_data", json!({"application_id":"49"})),
            ("", "external_reference", json!("other")),
            ("", "total_amount", json!("1199.99")),
            ("", "status_detail", json!("accredited")),
            (pay, "live_mode", json!(true)),
            (pay, "id", json!("PAY7")),
            (pay, "status", json!("processed")),
            (pay, "amount", json!("1200.01")),
            (pay, "refunded_amount", json!("0.01")),
            (
                pay,
                "payment_method",
                json!({"type":"credit_card","id":"visa","installments":1}),
            ),
            (
                pay,
                "payment_method",
                json!({"type":"credit_card","id":"master","installments":2}),
            ),
            ("/transactions", "refunds", json!([{"status":"processing"}])),
        ] {
            let mut capture = brief::capture("processing", "in_process");
            capture.pointer_mut(path).ok_or("missing capture field")?[field] = value;
            let mut steps = brief::steps(capture, brief::refund())?;
            steps.truncate(2);
            rejected(brief_sale, steps).await?;
        }
        Ok(())
    }

    #[tokio::test]
    async fn invalid_partial_scale_stops_before_manual_capture() -> Result {
        let mut steps = failed::steps(failed::current())?;
        steps.truncate(1);
        let (client, server) = server::simulate(steps).await?;
        let result = capture_and_refund(&client, 7, VISA_CENTS, "501.0").await;
        server.await??;
        assert!(matches!(
            result
                .err()
                .ok_or("accepted bad scale")?
                .downcast_ref::<Error>(),
            Some(Error::InvalidInput(_))
        ));
        Ok(())
    }

    #[tokio::test]
    async fn pending_readback_cannot_authorize_a_refund() -> Result {
        let mut steps = brief::steps(brief::capture("processing", "in_process"), brief::refund())?;
        steps[2] = server::Step::get(
            "/v1/orders/ORD6",
            brief::order("processing", "in_process", "0", "0"),
        );
        steps.truncate(3);
        rejected(brief_sale, steps).await
    }

    #[tokio::test]
    async fn brief_refund_must_match_the_payment_and_readback() -> Result {
        let refund = "/transactions/refunds/0";
        for (path, field, value) in [
            ("", "live_mode", json!(true)),
            ("", "id", json!("ORD7")),
            ("", "status_detail", json!("refunded")),
            (refund, "transaction_id", json!("PAY7")),
            (refund, "amount", json!("100.01")),
            (refund, "status", json!("processing")),
            (refund, "id", json!(null)),
            (refund, "id", json!("PAY6")),
            (refund, "id", json!("ORD6")),
        ] {
            let mut receipt = brief::refund();
            receipt.pointer_mut(path).ok_or("missing refund field")?[field] = value;
            let mut steps = brief::steps(brief::capture("processing", "in_process"), receipt)?;
            steps.truncate(4);
            rejected(brief_sale, steps).await?;
        }
        // A different, well-formed refund ID conflicts only after the GET.
        let mut changed = brief::refund();
        changed["transactions"]["refunds"][0]["id"] = json!("REF7");
        let steps = brief::steps(brief::capture("processing", "in_process"), changed)?;
        rejected(brief_sale, steps).await
    }

    #[tokio::test]
    async fn automatic_readback_requires_the_original_order_and_payment() -> Result {
        for (path, value) in [
            ("/id", "ORDTST5"),
            ("/transactions/payments/0/id", "PAYTST5"),
            ("/transactions/payments/0/paid_amount", "2500.99"),
            ("/total_paid_amount", "2501.01"),
        ] {
            let mut current = fixture::automatic();
            *current.pointer_mut(path).ok_or("missing fixture field")? = json!(value);
            rejected(
                automatic_processing,
                vec![
                    fixture::automatic_post(fixture::automatic())?,
                    server::Step::get("/v1/orders/ORDTST4", current),
                ],
            )
            .await?;
        }
        Ok(())
    }

    #[tokio::test]
    async fn live_signals_or_reversals_stop_the_sale_at_either_step() -> Result {
        for (path, field, value) in [
            ("", "live_mode", json!(true)),
            ("/transactions/payments/0", "live_mode", json!(true)),
            ("/transactions/payments/0", "refunded_amount", json!("0.01")),
            ("/transactions", "refunds", json!([{"status":"processing"}])),
        ] {
            let mut changed = fixture::automatic();
            changed.pointer_mut(path).ok_or("missing fixture field")?[field] = value;
            rejected(
                automatic_processing,
                vec![fixture::automatic_post(changed.clone())?],
            )
            .await?;
            rejected(
                automatic_processing,
                vec![
                    fixture::automatic_post(fixture::automatic())?,
                    server::Step::get("/v1/orders/ORDTST4", changed),
                ],
            )
            .await?;
        }
        Ok(())
    }

    #[test]
    fn ambiguous_or_conflicting_search_cannot_select_an_order() -> Result {
        let hit = &fixture::found()["data"][0];
        for (path, field, value) in [
            ("", "data", json!([hit, hit])),
            ("", "data", json!(null)),
            ("/paging", "total", json!("2")),
            ("/paging", "limit", json!("1")),
            ("/data/0", "live_mode", json!(true)),
            ("/data/0", "capture_mode", json!("manual")),
            ("/data/0", "marketplace_fee", json!("0.01")),
            ("/data/0", "external_reference", json!("other")),
        ] {
            let mut page = fixture::found();
            page.pointer_mut(path).ok_or("missing search field")?[field] = value;
            assert!(
                decline_candidate(&serde_json::from_value(page)?).is_err(),
                "{path}/{field}"
            );
        }
        Ok(())
    }

    #[tokio::test]
    async fn decline_must_match_the_verified_pair_and_outcome() -> Result {
        let pay = "/transactions/payments/0";
        for (path, field, value) in [
            ("", "id", json!("ORDTST6")),
            (pay, "id", json!("PAYTST6")),
            ("", "status_detail", json!("pending")),
            (pay, "status_detail", json!("high_risk")),
            ("", "total_amount", json!("2501.01")),
            ("", "total_paid_amount", json!(null)),
            (pay, "paid_amount", json!("0.01")),
            (pay, "confirmed_amount", json!("0.01")),
            (pay, "live_mode", json!(true)),
            ("/transactions", "refunds", json!([{"status":"processing"}])),
        ] {
            let mut changed = fixture::declined();
            changed.pointer_mut(path).ok_or("missing receipt field")?[field] = value;
            rejected(automatic_decline, fixture::decline_steps(changed)?).await?;
        }
        Ok(())
    }
}
