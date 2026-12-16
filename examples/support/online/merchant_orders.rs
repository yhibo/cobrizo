//! Synthetic preference, hosted checkout receipt and separate unpaid sale.
use crate::server::Step;
use cobrizo::Error;
use serde_json::json;

pub(super) fn steps() -> Result<Vec<Step>, Error> {
    let search = concat!(
        "/merchant_orders/search?application_id=43&external_reference=hosted-1",
        "&limit=2&offset=0&preference_id=PREF1&site_id=MLA"
    );
    let cart = json!({"external_reference":"hosted-1","items":[
        {"id":"A5","title":"Notebook","quantity":2,"currency_id":"ARS","unit_price":600}
    ]});
    let hit = json!({"id":"PREF1","external_reference":"hosted-1","collector_id":42,
        "site_id":"MLA","client_id":"43","live_mode":false});
    let mut preference = hit.clone();
    preference["items"] = cart["items"].clone();
    let mut wrapped = preference.clone();
    wrapped["additional_info"] = json!("Gift wrap");
    let direct = json!({"external_reference":"direct-2","collector":{"id":42},"site_id":"MLA",
        "items":[{"title":"Pen","quantity":1,"currency_id":"ARS","unit_price":300}]
    });
    let opened = json!({"id":502,"is_test":true,"status":"opened","site_id":"MLA","collector":{"id":42},
        "external_reference":"direct-2","paid_amount":0,"total_amount":300});
    let mut pickup = opened.clone();
    pickup["additional_info"] = json!("Store pickup");
    Ok(vec![
        Step::post(
            "/checkout/preferences",
            &"local-hosted-1".parse()?,
            cart.to_string().into_bytes(),
            None,
        )
        .json_body(),
        Step::get(
            "/checkout/preferences/search?external_reference=hosted-1&limit=2&offset=0",
            json!({"paging":{"total":1,"limit":2,"offset":0},"elements":[hit]}),
        ),
        Step::get("/checkout/preferences/PREF1", preference),
        Step::json(
            "PUT",
            "/checkout/preferences/PREF1",
            Some(&"local-wrap-1".parse()?),
            json!({"additional_info":"Gift wrap"}),
            wrapped,
        ),
        Step::get(search, json!({"total":0,"elements":null,"next_offset":0})),
        Step::get(
            search,
            json!({"total":1,"elements":[{"id":501,"is_test":true,"preference_id":"PREF1"}]}),
        ),
        Step::get(
            "/merchant_orders/501",
            json!({
                "id":501,"preference_id":"PREF1","is_test":true,"status":"closed","cancelled":false,
                "application_id":"43","site_id":"MLA","external_reference":"hosted-1","collector":{"id":42},
                "payer":{"id":44},"paid_amount":1200,"total_amount":1200,"refunded_amount":0,
                "payments":[{"id":701,"status":"approved","currency_id":"ARS","transaction_amount":1200,"amount_refunded":0}]
            }),
        ),
        Step::get(
            "/v1/payments/701",
            json!({
                "id":701,"collector_id":42,"payer":{"id":"44"},"live_mode":false,"external_reference":"hosted-1",
                "order":{"type":"mercadopago","id":"501"},"status":"approved","captured":true,
                "transaction_amount":1200,"transaction_amount_refunded":0,"currency_id":"ARS"
            }),
        ),
        Step::json(
            "POST",
            "/merchant_orders",
            Some(&"local-direct-2".parse()?),
            direct,
            opened,
        )
        .status(201),
        Step::json(
            "PUT",
            "/merchant_orders/502",
            Some(&"local-pickup-2".parse()?),
            json!({"additional_info":"Store pickup"}),
            pickup,
        ),
    ])
}
