//! Synthetic responses for two independent sales. No usable payment instructions.
use crate::server::Step;
use cobrizo::{Error, IdempotencyKey};
use serde_json::json;

pub(super) fn steps(
    network: &str,
    reference: &str,
    key: &IdempotencyKey,
) -> Result<Vec<Step>, Error> {
    let (id, payment) = if network == "rapipago" {
        ("ORD1", "PAY1")
    } else {
        ("ORD2", "PAY2")
    };
    let body = json!({
        "type":"online","processing_mode":"automatic","external_reference":reference,
        "total_amount":"500.00","config":{"location":{"state_id":"AR-B"}},
        "payer":{"email":"buyer@example.invalid","first_name":"Test","last_name":"Fixture",
            "identification":{"type":"DNI","number":"00000000"}},
        "transactions":{"payments":[{"amount":"500.00","expiration_time":"P3D",
            "payment_method":{"id":network,"type":"ticket"}}]}
    });
    let waiting = json!({
        "id":id,"type":"online","processing_mode":"automatic","external_reference":reference,
        "country_code":"ARG","currency":"ARS","user_id":"42","integration_data":{"application_id":"43"},
        "status":"action_required","status_detail":"waiting_payment","total_amount":"500","total_paid_amount":"0",
        "transactions":{"payments":[{"id":payment,"amount":"500.00",
            "status":"action_required","status_detail":"waiting_payment",
            "payment_method":{"id":network,"type":"ticket","barcode_content":"fixture-only",
                "ticket_url":"https://ticket.example.invalid/instructions"}}]}
    });
    let mut opened = waiting.clone();
    if network == "rapipago" {
        opened["status"] = json!("processing");
        opened["status_detail"] = json!("processing");
        opened["transactions"]["payments"][0] = json!({
            "id":payment,"amount":"500.00","status":"processing",
            "payment_method":{"id":network,"type":"ticket"}
        });
    }
    let mut steps = vec![
        Step::json("POST", "/v1/orders", Some(key), body, opened).status(201),
        Step::get(&format!("/v1/orders/{id}"), waiting.clone()),
    ];
    if network == "pagofacil" {
        let mut canceled = waiting;
        canceled["status"] = json!("canceled");
        canceled["status_detail"] = json!("canceled");
        canceled["transactions"]["payments"][0]["status"] = json!("canceled");
        canceled["transactions"]["payments"][0]["status_detail"] = json!("canceled_transaction");
        steps.push(Step::post(
            "/v1/orders/ORD2/cancel",
            &"local-cancel-2".parse()?,
            Vec::new(),
            Some(canceled.clone()),
        ));
        steps.push(Step::get("/v1/orders/ORD2", canceled));
    }
    Ok(steps)
}
