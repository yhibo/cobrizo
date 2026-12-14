//! Three synthetic order histories. The second capture succeeds despite a lost confirmation.
use crate::server::Step;
use cobrizo::Error;
use serde_json::{Value, json};

fn card(method: &str, installments: u64, token: &str) -> Value {
    json!({"amount":"1200.00","payment_method":{
        "type":"credit_card","id":method,"installments":installments,"token":token
    }})
}

fn paid(n: u64) -> Value {
    let mut sale = json!({
        "id":format!("ORD{n}"),"type":"online","external_reference":format!("card-{n}"),
        "country_code":"ARG","currency":"ARS","user_id":"42","integration_data":{"application_id":"43"},
        "status":"processed","status_detail":"accredited","total_amount":"1200.00","total_paid_amount":"1200.00",
        "transactions":{"payments":[{
            "id":format!("PAY{n}"),"amount":"1200.00","paid_amount":"1200.00","refunded_amount":"0.00",
            "payment_method":{"id":"master","type":"credit_card","installments":1},
            "status":"processed","status_detail":"accredited"
        }]}
    });
    sale["processing_mode"] = json!(if n == 1 { "manual" } else { "automatic" });
    if n == 2 {
        sale["capture_mode"] = json!("manual");
    }
    if n == 3 {
        sale["splits"] = json!([
            {"receiver_id":"51","receiver_type":"user","amount":"400.00"},
            {"receiver_id":"52","receiver_type":"user","amount":"800.00"}
        ]);
    }
    sale
}

fn refund(n: u64, amount: &str) -> Value {
    let mut sale = paid(n);
    let (status, detail) = if n == 1 {
        ("refunded", "refunded")
    } else {
        ("processed", "partially_refunded")
    };
    sale["status"] = json!(status);
    sale["status_detail"] = json!(detail);
    let payment = &mut sale["transactions"]["payments"][0];
    payment["status"] = json!(status);
    payment["status_detail"] = json!(detail);
    payment["refunded_amount"] = json!(amount);
    sale["transactions"]["refunds"] = json!([{
        "id":format!("REF{n}"),"transaction_id":format!("PAY{n}"),"amount":amount,"status":"processed"
    }]);
    sale
}

pub(super) fn steps() -> Result<Vec<Step>, Error> {
    let mut opened = paid(1);
    opened["status"] = json!("created");
    opened["status_detail"] = json!("created");
    opened["total_paid_amount"] = json!("0.00");
    opened["transactions"]["payments"][0] = json!({
        "id":"OLD","status":"created","amount":"1200.00",
        "payment_method":{"id":"visa","type":"credit_card","installments":1}
    });
    let mut hold = paid(2);
    hold["status"] = json!("action_required");
    hold["status_detail"] = json!("waiting_capture");
    hold["total_paid_amount"] = json!("0.00");
    hold["transactions"]["payments"][0] = json!({
        "id":"PAY2","status":"action_required","status_detail":"waiting_capture","amount":"1200.00",
        "payment_method":{"id":"master","type":"credit_card","installments":1}
    });
    Ok(vec![
        Step::json(
            "POST",
            "/v1/orders",
            Some(&"open-1".parse()?),
            json!({
                "type":"online","processing_mode":"manual","total_amount":"1200.00","external_reference":"card-1",
                "payer":{"email":"buyer@example.invalid"},"transactions":{"payments":[card("visa",1,"fixture-first")]}
            }),
            opened,
        ),
        Step::json(
            "PUT",
            "/v1/orders/ORD1/transactions/OLD",
            Some(&"edit-1".parse()?),
            card("visa", 2, "fixture-edit"),
            json!({"id":"OLD","status":"created","amount":"1200.00",
            "payment_method":{"id":"visa","installments":2}}),
        ),
        Step::request(
            "DELETE",
            "/v1/orders/ORD1/transactions/OLD",
            Some(&"remove-1".parse()?),
            Vec::new(),
            Some(Value::Null),
        )
        .status(204),
        Step::json(
            "POST",
            "/v1/orders/ORD1/transactions",
            Some(&"add-1".parse()?),
            json!({"payments":[card("master",1,"fixture-replacement")]}),
            json!({"payments":[{"id":"PAY1","amount":"1200.00","status":"created",
                "payment_method":{"id":"master","type":"credit_card","installments":1}}]}),
        )
        .status(201),
        Step::post(
            "/v1/orders/ORD1/process",
            &"process-1".parse()?,
            Vec::new(),
            Some(paid(1)),
        ),
        Step::get("/v1/orders/ORD1", paid(1)),
        Step::post(
            "/v1/orders/ORD1/refund",
            &"full-1".parse()?,
            Vec::new(),
            Some(refund(1, "1200.00")),
        ),
        Step::get("/v1/orders/ORD1", refund(1, "1200.00")),
        Step::get("/v1/orders/ORD2", hold),
        Step::post(
            "/v1/orders/ORD2/capture",
            &"capture-2".parse()?,
            Vec::new(),
            Some(json!({})),
        )
        .status(503),
        Step::get("/v1/orders/ORD2", paid(2)),
        Step::json(
            "POST",
            "/v1/orders/ORD2/refund",
            Some(&"partial-2".parse()?),
            json!({"transactions":[{"id":"PAY2","amount":"100.00"}]}),
            refund(2, "100.00"),
        ),
        Step::get("/v1/orders/ORD2", refund(2, "100.00")),
        Step::get(
            "/v1/orders?external_reference=card-3&page=1&page_size=2",
            json!({"data":[{"id":"ORD3","external_reference":"card-3"}],
            "paging":{"total":"1","total_pages":"1","offset":"0","limit":"2"}}),
        ),
        Step::get("/v1/orders/ORD3", paid(3)),
        Step::json(
            "POST",
            "/v1/orders/ORD3/refund",
            Some(&"split-3".parse()?),
            json!({"splits":[{"receiver_id":"51"}]}),
            refund(3, "400.00"),
        ),
        Step::get("/v1/orders/ORD3", refund(3, "400.00")),
    ])
}
