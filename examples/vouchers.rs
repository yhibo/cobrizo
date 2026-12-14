//! Rapipago and Pago Fácil through Orders, entirely on loopback.
//! The order, payment and voucher must all belong to the same unpaid sale.
//! No URL is opened or printed. The shop checks eligibility again before display.
//! Loopback provides isolation. Missing mode fields cannot establish test mode.
#[path = "support/online/vouchers.rs"]
mod fixture;
#[path = "support/server.rs"]
pub mod server;

use cobrizo::{Amount, Id, order};

type Result<T = ()> = std::result::Result<T, Box<dyn std::error::Error>>;

fn draft(network: &str, reference: &str) -> Result<order::Create> {
    let amount: Amount = "500.00".parse()?;
    let ticket = order::PaymentRequest {
        amount: Some(amount.clone()),
        expiration_time: Some("P3D".into()),
        payment_method: Some(order::CreatePaymentMethodRequest {
            id: Some(network.parse()?),
            kind: Some("ticket".into()),
            ..Default::default()
        }),
        ..Default::default()
    };
    Ok(order::Create {
        kind: Some("online".into()),
        processing_mode: Some("automatic".into()),
        external_reference: Some(reference.into()),
        total_amount: Some(amount),
        config: Some(order::CreateOrderConfig {
            location: Some(order::CreateOrderConfigLocation {
                state_id: Some("AR-B".into()),
            }),
            ..Default::default()
        }),
        payer: Some(order::PayerRequest {
            email: Some("buyer@example.invalid".into()),
            first_name: Some("Test".into()),
            last_name: Some("Fixture".into()),
            identification: Some(order::Identification {
                kind: Some("DNI".into()),
                number: Some("00000000".into()),
            }),
            ..Default::default()
        }),
        transactions: Some(order::TransactionsRequest {
            payments: Some(vec![ticket]),
            ..Default::default()
        }),
        ..Default::default()
    })
}

fn cents(amount: Option<&Amount>) -> Option<u64> {
    amount?.to_minor_units(2)
}

fn check_sale<'a>(
    receipt: &'a order::OrderResponse,
    request: &order::Create,
    network: &str,
) -> Result<&'a order::PaymentResponse> {
    let tx = receipt
        .transactions
        .as_ref()
        .ok_or("missing transactions")?;
    let Some([payment]) = tx.payments.as_deref() else {
        return Err("expected exactly one voucher payment".into());
    };
    let method = payment.payment_method.as_ref().ok_or("missing method")?;
    if receipt.reports_live_mode()
        || receipt.kind != request.kind
        || receipt.processing_mode != request.processing_mode
        || receipt.external_reference != request.external_reference
        || receipt.user_id.as_ref().map(Id::as_str) != Some("42")
        || receipt
            .integration_data
            .as_ref()
            .and_then(|d| d.application_id.as_ref())
            .map(Id::as_str)
            != Some("43")
        || receipt.country_code.as_deref() != Some("ARG")
        || receipt.currency.as_ref().map(|c| c.as_str()) != Some("ARS")
        || cents(receipt.total_amount.as_ref()) != Some(50_000)
        || cents(payment.amount.as_ref()) != Some(50_000)
        || cents(receipt.total_paid_amount.as_ref()) != Some(0)
        || [
            payment.paid_amount.as_ref(),
            payment.confirmed_amount.as_ref(),
            payment.refunded_amount.as_ref(),
        ]
        .into_iter()
        .flatten()
        .any(|v| v.to_minor_units(2) != Some(0))
        || tx.refunds.as_ref().is_some_and(|v| !v.is_empty())
        || tx.chargebacks.as_ref().is_some_and(|v| !v.is_empty())
        || tx.cash_outs.as_ref().is_some_and(|v| !v.is_empty())
        || receipt.splits.as_ref().is_some_and(|v| !v.is_empty())
        || payment.id.is_none()
        || method.id.as_ref().map(Id::as_str) != Some(network)
        || method.kind.as_deref() != Some("ticket")
    {
        return Err("reconcile the voucher before proceeding".into());
    }
    Ok(payment)
}

// The simulator supplies only this inert URL. Retained instructions after
// cancellation must never be offered, even when both fields remain populated.
fn can_display(receipt: &order::OrderResponse, payment: &order::PaymentResponse) -> bool {
    let waiting = |status: Option<&str>, detail: Option<&str>| {
        status == Some("action_required") && detail == Some("waiting_payment")
    };
    waiting(receipt.status.as_deref(), receipt.status_detail.as_deref())
        && waiting(payment.status.as_deref(), payment.status_detail.as_deref())
        && payment.payment_method.as_ref().is_some_and(|method| {
            method.ticket_url.as_deref() == Some("https://ticket.example.invalid/instructions")
                && method
                    .barcode_content
                    .as_ref()
                    .is_some_and(|code| !code.trim().is_empty())
        })
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result {
    // Fixed keys are for this simulation. Persist a unique key per intent.
    for (network, reference, key) in [
        ("rapipago", "ticket-1", "local-ticket-1"),
        ("pagofacil", "ticket-2", "local-ticket-2"),
    ] {
        let request = draft(network, reference)?;
        let key = key.parse()?;
        let (client, server) = server::simulate(fixture::steps(network, reference, &key)?).await?;
        let orders = client.order();
        let opened = orders.create(&request, &key).await?;
        let original = check_sale(&opened, &request, network)?;
        if network == "rapipago"
            && (opened.status.as_deref() != Some("processing") || can_display(&opened, original))
        {
            return Err("expected a processing Rapipago voucher".into());
        }
        if network == "pagofacil" && !can_display(&opened, original) {
            return Err("expected immediate Pago Fácil instructions".into());
        }

        // Simulate a later read after a notification, without creating a new ticket.
        let current = orders.get(&opened.id).await?;
        let payment = check_sale(&current, &request, network)?;
        if current.id != opened.id || payment.id != original.id || !can_display(&current, payment) {
            return Err("ticket unavailable or sale changed".into());
        }
        if network == "pagofacil" {
            let check_cancellation = |receipt: &order::OrderResponse| -> Result {
                let leg = check_sale(receipt, &request, network)?;
                if receipt.id != opened.id
                    || leg.id != original.id
                    || receipt.status.as_deref() != Some("canceled")
                    || receipt.status_detail.as_deref() != Some("canceled")
                    || leg.status.as_deref() != Some("canceled")
                    || leg.status_detail.as_deref() != Some("canceled_transaction")
                    || can_display(receipt, leg)
                {
                    return Err("unconfirmed voucher cancellation".into());
                }
                Ok(())
            };
            let canceled = orders
                .cancel(&opened.id, &"local-cancel-2".parse()?)
                .await?;
            check_cancellation(&canceled)?;
            let after = orders.get(&opened.id).await?;
            check_cancellation(&after)?;
        }
        server.await??;
    }
    println!("Local Rapipago voucher ready and unpaid. Canceled Pago Fácil voucher withheld.");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn confirmed_funds_block_a_waiting_voucher_even_with_zero_paid() -> Result {
        let request = draft("rapipago", "ticket-1")?;
        let key = "local-ticket-1".parse()?;
        let (client, server) =
            server::simulate(fixture::steps("rapipago", "ticket-1", &key)?).await?;
        let opened = client.order().create(&request, &key).await?;
        let mut current = client.order().get(&opened.id).await?;
        server.await??;
        let payment = check_sale(&current, &request, "rapipago")?;
        assert!(can_display(&current, payment));
        for (amount, allowed) in [("0.00", true), ("0.01", false), ("0.001", false)] {
            let Some([leg]) = current
                .transactions
                .as_mut()
                .and_then(|tx| tx.payments.as_deref_mut())
            else {
                return Err("missing fixture payment".into());
            };
            leg.confirmed_amount = Some(amount.parse()?);
            assert_eq!(check_sale(&current, &request, "rapipago").is_ok(), allowed);
        }
        Ok(())
    }
}
