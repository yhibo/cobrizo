//! Local Point Orders, with six simulated events and an asynchronous cancellation.
//! Never send these events to a physical device, production order or standalone QR.
#[path = "support/server.rs"]
pub mod server;

use cobrizo::{
    Amount,
    order::{Create, Events, OrderResponse, PaymentResponse},
};
use serde_json::{Value, from_value, json};
use server::{Step, simulate};
type Result<T = ()> = std::result::Result<T, Box<dyn std::error::Error>>;

const TERMINAL: &str = "NEWLAND_N950__SBX0000001";

fn cents(value: Option<&Amount>) -> Option<u64> {
    value?.to_minor_units(2)
}

// Point may omit total_amount. Always bind the payment and its own amount.
fn check<'a>(order: &'a OrderResponse, name: &str, state: &str) -> Result<&'a PaymentResponse> {
    let tx = order.transactions.as_ref().ok_or("missing transactions")?;
    let Some([payment]) = tx.payments.as_deref() else {
        return Err("expected one payment".into());
    };
    let terminal = order
        .config
        .as_ref()
        .and_then(|cfg| cfg.point.as_ref())
        .and_then(|p| p.terminal_id.as_deref());
    if order.reports_live_mode()
        || order.kind.as_deref() != Some("point")
        || terminal != Some(TERMINAL)
        || order.id.as_str() != format!("ORD-{name}")
        || order.external_reference.as_deref() != Some(name)
        || order.currency.as_ref().is_none_or(|c| c.as_str() != "ARS")
        || payment
            .id
            .as_ref()
            .is_none_or(|id| id.as_str() != format!("PAY-{name}"))
        || cents(payment.amount.as_ref()) != Some(250100)
        || order.status.as_deref() != Some(state)
        || order.status != payment.status
    {
        return Err("unmatched Point order, payment or status".into());
    }
    if matches!(state, "processed" | "refunded") {
        if cents(payment.paid_amount.as_ref()) != Some(250100)
            || payment.paid_amount != order.total_paid_amount
        {
            return Err("unconfirmed payment amount".into());
        }
    } else if [
        &payment.paid_amount,
        &payment.confirmed_amount,
        &order.total_paid_amount,
    ]
    .into_iter()
    .flatten()
    .any(|a| a.to_minor_units(2) != Some(0))
    {
        return Err("unexpected payment activity".into());
    }
    if state == "refunded" {
        let Some([refund]) = tx.refunds.as_deref() else {
            return Err("expected one refund".into());
        };
        if refund.transaction_id.as_deref() != payment.id.as_ref().map(|id| id.as_str())
            || refund.status.as_deref() != Some("processed")
            || cents(refund.amount.as_ref()) != Some(250100)
            || cents(payment.refunded_amount.as_ref()) != Some(250100)
        {
            return Err("unmatched refund".into());
        }
    } else if tx.refunds.as_ref().is_some_and(|r| !r.is_empty())
        || payment
            .refunded_amount
            .as_ref()
            .is_some_and(|a| a.to_minor_units(2) != Some(0))
    {
        return Err("unexpected refund".into());
    }
    Ok(payment)
}

fn draft(name: &str) -> Value {
    json!({"type":"point","external_reference":name,"expiration_time":"PT10M",
        "config":{"point":{"terminal_id":TERMINAL,"print_on_terminal":"no_ticket"}},
        "transactions":{"payments":[{"amount":"2501.00"}]}})
}

fn snapshot(name: &str, state: &str, detail: &str) -> Value {
    let mut reply = draft(name);
    reply["id"] = json!(format!("ORD-{name}"));
    reply["currency"] = json!("ARS");
    reply["status"] = json!(state);
    reply["status_detail"] = json!(match state {
        "processed" => "accredited",
        "action_required" => "check_on_terminal",
        _ => state,
    });
    let p = &mut reply["transactions"]["payments"][0];
    p["id"] = json!(format!("PAY-{name}"));
    p["status"] = json!(state);
    if !detail.is_empty() {
        p["status_detail"] = json!(detail);
    }
    if state == "refunded" {
        p["refunded_amount"] = json!("2501.00");
    }
    if matches!(state, "processed" | "refunded") {
        p["paid_amount"] = json!("2501.00");
        reply["total_paid_amount"] = json!("2501.00");
    }
    if state == "refunded" {
        reply["transactions"]["refunds"] = json!([{"transaction_id":format!("PAY-{name}"),"status":"processed","amount":"2501.00"}]);
    }
    reply
}

async fn simulate_event(name: &str, event: Value, detail: &str) -> Result {
    let open = snapshot(name, "created", "");
    let request: Create = from_value(draft(name))?;
    let action: Events = from_value(event.clone())?;
    let path = format!("/v1/orders/ORD-{name}");
    let events = format!("{path}/events");
    let create_key = format!("create-{name}").parse()?;
    let action_key = format!("event-{name}").parse()?;
    let refund_key = "event-refund".parse()?;
    let mut steps = vec![
        Step::json(
            "POST",
            "/v1/orders",
            Some(&create_key),
            draft(name),
            open.clone(),
        ),
        Step::get(&path, open),
        Step::json("POST", &events, Some(&action_key), event, Value::Null).status(204),
        Step::get(&path, snapshot(name, "at_terminal", "")),
        Step::get(&path, snapshot(name, &action.status, detail)),
    ];
    let refund = json!({"status":"refunded"});
    if action.status == "processed" {
        steps.push(
            Step::json(
                "POST",
                &events,
                Some(&refund_key),
                refund.clone(),
                Value::Null,
            )
            .status(204),
        );
        steps.push(Step::get(&path, snapshot(name, "refunded", "refunded")));
    }
    let (client, worker) = simulate(steps).await?;
    let orders = client.order();
    let receipt = orders.create(&request, &create_key).await?;
    check(&receipt, name, "created")?;
    check(&orders.get(&receipt.id).await?, name, "created")?;
    orders.events(&receipt.id, &action, &action_key).await?;
    // A 204 only acknowledges receipt. Read again later without replaying the event.
    check(&orders.get(&receipt.id).await?, name, "at_terminal")?;
    let current = orders.get(&receipt.id).await?;
    let p = check(&current, name, &action.status)?;
    assert_eq!(p.status_detail.as_deref(), Some(detail));
    if action.status == "processed" {
        assert_eq!(current.status_detail.as_deref(), Some("accredited"));
        // A refund *event* is distinct from a request to /refund.
        orders
            .events(&receipt.id, &from_value(refund)?, &refund_key)
            .await?;
        let final_order = orders.get(&receipt.id).await?;
        check(&final_order, name, "refunded")?;
    }
    worker.await??;
    println!("Point · {name} · {detail}");
    Ok(())
}

async fn cancel_at_terminal() -> Result {
    let path = "/v1/orders/ORD-pickup";
    let key = "cancel-after-pickup".parse()?;
    let (client, worker) = simulate(vec![
        Step::get(path, snapshot("pickup", "at_terminal", "")),
        Step::post(
            &format!("{path}/cancel"),
            &key,
            vec![],
            Some(snapshot("pickup", "at_terminal", "cancellation_requested")),
        )
        .at_terminal()
        .status(202),
        Step::get(path, snapshot("pickup", "canceled", "canceled_by_api")),
    ])
    .await?;
    let orders = client.order();
    let current = orders.get(&"ORD-pickup".parse()?).await?;
    check(&current, "pickup", "at_terminal")?;
    let pending = orders.cancel_at_terminal(&current.id, &key).await?;
    assert_eq!(
        check(&pending, "pickup", "at_terminal")?
            .status_detail
            .as_deref(),
        Some("cancellation_requested")
    );
    // In a deployed integration, reconcile when notified. HTTP 202 is pending.
    let last = orders.get(&current.id).await?;
    assert_eq!(
        check(&last, "pickup", "canceled")?.status_detail.as_deref(),
        Some("canceled_by_api")
    );
    worker.await??;
    Ok(())
}

async fn preset_declined() -> Result {
    // Preset installments require prior commercial enablement. Do not auto-retry.
    let mut body = draft("preset");
    body["config"]["payment_method"] =
        json!({"default_type":"credit_card","default_installments":3,"installments_cost":"buyer"});
    let request: Create = from_value(body.clone())?;
    let key = "create-preset".parse()?;
    let (client, worker) = simulate(vec![
        Step::json(
            "POST",
            "/v1/orders",
            Some(&key),
            body,
            json!({"error":"synthetic_rejection"}),
        )
        .status(400),
    ])
    .await?;
    let result = client.order().create(&request, &key).await;
    assert!(matches!(
        result,
        Err(cobrizo::Error::Request {
            status: Some(400),
            ..
        })
    ));
    worker.await??;
    Ok(())
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result {
    simulate_event(
        "credit",
        json!({"status":"processed","status_detail":"accredited",
        "payment_method_type":"credit_card","payment_method_id":"visa","installments":1}),
        "accredited",
    )
    .await?;
    simulate_event(
        "debit",
        json!({"status":"failed","status_detail":"bad_filled_card_data",
        "payment_method_type":"debit_card","payment_method_id":"debvisa"}),
        "bad_filled_card_data",
    )
    .await?;
    simulate_event(
        "qr",
        json!({"status":"failed","status_detail":"high_risk","payment_method_type":"qr"}),
        "high_risk",
    )
    .await?;
    simulate_event("cancel", json!({"status":"canceled"}), "cancel_by_terminal").await?;
    simulate_event("expired", json!({"status":"expired"}), "expired").await?;
    simulate_event(
        "review",
        json!({"status":"action_required"}),
        "check_on_terminal",
    )
    .await?;
    cancel_at_terminal().await?;
    preset_declined().await?;
    println!("Reconciled six Point event types and a separate terminal cancellation locally.");
    Ok(())
}

#[test]
fn reject_unlinked_refund_or_live_payment() -> Result {
    for (path, value) in [
        ("/transactions/refunds/0/transaction_id", json!("PAY-other")),
        ("/transactions/payments/0/live_mode", json!(true)),
    ] {
        let mut data = snapshot("credit", "refunded", "refunded");
        data["transactions"]["payments"][0]["live_mode"] = json!(false);
        *data.pointer_mut(path).ok_or("missing fixture field")? = value;
        assert!(check(&from_value(data)?, "credit", "refunded").is_err());
    }
    Ok(())
}
