//! Start a synthetic Checkout Pro order, then read its state without opening a browser.
//! The shop offers checkout for at most one hour from its first attempt.
//! Mercado Pago measures [order validity](https://www.mercadopago.com.ar/developers/en/docs/checkout-pro-orders/additional-settings/define-order-validity)
//! from creation. The earlier local cutoff makes no claim about the remote status.
#[path = "support/server.rs"]
pub mod server;

use cobrizo::{Amount, Client, IdempotencyKey, order};
use serde_json::{Value, json};
use server::Step;

const EXPIRATION: &str = "PT1H";

// Loopback isolates this example. A missing live_mode cannot confirm test mode.
// Check the order and every payment before continuing after either response.
async fn create_and_read(
    client: &Client,
    request: &order::Create,
    key: &IdempotencyKey,
) -> Result<(order::OrderResponse, order::OrderResponse), Box<dyn std::error::Error>> {
    let orders = client.order();
    let created = orders.create(request, key).await?;
    if created.reports_live_mode() {
        return Err("order creation reported live mode".into());
    }
    // Persist the ID with the original sale before handing off the URL.
    // Never reconstruct a URL from the ID or assume GET returns the URL again.
    let current = orders.get(&created.id).await?;
    if current.reports_live_mode() {
        return Err("order lookup reported live mode".into());
    }
    Ok((created, current))
}

// Save both values with the sale before POST. Reuse them on every retry and GET.
struct Attempt {
    key: IdempotencyKey,
    first_attempt_secs: u64,
}

impl Attempt {
    // Inject the shop's current Unix time in seconds just before offering the link.
    fn check_window(
        &self,
        receipt: &order::OrderResponse,
        now_secs: u64,
    ) -> Result<(), &'static str> {
        // Only this fixed duration and immediate start are supported here.
        // An omitted duration leaves the original local cutoff in force.
        if receipt
            .expiration_time
            .as_deref()
            .is_some_and(|v| v != EXPIRATION)
            || receipt.checkout_available_at.is_some()
            || receipt
                .config
                .as_ref()
                .and_then(|c| c.online.as_ref())
                .is_some_and(|online| online.available_from.is_some())
        {
            return Err("reconcile the checkout schedule before proceeding");
        }
        let cutoff = self
            .first_attempt_secs
            .checked_add(60 * 60)
            .ok_or("invalid checkout cutoff")?;
        if !(self.first_attempt_secs..cutoff).contains(&now_secs) {
            return Err("outside the shop's checkout window");
        }
        Ok(())
    }
}

// This example expects a fresh order, before any payment attempt.
// Keep an unreported total distinct from an explicit zero.
fn created_total(receipt: &order::OrderResponse) -> Result<Option<u64>, &'static str> {
    let no_activity = receipt.transactions.as_ref().is_none_or(|tx| {
        tx.payments.as_ref().is_none_or(Vec::is_empty)
            && tx.cash_outs.as_ref().is_none_or(Vec::is_empty)
            && tx.refunds.as_ref().is_none_or(Vec::is_empty)
            && tx.chargebacks.as_ref().is_none_or(Vec::is_empty)
    });
    if receipt.status.as_deref() != Some("created")
        || receipt
            .status_detail
            .as_deref()
            .is_some_and(|d| d != "created")
        || receipt.splits.as_ref().is_some_and(|v| !v.is_empty())
        || !no_activity
    {
        return Err("reconcile the order before proceeding");
    }
    match &receipt.total_paid_amount {
        None => Ok(None),
        Some(v) if v.to_minor_units(2) == Some(0) => Ok(Some(0)),
        Some(_) => Err("unexpected paid amount on a fresh order"),
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // One ARS line. In a cart, also use checked_add across all lines.
    let price: Amount = "1250.50".parse()?;
    let quantity = 2;
    let cents = price
        .to_minor_units(2)
        .and_then(|v| v.checked_mul(quantity))
        .ok_or("invalid ARS line total")?;
    let request = order::Create {
        kind: Some("online".into()),
        processing_mode: Some("manual".into()),
        expiration_time: Some(EXPIRATION.into()),
        external_reference: Some("sale-42".into()),
        total_amount: Some(format!("{}.{:02}", cents / 100, cents % 100).parse()?),
        items: Some(vec![order::Item {
            title: Some("A5 notebook".into()),
            quantity: Some(quantity),
            unit_price: Some(price),
            ..Default::default()
        }]),
        payer: Some(order::PayerRequest {
            email: Some("buyer@example.invalid".into()),
            ..Default::default()
        }),
        config: Some(order::CreateOrderConfig {
            online: Some(order::OnlineConfigRequest {
                auto_return: Some("approved".into()),
                success_url: Some("https://shop.example.invalid/return".into()),
                pending_url: Some("https://shop.example.invalid/pending".into()),
                failure_url: Some("https://shop.example.invalid/failure".into()),
                ..Default::default()
            }),
            ..Default::default()
        }),
        ..Default::default()
    };

    let body = serde_json::to_vec(&request)?;
    let expected = json!({
        "type":"online","processing_mode":"manual","external_reference":"sale-42",
        "expiration_time":"PT1H",
        "total_amount":"2501.00","items":[{"title":"A5 notebook","quantity":2,"unit_price":"1250.50"}],
        "payer":{"email":"buyer@example.invalid"},
        "config":{"online":{
            "auto_return":"approved","success_url":"https://shop.example.invalid/return",
            "pending_url":"https://shop.example.invalid/pending",
            "failure_url":"https://shop.example.invalid/failure"
        }}
    });
    if serde_json::from_slice::<Value>(&body)? != expected {
        return Err("unexpected online order JSON".into());
    }
    let attempt = Attempt {
        key: "local-order-only".parse()?,
        first_attempt_secs: 1_700_000_000, // Simulated shop clock.
    };
    let pending = json!({
        "id":"ORDTST42","type":"online","processing_mode":"manual",
        "external_reference":"sale-42","country_code":"ARG","currency":"ARS",
        "user_id":"901","integration_data":{"application_id":"902"},
        "status":"created","total_amount":"2501"
    });
    let mut opened = pending.clone();
    opened["expiration_time"] = json!(EXPIRATION);
    opened["checkout_url"] =
        json!("https://checkout.example.invalid/start?order_id=ORDTST42&pref_id=pref-42");
    let (client, server) = server::simulate(vec![
        Step::post("/v1/orders", &attempt.key, body, Some(opened)),
        Step::get("/v1/orders/ORDTST42", pending),
    ])
    .await?;

    let (created, current) = create_and_read(&client, &request, &attempt.key).await?;
    server.await??;
    let now_secs = 1_700_000_005; // Simulated shop clock after GET.
    for receipt in [&created, &current] {
        attempt.check_window(receipt, now_secs)?;
        if receipt.id != created.id
            || receipt.kind != request.kind
            || receipt.processing_mode != request.processing_mode
            || receipt.external_reference != request.external_reference
            || receipt.user_id.as_ref().map(|id| id.as_str()) != Some("901")
            || receipt
                .integration_data
                .as_ref()
                .and_then(|d| d.application_id.as_ref())
                .map(|id| id.as_str())
                != Some("902")
            || receipt.currency.as_ref().map(|v| v.as_str()) != Some("ARS")
            || receipt
                .total_amount
                .as_ref()
                .and_then(|v| v.to_minor_units(2))
                != Some(cents)
            || receipt.country_code.as_deref() != Some("ARG")
        {
            return Err("reconcile the order before proceeding".into());
        }
    }
    // The current state matters even if the order still has a checkout link.
    created_total(&created)?;
    let paid = created_total(&current)?;
    // This comparison is specific to the loopback fixture. Never log a real URL.
    if created.checkout_url.as_deref()
        != Some("https://checkout.example.invalid/start?order_id=ORDTST42&pref_id=pref-42")
    {
        return Err("missing or unexpected checkout URL".into());
    }
    if paid.is_none() {
        println!(
            "Verified a local Checkout Pro order in ARS. Status created. Paid total not reported."
        );
    } else {
        println!(
            "Verified a local Checkout Pro order in ARS. Status created. Paid total ARS 0.00."
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn live_order_or_payment_stops_before_lookup_or_handoff() {
        let key = "local-order-only".parse().unwrap();
        let post = |response| Step::post("/v1/orders", &key, b"{}".to_vec(), Some(response));
        for live in [
            json!({"id":"ORDTST42","live_mode":true}),
            json!({
                "id":"ORDTST42","live_mode":false,
                "transactions":{"payments":[{"live_mode":false},{"live_mode":true}]}
            }),
        ] {
            for (steps, expected) in [
                (
                    vec![post(live.clone())],
                    "order creation reported live mode",
                ),
                (
                    vec![
                        post(json!({"id":"ORDTST42","live_mode":false})),
                        Step::get("/v1/orders/ORDTST42", live),
                    ],
                    "order lookup reported live mode",
                ),
            ] {
                let (client, server) = server::simulate(steps).await.unwrap();
                let error = create_and_read(&client, &order::Create::default(), &key)
                    .await
                    .unwrap_err();
                server.await.unwrap().unwrap();
                assert_eq!(error.to_string(), expected);
            }
        }
    }

    fn attempt(first_attempt_secs: u64) -> Attempt {
        Attempt {
            key: "local-order-only".parse().unwrap(),
            first_attempt_secs,
        }
    }

    #[tokio::test]
    async fn a_get_with_a_retained_link_does_not_restart_the_hour() {
        let sale = attempt(10_000);
        let (client, server) = server::simulate(vec![Step::get(
            "/v1/orders/ORDTST42",
            json!({
                "id":"ORDTST42","status":"created",
                "checkout_url":"https://checkout.example.invalid/start?order_id=ORDTST42"
            }),
        )])
        .await
        .unwrap();
        let current = client
            .order()
            .get(&"ORDTST42".parse().unwrap())
            .await
            .unwrap();
        server.await.unwrap().unwrap();
        assert_eq!(created_total(&current), Ok(None));
        assert!(current.checkout_url.is_some());
        assert!(current.expiration_time.is_none());
        for now in [10_000, 13_599] {
            assert_eq!(sale.check_window(&current, now), Ok(()));
        }
        for now in [9_999, 13_600, 13_601, 24_401] {
            assert!(sale.check_window(&current, now).is_err());
        }
        assert!(attempt(u64::MAX).check_window(&current, u64::MAX).is_err());
    }

    #[test]
    fn conflicting_durations_and_scheduled_starts_require_review() {
        let sale = attempt(10_000);
        for schedule in [
            json!({"expiration_time":"PT10M"}),
            json!({"expiration_time":"P1D"}),
            json!({"checkout_available_at":"2030-01-01T00:00:00Z"}),
            json!({"config":{"online":{"available_from":"2030-01-01T00:00:00Z"}}}),
        ] {
            let mut receipt = json!({"id":"ORDTST42","status":"created"});
            receipt
                .as_object_mut()
                .unwrap()
                .extend(schedule.as_object().unwrap().clone());
            let receipt = serde_json::from_value(receipt).unwrap();
            assert!(sale.check_window(&receipt, 10_001).is_err(), "{schedule}");
        }
    }

    #[test]
    fn missing_and_zero_are_distinct_and_conflicts_need_review() {
        let mut order: order::OrderResponse = serde_json::from_value(json!({
            "id":"ORDTST42","status":"created"
        }))
        .unwrap();
        assert_eq!(created_total(&order), Ok(None));
        order.total_paid_amount = Some("0.00".parse().unwrap());
        assert_eq!(created_total(&order), Ok(Some(0)));
        for value in ["1", "0.001"] {
            order.total_paid_amount = Some(value.parse().unwrap());
            assert!(created_total(&order).is_err());
        }
        order.total_paid_amount = None;
        order.transactions =
            Some(serde_json::from_value(json!({"payments":[{"id":"TX1"}]})).unwrap());
        assert!(created_total(&order).is_err());
    }

    #[test]
    fn unexpected_money_movements_require_review() {
        for activity in [
            json!({"splits":[{"receiver_id":"4","receiver_type":"user","amount":"1.00"}]}),
            json!({"transactions":{"cash_outs":[{"id":"OUT1","amount":"1.00","status":"processed"}]}}),
            json!({"transactions":{"refunds":[{"id":"REF1"}]}}),
            json!({"transactions":{"chargebacks":[{"id":"CB1"}]}}),
        ] {
            let mut receipt = json!({"id":"ORDTST42","status":"created","total_paid_amount":"0"});
            receipt
                .as_object_mut()
                .unwrap()
                .extend(activity.as_object().unwrap().clone());
            let receipt = serde_json::from_value(receipt).unwrap();
            assert!(created_total(&receipt).is_err(), "{activity}");
        }
    }

    #[test]
    fn a_retained_link_cannot_reopen_a_canceled_order() {
        let mut receipt: order::OrderResponse = serde_json::from_value(json!({
            "id":"ORDTST42","status":"created",
            "checkout_url":"https://checkout.example.invalid/start?order_id=ORDTST42&pref_id=pref-42"
        })).unwrap();
        assert_eq!(created_total(&receipt), Ok(None));
        receipt.status = Some("canceled".into());
        assert!(receipt.checkout_url.is_some());
        assert!(created_total(&receipt).is_err());
    }

    #[test]
    fn exercise_both_http_calls() {
        main().unwrap();
    }
}
