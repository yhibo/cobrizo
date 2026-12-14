//! Reconcile a second partial QR refund for exactly the same amount as the first.
pub mod support;

use std::collections::HashMap;

use cobrizo::{
    Amount, Id, IdempotencyKey,
    qr::{Order, Qr, Refund},
};
use serde_json::{Value, json};
use support::{Result, SALE, Sale, Step, cents, order_fixture, simulate};

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    // Model a durable intent, unique write key and previously verified history.
    // Serialize operations per payment. Keep the record on every uncertain exit.
    let plan = sample_plan()?;
    let (client, server) = simulate(vec![
        Step::get(ORDER_PATH, before()),
        refund_step(&plan, Some(receipt())),
        Step::get(ORDER_PATH, before()), // A stale GET still shows only the old refund.
        Step::get(ORDER_PATH, after()),
    ])
    .await?;

    let qr = client.qr();
    let refund_id = plan.request_once(qr).await?;
    // Persist the ID now. After a restart, resume here with GET only.
    if plan.confirmed(qr, &refund_id).await? {
        return Err("unexpected confirmation from a stale snapshot".into());
    }
    // A later reconciliation job reads again. Never resubmit on missing evidence.
    let confirmed = plan.confirmed(qr, &refund_id).await?;
    server.await??;
    if !confirmed {
        return Err("refund unresolved, keep the original intent for review".into());
    }
    println!("Verified the second ARS 5.00 refund by ID. Total refunded ARS 10.00.");
    Ok(())
}

struct PartialRefund<'a> {
    sale: &'a Sale<'a>,
    order_id: Id,
    payment_id: Id,
    amount: Amount,
    key: IdempotencyKey,
    previous: HashMap<Id, u64>, // Refund ID to verified cents.
}

impl PartialRefund<'_> {
    async fn request_once(&self, qr: Qr<'_>) -> Result<Id> {
        let current = qr.get(&self.order_id).await?;
        if !self.can_request(&current) {
            return Err("history or available balance does not match the plan".into());
        }
        let refund = Refund::Partial {
            payment_id: self.payment_id.clone(),
            amount: self.amount.clone(),
        };
        // A lost reply has no reliable refund ID. Escalate instead of guessing
        // from an amount, or issuing another POST with a fresh key.
        let ack = qr.refund(&self.order_id, &refund, &self.key).await?;
        self.acknowledgement(&ack)
            .cloned()
            .ok_or_else(|| "unattributed refund reply".into())
    }

    // This example expects a distinct provider ID for every refund transaction.
    fn distinct_refund_id(&self, id: &Id) -> bool {
        id != &self.order_id && id != &self.payment_id
    }

    fn acknowledgement<'a>(&self, ack: &'a Order) -> Option<&'a Id> {
        let [record] = ack.transactions.refunds.as_slice() else {
            return None;
        };
        (!ack.reports_live_mode()
            && ack.id == self.order_id
            && ack.status == "processed"
            && ack.status_detail.as_deref()? == "partially_refunded"
            && record.transaction_id == self.payment_id
            && self.distinct_refund_id(&record.id)
            && !self.previous.contains_key(&record.id)
            && cents(&record.amount)? == cents(&self.amount)?
            && matches!(record.status.as_str(), "processing" | "processed"))
        .then_some(&record.id)
    }

    async fn confirmed(&self, qr: Qr<'_>, refund_id: &Id) -> Result<bool> {
        let current = qr.get(&self.order_id).await?;
        // A stale read permits later reconciliation. A live signal must stop it.
        if current.reports_live_mode() {
            return Err("unexpected live mode during refund reconciliation".into());
        }
        Ok(self.matches_refund(&current, refund_id))
    }

    fn can_request(&self, order: &Order) -> bool {
        let Some((entries, remaining)) = self.history(order) else {
            return false;
        };
        entries == self.previous && cents(&self.amount).is_some_and(|n| n > 0 && n < remaining)
    }

    fn matches_refund(&self, order: &Order, refund_id: &Id) -> bool {
        let Some((mut entries, _)) = self.history(order) else {
            return false;
        };
        let Some(amount) = cents(&self.amount) else {
            return false;
        };
        !self.previous.contains_key(refund_id)
            && entries.remove(refund_id) == Some(amount)
            && entries == self.previous
    }

    // This example only covers a single payment that retains a positive balance.
    // Verify every record independently. A processed order can already have refunds.
    fn history(&self, order: &Order) -> Option<(HashMap<Id, u64>, u64)> {
        let payment = self.sale.payment(order, &self.order_id, &self.payment_id)?;
        let paid = cents(payment.paid_amount.as_ref()?)?;
        let refunded = cents(payment.refunded_amount.as_ref()?)?;
        let detail = if refunded == 0 {
            "processed"
        } else {
            "partially_refunded"
        };
        if order.status != "processed"
            || order.status_detail.as_deref()? != detail
            || payment.status != "processed"
            || payment.status_detail.as_deref()? != "accredited"
            || paid != self.sale.total_cents
            || cents(order.total_paid_amount.as_ref()?)? != paid
            || refunded >= paid
        {
            return None;
        }

        let mut entries = HashMap::new();
        let mut sum = 0_u64;
        for record in &order.transactions.refunds {
            let amount = cents(&record.amount)?;
            if record.status != "processed"
                || !self.distinct_refund_id(&record.id)
                || record.transaction_id != self.payment_id
                || amount == 0
                || entries.insert(record.id.clone(), amount).is_some()
            {
                return None;
            }
            sum = sum.checked_add(amount)?;
        }
        (sum == refunded).then_some((entries, paid - refunded))
    }
}

// Synthetic fixtures, independent of any seller or external credentials.
const ORDER_PATH: &str = "/v1/orders/ORD1";

fn sample_plan() -> Result<PartialRefund<'static>> {
    Ok(PartialRefund {
        sale: &SALE,
        order_id: "ORD1".parse()?,
        payment_id: "PAY1".parse()?,
        amount: "5.00".parse()?,
        key: "bed61fdb-b885-405d-a245-3a8722bd3599".parse()?,
        previous: HashMap::from([("REF1".parse()?, 500)]),
    })
}

fn refund_step(plan: &PartialRefund<'_>, response: Option<Value>) -> Step {
    Step::post(
        "/v1/orders/ORD1/refund",
        &plan.key,
        br#"{"transactions":[{"id":"PAY1","amount":"5.00"}]}"#.to_vec(),
        response,
    )
}

fn record(id: &str) -> Value {
    json!({"id":id, "transaction_id":"PAY1", "amount":"5.00", "status":"processed"})
}

fn receipt() -> Value {
    json!({
        "id":"ORD1", "status":"processed", "status_detail":"partially_refunded",
        "transactions":{"refunds":[record("REF2")]}
    })
}

fn before() -> Value {
    let mut order = order_fixture();
    order["status"] = json!("processed");
    order["status_detail"] = json!("partially_refunded");
    order["total_paid_amount"] = json!("49.98");
    let payment = &mut order["transactions"]["payments"][0];
    payment["status"] = json!("processed");
    payment["status_detail"] = json!("accredited");
    payment["paid_amount"] = json!("49.98");
    payment["refunded_amount"] = json!("5.00");
    order["transactions"]["refunds"] = json!([record("REF1")]);
    order
}

fn after() -> Value {
    let mut order = before();
    order["transactions"]["payments"][0]["refunded_amount"] = json!("10");
    order["transactions"]["refunds"] = json!([record("REF2"), record("REF1")]);
    order
}

#[cfg(test)]
mod tests {
    use super::{
        ORDER_PATH, Step, after, before, cents, receipt, record, refund_step, sample_plan, simulate,
    };
    use serde_json::{from_value, json};

    #[test]
    fn reconcile_after_a_stale_read() -> super::Result<()> {
        super::main()
    }

    #[tokio::test]
    async fn live_receipts_block_refunds_and_stop_reconciliation() -> super::Result<()> {
        let plan = sample_plan()?;
        let refund_id = "REF2".parse()?;
        for path in ["/live_mode", "/transactions/payments/0/live_mode"] {
            let mut order = before();
            *order.pointer_mut(path).unwrap() = json!(true);
            assert!(!plan.can_request(&from_value(order.clone())?), "{path}");
            let (client, server) = simulate(vec![Step::get(ORDER_PATH, order)]).await?;
            assert!(
                plan.confirmed(client.qr(), &refund_id).await.is_err(),
                "{path}"
            );
            server.await??;
        }
        Ok(())
    }

    #[test]
    fn reject_live_refund_acknowledgements_even_on_a_later_payment() -> super::Result<()> {
        let plan = sample_plan()?;
        let mut ack = receipt();
        ack["live_mode"] = json!(true);
        assert!(plan.acknowledgement(&from_value(ack.clone())?).is_none());
        ack["live_mode"] = json!(false);
        let history = before();
        let payment = &history["transactions"]["payments"][0];
        ack["transactions"]["payments"] = json!([payment, payment]);
        let later = &mut ack["transactions"]["payments"][1];
        later["id"] = json!("PAY2");
        later["live_mode"] = json!(true);
        assert!(plan.acknowledgement(&from_value(ack)?).is_none());
        Ok(())
    }

    #[tokio::test]
    async fn lost_acknowledgement_leaves_one_unattributed_write() -> super::Result<()> {
        let plan = sample_plan()?;
        let (client, server) = simulate(vec![
            Step::get(ORDER_PATH, before()),
            refund_step(&plan, None),
        ])
        .await?;
        let error = plan.request_once(client.qr()).await.unwrap_err();
        assert!(
            error
                .downcast_ref::<cobrizo::Error>()
                .is_some_and(cobrizo::Error::is_indeterminate),
            "a lost response must leave the attempt unresolved"
        );
        server.await??;
        Ok(())
    }

    #[test]
    fn preflight_checks_the_history_and_remaining_balance() -> super::Result<()> {
        let mut plan = sample_plan()?;
        let current = from_value(before())?;
        assert!(
            !plan.can_request(&from_value(after())?),
            "another refund intervened"
        );
        for amount in ["0.00", "44.98", "44.99", "18446744073709551616"] {
            plan.amount = amount.parse()?;
            assert!(!plan.can_request(&current), "{amount}");
        }
        assert_eq!(cents(&"5.0".parse()?), Some(500));
        assert_eq!(cents(&"5.001".parse()?), None);
        Ok(())
    }

    #[test]
    fn refund_id_cannot_stand_in_for_an_order_or_payment() -> super::Result<()> {
        let plan = sample_plan()?;
        for id in [&plan.order_id, &plan.payment_id] {
            let mut ack = receipt();
            ack["transactions"]["refunds"][0] = record(id.as_str());
            assert!(plan.acknowledgement(&from_value(ack)?).is_none());

            let mut current = after();
            current["transactions"]["refunds"][0] = record(id.as_str());
            assert!(!plan.matches_refund(&from_value(current)?, id));
        }
        Ok(())
    }

    #[test]
    fn ignore_unrelated_or_reused_receipts() -> super::Result<()> {
        let plan = sample_plan()?;
        for (path, value) in [
            ("/id", json!("ORD2")),
            ("/transactions/refunds", json!([])),
            (
                "/transactions/refunds",
                json!([record("REF1"), record("REF2")]),
            ),
            ("/transactions/refunds/0/id", json!("REF1")),
            ("/transactions/refunds/0/transaction_id", json!("PAY2")),
            ("/transactions/refunds/0/amount", json!("5.01")),
            ("/transactions/refunds/0/status", json!("failed")),
        ] {
            let mut ack = receipt();
            *ack.pointer_mut(path).unwrap() = value;
            assert!(plan.acknowledgement(&from_value(ack)?).is_none(), "{path}");
        }
        Ok(())
    }

    #[test]
    fn require_the_exact_refund_and_all_prior_entries() -> super::Result<()> {
        let plan = sample_plan()?;
        let expected = "REF2".parse()?;
        for (path, value) in [
            ("/live_mode", json!(true)),
            ("/transactions/payments/0/live_mode", json!(true)),
            ("/status_detail", json!("processed")),
            ("/total_paid_amount", json!("49.97")),
            ("/transactions/payments/0/refunded_amount", json!("5.00")),
            ("/transactions/refunds/0/status", json!("processing")),
            ("/transactions/refunds/0/status", json!("failed")),
            ("/transactions/refunds/0/status", json!("unknown")),
            ("/transactions/refunds/0/transaction_id", json!("PAY2")),
            ("/transactions/refunds/0/id", json!("REF3")),
            ("/transactions/refunds/1/id", json!("REF2")),
            ("/transactions/refunds/1/id", json!("REF3")),
            ("/transactions/refunds/1/amount", json!("4.99")),
        ] {
            let mut order = after();
            *order.pointer_mut(path).unwrap() = value;
            assert!(
                !plan.matches_refund(&from_value(order)?, &expected),
                "{path}"
            );
        }
        Ok(())
    }
}
