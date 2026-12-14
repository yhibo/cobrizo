//! Refund a single full-price QR payment on loopback, then reconcile by refund ID.
pub mod support;

use cobrizo::{
    Id, IdempotencyKey,
    qr::{Order, Qr, Refund, RefundRecord},
};
use serde_json::{Value, json};
use support::{Result, SALE, Sale, Step, accredited, cents, paid_fixture, simulate};

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    // Stand-in for a durable record. Persist it before dispatch and serialize
    // writes to this payment. The fixed key belongs only to this local fixture.
    let intent = FullRefund::sample()?;
    let (client, server) = simulate(vec![
        Step::get(PATH, paid_fixture()),
        Step::post(
            "/v1/orders/ORD1/refund",
            &intent.key,
            Vec::new(),
            Some(receipt()),
        )
        .status(201),
        Step::get(PATH, processing()),
        Step::get(PATH, settled()),
    ])
    .await?;

    let qr = client.qr();
    let accepted = intent.request_once(qr).await?;
    // Persist the accepted refund ID with the original intent. This example
    // keeps both in memory. A restarted worker resumes with GET only.
    if accepted.confirmed(qr).await? {
        return Err("processing is not a final refund".into());
    }
    // A later check sees the same refund after the payment balance catches up.
    let confirmed = accepted.confirmed(qr).await?;
    server.await??;
    if !confirmed {
        return Err("full refund unresolved, retain the receipt for review".into());
    }
    println!("Verified the simulated ARS 49.98 refund by ID after one bodyless POST.");
    Ok(())
}

struct FullRefund {
    order_id: Id,
    payment_id: Id,
    key: IdempotencyKey,
}

struct Accepted {
    intent: FullRefund,
    refund_id: Id,
}

impl FullRefund {
    fn sample() -> Result<Self> {
        Ok(Self {
            order_id: "ORD1".parse()?,
            payment_id: "PAY1".parse()?,
            key: "local-qr-full-refund".parse()?,
        })
    }

    async fn request_once(self, qr: Qr<'_>) -> Result<Accepted> {
        let before = qr.get(&self.order_id).await?;
        if !accredited(&before, &self.order_id, &self.payment_id) {
            return Err("expected one accredited payment with no prior refunds".into());
        }

        // A lost or unattributed reply leaves the original write unresolved.
        // Never guess a refund ID from the amount or send a replacement POST.
        let ack = qr.refund(&self.order_id, &Refund::Full, &self.key).await?;
        self.accept(&ack)
    }

    fn record<'a>(&self, order: &'a Order) -> Result<&'a RefundRecord> {
        let [refund] = order.transactions.refunds.as_slice() else {
            return Err("expected exactly one refund".into());
        };
        if order.reports_live_mode()
            || order.id != self.order_id
            || refund.id == self.order_id
            || refund.id == self.payment_id
            || refund.transaction_id != self.payment_id
            || cents(&refund.amount) != Some(SALE.total_cents)
        {
            return Err("unexpected order, payment or refund amount".into());
        }
        Ok(refund)
    }

    fn accept(self, ack: &Order) -> Result<Accepted> {
        // Acknowledgements can omit payments. Even a refunded order can carry
        // a refund that is still processing.
        let refund = self.record(ack)?;
        if ack.status != "refunded"
            || ack.status_detail.as_deref() != Some("refunded")
            || !matches!(refund.status.as_str(), "processing" | "processed")
        {
            return Err("unexpected refund acknowledgement".into());
        }
        Ok(Accepted {
            intent: self,
            refund_id: refund.id.clone(),
        })
    }
}

impl Accepted {
    async fn confirmed(&self, qr: Qr<'_>) -> Result<bool> {
        let order = qr.get(&self.intent.order_id).await?;
        self.check(&SALE, &order)
    }

    fn check(&self, sale: &Sale<'_>, order: &Order) -> Result<bool> {
        let refund = self.intent.record(order)?;
        let payment = sale
            .payment(order, &self.intent.order_id, &self.intent.payment_id)
            .ok_or("changed sale or payment during reconciliation")?;
        let total = Some(sale.total_cents);
        if refund.id != self.refund_id
            || order.total_paid_amount.as_ref().and_then(cents) != total
            || payment.paid_amount.as_ref().and_then(cents) != total
        {
            return Err("refund ID or original paid amount changed".into());
        }
        if refund.status == "processing" {
            // An omitted cumulative amount is unknown. Keep the receipt pending.
            return Ok(false);
        }
        Ok(refund.status == "processed"
            && order.status == "refunded"
            && order.status_detail.as_deref() == Some("refunded")
            && payment.status == "refunded"
            && payment.status_detail.as_deref() == Some("refunded")
            && payment.refunded_amount.as_ref().and_then(cents) == total)
    }
}

const PATH: &str = "/v1/orders/ORD1";

fn record(state: &str) -> Value {
    json!({"id":"REF1","transaction_id":"PAY1","amount":"49.98","status":state})
}

fn receipt() -> Value {
    json!({
        "id":"ORD1","status":"refunded","status_detail":"refunded",
        "transactions":{"refunds":[record("processing")]}
    })
}

fn processing() -> Value {
    let mut order = paid_fixture();
    order["transactions"]["refunds"] = json!([record("processing")]);
    if let Some(Value::Object(payment)) = order.pointer_mut("/transactions/payments/0") {
        payment.remove("refunded_amount");
    }
    order
}

fn settled() -> Value {
    let mut order = paid_fixture();
    order["status"] = json!("refunded");
    order["status_detail"] = json!("refunded");
    order["transactions"]["refunds"] = json!([record("processed")]);
    let payment = &mut order["transactions"]["payments"][0];
    payment["status"] = json!("refunded");
    payment["status_detail"] = json!("refunded");
    payment["refunded_amount"] = json!("49.98");
    order
}

#[cfg(test)]
mod tests {
    use super::{
        FullRefund, PATH, Result, SALE, Step, paid_fixture, processing, receipt, settled, simulate,
    };
    use crate::support::order_fixture;
    use serde_json::{from_value, json};

    #[tokio::test]
    async fn a_prior_refund_or_unpaid_order_blocks_the_post() -> Result<()> {
        let mut partial = paid_fixture();
        partial["transactions"]["payments"][0]["refunded_amount"] = json!("0.01");
        for before in [order_fixture(), partial, processing()] {
            let (client, server) = simulate(vec![Step::get(PATH, before)]).await?;
            let Err(error) = FullRefund::sample()?.request_once(client.qr()).await else {
                return Err("unexpected refund request".into());
            };
            server.await??;
            assert_eq!(
                error.to_string(),
                "expected one accredited payment with no prior refunds"
            );
        }
        Ok(())
    }

    #[test]
    fn reject_unattributed_acknowledgements() -> Result<()> {
        for (path, value) in [
            ("/id", json!("ORD2")),
            ("/transactions/refunds/0/id", json!("ORD1")),
            ("/transactions/refunds/0/id", json!("PAY1")),
            ("/transactions/refunds/0/transaction_id", json!("PAY2")),
            ("/transactions/refunds/0/amount", json!("49.97")),
            ("/transactions/refunds/0/status", json!("failed")),
        ] {
            let mut ack = receipt();
            *ack.pointer_mut(path).ok_or("missing fixture field")? = value;
            assert!(
                FullRefund::sample()?.accept(&from_value(ack)?).is_err(),
                "{path}"
            );
        }
        Ok(())
    }

    #[test]
    fn require_the_exact_refund_and_a_consistent_final_balance() -> Result<()> {
        let accepted = FullRefund::sample()?.accept(&from_value(receipt())?)?;
        assert!(!accepted.check(&SALE, &from_value(processing())?)?);
        assert!(accepted.check(&SALE, &from_value(settled())?)?);
        for (path, value) in [
            ("/user_id", json!("other")),
            ("/status", json!("processed")),
            ("/status_detail", json!("partially_refunded")),
            ("/total_paid_amount", json!("49.99")),
            ("/transactions/payments/0/live_mode", json!(true)),
            ("/transactions/payments/0/status", json!("processed")),
            (
                "/transactions/payments/0/status_detail",
                json!("accredited"),
            ),
            ("/transactions/payments/0/paid_amount", json!("49.97")),
            ("/transactions/payments/0/refunded_amount", json!(null)),
            ("/transactions/payments/0/refunded_amount", json!("49.97")),
            ("/transactions/refunds/0/id", json!("REF2")),
            ("/transactions/refunds/0/status", json!("processing")),
            ("/transactions/refunds/0/transaction_id", json!("PAY2")),
            ("/transactions/refunds/0/amount", json!("49.981")),
        ] {
            let mut order = settled();
            *order.pointer_mut(path).ok_or("missing fixture field")? = value;
            assert!(
                !matches!(accepted.check(&SALE, &from_value(order)?), Ok(true)),
                "{path}"
            );
        }
        Ok(())
    }
}
