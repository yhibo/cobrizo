//! Recover a missing QR order ID after a lost reply, without a second write.
pub mod support;

use cobrizo::{
    Amount, Client, Id, IdempotencyKey,
    order::{OrderSearchResponse, Search},
    qr::{CreateOrder, Item, Mode, Order},
};
use serde_json::{Value, json};
use support::{Result, SALE, Sale, Step, cents, order_fixture, simulate};

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    let item = Item::new("Sample", "24.99".parse()?, 2, "unit");
    let draft = CreateOrder::new(SALE.reference, SALE.register, Mode::Dynamic, vec![item])?;
    draft.validate()?;
    if cents(draft.total_amount()) != Some(SALE.total_cents) {
        return Err("draft and expected sale amounts differ".into());
    }
    // Stand-in for a durable record written before dispatch. Save the exact bytes,
    // unique key, sale context and UTC window together. Never log the record.
    let key: IdempotencyKey = "65eb6168-a8da-4ff1-b9de-73456868bfaf".parse()?;
    let body = serde_json::to_vec(&draft)?;
    let (client, server) = simulate(vec![
        Step::post("/v1/orders", &key, body, None),
        Step::get(SEARCH_PATH, search_fixture()),
        Step::get("/v1/orders/ORD1", order_fixture()),
    ])
    .await?;

    // The simulator consumes the whole POST and closes before sending headers.
    match client.qr().create(&draft, &key).await {
        Err(error) if error.is_indeterminate() => {}
        Err(error) => return Err(error.into()),
        Ok(_) => return Err("expected the simulator to drop the create reply".into()),
    }

    let recovered = recover(&client, &SALE, WINDOW).await?;
    // Save the returned order and payment IDs together before further work.
    let Some((_order_id, _payment_id)) = recovered else {
        return Err("creation unresolved, keep the original intent for review".into());
    };
    server.await??;
    println!("Recovered one pending QR order after a lost reply. No second POST.");
    Ok(())
}

// A lookup failure, ambiguity or mismatched GET leaves the write unresolved.
// If the order ID is already known, skip search and read that ID directly.
async fn recover(
    client: &Client,
    sale: &Sale<'_>,
    (begin, end): (&str, &str),
) -> Result<Option<(Id, Id)>> {
    let page = client
        .order()
        .search(&Search {
            begin_date: Some(begin.into()),
            end_date: Some(end.into()),
            external_reference: Some(sale.reference.into()),
            offset: Some(0),
            limit: Some(30),
            ..Search::default()
        })
        .await?;
    let Some((order_id, payment_id)) = candidate(&page, sale) else {
        return Ok(None);
    };
    let current = client.qr().get(order_id).await?;
    Ok(pending(sale, &current, order_id, payment_id).then(|| (current.id, payment_id.clone())))
}

fn candidate<'a>(page: &'a OrderSearchResponse, sale: &Sale<'_>) -> Option<(&'a Id, &'a Id)> {
    let paging = page.paging.as_ref()?;
    let [order] = page.data.as_deref()? else {
        return None;
    };
    let transactions = order.transactions.as_ref()?;
    let [payment] = transactions.payments.as_deref()? else {
        return None;
    };
    let qr = order.config.as_ref()?.qr.as_ref()?;
    let app = order.integration_data.as_ref()?.application_id.as_ref()?;
    // A later GET can be stale. Reject contradictory evidence on either read.
    (!order.reports_live_mode()
        && paging.total.as_deref()? == "1"
        && paging.total_pages.as_deref()? == "1"
        && paging.offset.as_deref()? == "0"
        && paging.limit.as_deref()? == "30"
        && order.kind.as_deref()? == "qr"
        && order.external_reference.as_deref()? == sale.reference
        && order.user_id.as_ref()?.as_str() == sale.seller
        && app.as_str() == sale.application
        && qr.external_pos_id.as_deref()? == sale.register
        && qr.mode.as_deref()? == "dynamic"
        && order.country_code.as_deref()? == "ARG"
        && order.currency.as_ref()?.as_str() == "ARS"
        && order.discounts.is_none()
        && payment.discounts.as_ref().is_none_or(Vec::is_empty)
        && cents(order.total_amount.as_ref()?)? == sale.total_cents
        && cents(payment.amount.as_ref()?)? == sale.total_cents
        && transactions.refunds.as_ref().is_none_or(Vec::is_empty)
        && unpaid(
            (order.status.as_deref(), order.status_detail.as_deref()),
            (payment.status.as_deref(), payment.status_detail.as_deref()),
            [
                &order.total_paid_amount,
                &payment.paid_amount,
                &payment.refunded_amount,
            ],
        ))
    .then_some((&order.id, payment.id.as_ref()?))
}

// Only handle the initial unpaid state. Route all other states to reconciliation.
fn pending(sale: &Sale<'_>, order: &Order, id: &Id, payment_id: &Id) -> bool {
    let Some(payment) = sale.payment(order, id, payment_id) else {
        return false;
    };
    order.transactions.refunds.is_empty()
        && unpaid(
            (Some(&order.status), order.status_detail.as_deref()),
            (Some(&payment.status), payment.status_detail.as_deref()),
            [
                &order.total_paid_amount,
                &payment.paid_amount,
                &payment.refunded_amount,
            ],
        )
}

fn unpaid(
    order: (Option<&str>, Option<&str>),
    payment: (Option<&str>, Option<&str>),
    amounts: [&Option<Amount>; 3],
) -> bool {
    order == (Some("created"), Some("created"))
        && matches!(
            payment,
            (Some("created"), Some("created" | "ready_to_process"))
        )
        && amounts.into_iter().flatten().all(|a| cents(a) == Some(0))
}

// Fixed timestamps belong to the simulated clock only.
const WINDOW: (&str, &str) = ("2026-01-15T12:00:00Z", "2026-01-15T12:05:00Z");
const SEARCH_PATH: &str = "/v1/orders?begin_date=2026-01-15T12%3A00%3A00Z\
    &end_date=2026-01-15T12%3A05%3A00Z&external_reference=sample_42&limit=30&offset=0";

fn search_fixture() -> Value {
    json!({
        "data":[order_fixture()],
        "paging":{"total":"1","offset":"0","limit":"30","total_pages":"1"}
    })
}

#[cfg(test)]
mod tests {
    use super::{
        SALE, SEARCH_PATH, Step, WINDOW, candidate, order_fixture, pending, recover,
        search_fixture, simulate,
    };
    use serde_json::{from_value, json};

    #[test]
    fn lost_reply_recovers_one_unpaid_order() -> super::Result<()> {
        super::main()
    }

    #[tokio::test]
    async fn empty_search_keeps_the_lost_write_unresolved() -> super::Result<()> {
        let page = json!({
            "data": [],
            "paging": {"total":"0","offset":"0","limit":"30","total_pages":"0"}
        });
        let (client, server) = simulate(vec![Step::get(SEARCH_PATH, page)]).await?;
        assert_eq!(recover(&client, &SALE, WINDOW).await?, None);
        server.await??;
        Ok(())
    }

    #[tokio::test]
    async fn a_different_page_size_stops_before_the_order_lookup() -> super::Result<()> {
        for limit in ["1", "31", "+30", "030"] {
            let mut page = search_fixture();
            page["paging"]["limit"] = json!(limit);
            let (client, server) = simulate(vec![Step::get(SEARCH_PATH, page)]).await?;
            assert!(recover(&client, &SALE, WINDOW).await?.is_none(), "{limit}");
            server.await??;
        }
        Ok(())
    }

    #[tokio::test]
    async fn live_search_result_stops_before_the_order_lookup() -> super::Result<()> {
        for path in [
            "/data/0/live_mode",
            "/data/0/transactions/payments/0/live_mode",
        ] {
            let mut page = search_fixture();
            *page.pointer_mut(path).unwrap() = json!(true);
            let (client, server) = simulate(vec![Step::get(SEARCH_PATH, page)]).await?;
            assert!(recover(&client, &SALE, WINDOW).await?.is_none(), "{path}");
            server.await??;
        }
        Ok(())
    }

    #[test]
    fn ambiguous_or_incomplete_search_cannot_select_an_order() {
        for (path, value) in [
            ("/data", json!([])),
            ("/data", json!([order_fixture(), order_fixture()])),
            ("/paging", json!(null)),
            ("/paging/total", json!("2")),
            ("/paging/total_pages", json!("2")),
            ("/paging/offset", json!("1")),
            ("/paging/limit", json!("0")),
            ("/data/0/external_reference", json!("unrelated")),
            ("/data/0/user_id", json!("other")),
            ("/data/0/status", json!("processed")),
            ("/data/0/status_detail", json!("refunded")),
            ("/data/0/total_amount", json!("50.00")),
            ("/data/0/config/qr/external_pos_id", json!("OTHER")),
            ("/data/0/transactions/payments/0/status", json!("processed")),
            (
                "/data/0/transactions/payments/0/status_detail",
                json!("accredited"),
            ),
            ("/data/0/transactions/payments", json!([])),
        ] {
            let mut page = search_fixture();
            *page.pointer_mut(path).unwrap() = value;
            assert!(
                candidate(&from_value(page).unwrap(), &SALE).is_none(),
                "{path}"
            );
        }
    }

    #[test]
    fn recheck_identity_and_pending_state_on_the_direct_read() {
        let id = "ORD1".parse().unwrap();
        let payment = "PAY1".parse().unwrap();
        for (path, value) in [
            ("/id", json!("ORD2")),
            ("/live_mode", json!(true)),
            ("/transactions/payments/0/live_mode", json!(true)),
            ("/integration_data/application_id", json!("other")),
            ("/config/qr/external_pos_id", json!("other")),
            ("/currency", json!("USD")),
            ("/total_amount", json!("49.99")),
            ("/status_detail", json!("unknown")),
            ("/transactions/payments/0/id", json!("PAY2")),
            (
                "/transactions/payments/0/status_detail",
                json!("accredited"),
            ),
            ("/transactions/payments/0/amount", json!("49.981")),
        ] {
            let mut order = order_fixture();
            *order.pointer_mut(path).unwrap() = value;
            assert!(
                !pending(&SALE, &from_value(order).unwrap(), &id, &payment),
                "{path}"
            );
        }
        let mut order = order_fixture();
        order["transactions"]["payments"][0]["status_detail"] = json!("created");
        assert!(
            pending(&SALE, &from_value(order.clone()).unwrap(), &id, &payment),
            "also accept created"
        );
        order["total_paid_amount"] = json!("0.01");
        assert!(
            !pending(&SALE, &from_value(order).unwrap(), &id, &payment),
            "unexpected funds"
        );
    }
}
