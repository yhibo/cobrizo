//! Synthetic Payments API exchanges. All amounts here are numeric ARS values.
use crate::server::Step;
use cobrizo::Error;
use serde_json::{Value, json};

fn authorization(id: u64, token: &str) -> Value {
    json!({
        "external_reference":format!("sale-{id}"), "transaction_amount":1200,
        "capture":false,"payment_method_id":"visa","installments":1,"token":token,
        "payer":{"email":"buyer@example.invalid"}
    })
}

fn payment(id: u64, amount: u64, status: &str, detail: &str) -> Value {
    json!({
        "id":id,"external_reference":format!("sale-{id}"),"collector_id":42,"currency_id":"ARS",
        "live_mode":false,"transaction_amount":amount,"status":status,"status_detail":detail,
        "captured":matches!(status,"approved"|"refunded")
    })
}

pub(super) fn steps() -> Result<Vec<Step>, Error> {
    let hold = payment(101, 1200, "authorized", "pending_capture");
    let mut edited = hold.clone();
    edited["description"] = json!("Short shipment");
    let refund = json!({"id":801,"payment_id":101,"amount":125,"status":"approved"});
    let mut partial = payment(101, 950, "approved", "partially_refunded");
    partial["transaction_amount_refunded"] = json!(125);
    let mut full = payment(102, 1200, "refunded", "refunded");
    full["transaction_amount_refunded"] = json!(1200);
    let pending = payment(103, 1200, "authorized", "pending_capture");
    let declined = payment(104, 1200, "rejected", "cc_rejected_insufficient_amount");
    Ok(vec![
        Step::json(
            "POST",
            "/v1/payments",
            Some(&"hold-101".parse()?),
            authorization(101, "fixture-one"),
            hold,
        )
        .status(201),
        Step::json(
            "PUT",
            "/v1/payments/101",
            Some(&"edit-101".parse()?),
            json!({"description":"Short shipment"}),
            edited,
        ),
        Step::json(
            "PUT",
            "/v1/payments/101",
            Some(&"capture-101".parse()?),
            json!({"capture":true,"transaction_amount":950}),
            payment(101, 950, "approved", "accredited"),
        ),
        Step::json(
            "POST",
            "/v1/payments/101/refunds",
            Some(&"refund-101".parse()?),
            json!({"amount":125}),
            refund.clone(),
        )
        .status(201),
        Step::get("/v1/payments/101/refunds", json!([refund])),
        Step::get("/v1/payments/101/refunds/801", refund),
        Step::get("/v1/payments/101", partial),
        Step::get(
            "/v1/payments/102",
            payment(102, 1200, "authorized", "pending_capture"),
        ),
        Step::json(
            "PUT",
            "/v1/payments/102",
            Some(&"capture-102".parse()?),
            json!({"capture":true}),
            payment(102, 1200, "approved", "accredited"),
        ),
        Step::post(
            "/v1/payments/102/refunds",
            &"refund-102".parse()?,
            Vec::new(),
            Some(json!({"id":802,"payment_id":102,"amount":1200,"status":"approved"})),
        )
        .status(201),
        Step::get("/v1/payments/102", full),
        Step::get(
            "/v1/payments/search?external_reference=sale-103&limit=2&offset=0",
            json!({"paging":{"total":1,"limit":2,"offset":0},"results":[pending]}),
        ),
        Step::get("/v1/payments/103", pending),
        Step::json(
            "PUT",
            "/v1/payments/103",
            Some(&"release-103".parse()?),
            json!({"status":"cancelled"}),
            payment(103, 1200, "cancelled", "by_collector"),
        ),
        Step::json(
            "POST",
            "/v1/payments",
            Some(&"hold-104".parse()?),
            authorization(104, "fixture-two"),
            declined.clone(),
        )
        .status(201),
        Step::get(
            "/v1/payments/search?limit=1&offset=0&status=rejected",
            json!({"paging":{"total":2,"limit":1,"offset":0},"results":[declined]}),
        ),
        Step::get(
            "/v1/payments/search?limit=1&offset=1&status=rejected",
            json!({"paging":{"total":2,"limit":1,"offset":1},"results":[
                {"id":99,"collector_id":42,"live_mode":false,"status":"rejected"}
            ]}),
        ),
    ])
}
