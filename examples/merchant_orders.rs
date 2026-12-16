//! Two independent integrations on loopback. A hosted checkout already has a
//! Merchant Order when the simulated buyer pays. This sale requires the
//! registered buyer saved by the shop. A guest checkout may lack a payer ID.
//! The last example creates a separate, unpaid Merchant Order explicitly.
//! Fixed idempotency keys are local fixtures. Persist one key per write.
#[path = "support/online/merchant_orders.rs"]
mod fixture;
#[path = "support/server.rs"]
pub mod server;

use cobrizo::{Client, Field, Id, NumberAmount, merchant_order, preference};

type Result<T = ()> = std::result::Result<T, Box<dyn std::error::Error>>;

fn cents(value: Option<&NumberAmount>) -> Option<u64> {
    value?.to_minor_units(2)
}

fn check_preference(receipt: &preference::PreferenceResponse, id: &Id) -> Result {
    let Some([item]) = receipt.items.as_deref() else {
        return Err("expected a one-item cart".into());
    };
    if &receipt.id != id
        || receipt.live_mode != Some(false)
        || receipt.external_reference.as_deref() != Some("hosted-1")
        || receipt.client_id.as_deref() != Some("43")
        || receipt.collector_id != Some(42)
        || receipt.site_id.as_deref() != Some("MLA")
        || item.id.as_ref().map(Id::as_str) != Some("A5")
        || item.quantity != Some(2)
        || item.currency_id.as_ref().map(|c| c.as_str()) != Some("ARS")
        || cents(item.unit_price.as_ref()) != Some(60_000)
    {
        return Err("preference differs from the saved cart".into());
    }
    Ok(())
}

async fn recover_preference(client: &Client) -> Result<Id> {
    let preferences = client.preference();
    let cart = preference::Create {
        external_reference: Some("hosted-1".into()),
        items: Some(vec![preference::Items {
            id: Some("A5".parse()?),
            title: Some("Notebook".into()),
            currency_id: Some("ARS".parse()?),
            quantity: Some(2),
            unit_price: Some("600".parse()?),
            ..Default::default()
        }]),
        ..Default::default()
    };
    // The simulator receives this POST and drops the connection before replying.
    let id = match preferences.create(&cart, &"local-hosted-1".parse()?).await {
        Ok(receipt) => {
            check_preference(&receipt, &receipt.id)?;
            receipt.id
        }
        Err(error) if error.is_indeterminate() => {
            // Search only covers a limited time window. Never repeat creation
            // based on an empty, incomplete or ambiguous result.
            let page = preferences
                .search(&preference::Search {
                    external_reference: cart.external_reference.clone(),
                    limit: Some(2),
                    ..Default::default()
                })
                .await?;
            let hit = page.single_result().ok_or("ambiguous preference search")?;
            if hit.live_mode != Some(false)
                || hit.external_reference != cart.external_reference
                || hit.client_id.as_deref() != Some("43")
                || hit.collector_id != Some(42)
                || hit.site_id.as_deref() != Some("MLA")
            {
                return Err("unexpected preference candidate".into());
            }
            hit.id.clone().ok_or("missing preference ID")?
        }
        Err(error) => return Err(error.into()),
    };

    let saved = preferences.get(&id).await?;
    check_preference(&saved, &id)?;
    let patch = preference::Update {
        additional_info: Field::Value("Gift wrap".into()),
        ..Default::default()
    };
    let updated = preferences
        .update(&id, &patch, &"local-wrap-1".parse()?)
        .await?;
    check_preference(&updated, &id)?;
    if updated.additional_info.as_deref() != Some("Gift wrap") {
        return Err("preference update unconfirmed".into());
    }
    Ok(id)
}

// This test fixture requires a positive order flag and rejects conflicts on
// any reported payment. The standalone payment still needs its own GET.
fn test_order(order: &merchant_order::MerchantOrderResponse) -> bool {
    order.is_test == Some(true)
        && order.live_mode != Some(true)
        && order.payments.as_ref().is_none_or(|payments| {
            payments
                .iter()
                .all(|p| p.live_mode != Some(true) && p.is_test != Some(false))
        })
}

fn hosted_search(preference_id: &Id) -> merchant_order::Search {
    merchant_order::Search {
        preference_id: Some(preference_id.as_str().into()),
        application_id: Some("43".into()),
        external_reference: Some("hosted-1".into()),
        site_id: Some("MLA".into()),
        limit: Some(2),
        offset: Some(0),
        ..Default::default()
    }
}

// An empty first page only describes this lookup. It cannot authorize
// another POST, cancellation or fulfillment.
fn reports_zero_matches(page: &merchant_order::MerchantOrderSearchResultsPage) -> bool {
    page.total == Some(0)
        && page.elements.as_ref().is_none_or(Vec::is_empty)
        && page.next_offset.is_none_or(|offset| offset == 0)
}

// Search can return a summary. Reject any conflicting identity before
// following its ID, then require the complete identity on the direct GET.
fn matching_candidate<'a>(
    page: &'a merchant_order::MerchantOrderSearchResultsPage,
    preference_id: &Id,
    registered_buyer: u64,
) -> Result<&'a merchant_order::MerchantOrderResponse> {
    let Some([candidate]) = page.elements.as_deref() else {
        return Err("missing or ambiguous Merchant Order".into());
    };
    if page.total != Some(1)
        || !test_order(candidate)
        || candidate.preference_id.as_deref() != Some(preference_id.as_str())
        || candidate
            .application_id
            .as_deref()
            .is_some_and(|s| s != "43")
        || candidate.site_id.as_deref().is_some_and(|s| s != "MLA")
        || candidate
            .external_reference
            .as_deref()
            .is_some_and(|s| s != "hosted-1")
        || candidate
            .collector
            .as_ref()
            .and_then(|c| c.id)
            .is_some_and(|id| id != 42)
        || candidate
            .payer
            .as_ref()
            .and_then(|p| p.id)
            .is_some_and(|id| id != registered_buyer)
    {
        return Err("unexpected Merchant Order search result".into());
    }
    Ok(candidate)
}

async fn reconcile_hosted_sale(
    client: &Client,
    preference_id: &Id,
    registered_buyer: u64,
) -> Result {
    if matches!(registered_buyer, 0 | 42) {
        return Err("expected a registered buyer distinct from the seller".into());
    }
    let orders = client.merchant_order();
    let page = orders.search(&hosted_search(preference_id)).await?;
    let candidate = matching_candidate(&page, preference_id, registered_buyer)?;
    let order = orders.get(&candidate.id).await?;
    let Some([leg]) = order.payments.as_deref() else {
        return Err("this example requires one payment".into());
    };
    if order.id != candidate.id
        || !test_order(&order)
        || order.preference_id != candidate.preference_id
        || order.application_id.as_deref() != Some("43")
        || order.collector.as_ref().and_then(|c| c.id) != Some(42)
        || order.payer.as_ref().and_then(|p| p.id) != Some(registered_buyer)
        || order.site_id.as_deref() != Some("MLA")
        || order.external_reference.as_deref() != Some("hosted-1")
        || order.cancelled != Some(false)
        || order.status.as_deref() != Some("closed")
        || order.order_status.as_deref().is_some_and(|s| s != "paid")
        || cents(order.total_amount.as_ref()) != Some(120_000)
        || cents(order.paid_amount.as_ref()) != Some(120_000)
        || cents(order.refunded_amount.as_ref()) != Some(0)
        || leg.status.as_deref() != Some("approved")
        || leg.currency_id.as_ref().map(|c| c.as_str()) != Some("ARS")
        || cents(leg.transaction_amount.as_ref()) != Some(120_000)
        || cents(leg.amount_refunded.as_ref()) != Some(0)
    {
        return Err("reconcile the Merchant Order".into());
    }
    // Read the actual payment. Browser navigation cannot establish settlement.
    let id = leg.id.ok_or("missing payment ID")?.to_string().parse()?;
    let payment = client.payment().get(&id).await?;
    if payment.id != id
        || payment.live_mode != Some(false)
        || payment.order.as_ref().is_none_or(|o| {
            o.id.as_ref() != Some(&order.id)
                || o.kind.as_deref().is_some_and(|k| k != "mercadopago")
        })
        || payment.refunds.as_ref().is_some_and(|r| !r.is_empty())
        || payment.collector_id != Some(42)
        || payment
            .payer
            .as_ref()
            .and_then(|p| p.id.as_ref())
            .is_none_or(|id| id.as_str() != registered_buyer.to_string())
        || payment.external_reference != order.external_reference
        || payment.status != leg.status
        || payment.captured != Some(true)
        || payment.currency_id != leg.currency_id
        || cents(payment.transaction_amount.as_ref()) != Some(120_000)
        || cents(payment.transaction_amount_refunded.as_ref()) != Some(0)
    {
        return Err("payment and Merchant Order disagree".into());
    }
    Ok(())
}

async fn separate_merchant_order(client: &Client) -> Result {
    let orders = client.merchant_order();
    let draft = merchant_order::Create {
        external_reference: Some("direct-2".into()),
        collector: Some(merchant_order::Collector { id: Some(42) }),
        site_id: Some("MLA".into()),
        items: Some(vec![merchant_order::MerchantOrderItemRequest {
            title: Some("Pen".into()),
            quantity: Some(1),
            currency_id: Some("ARS".parse()?),
            unit_price: Some("300".parse()?),
            ..Default::default()
        }]),
        ..Default::default()
    };
    let opened = orders.create(&draft, &"local-direct-2".parse()?).await?;
    let matches_draft = |order: &merchant_order::MerchantOrderResponse| {
        test_order(order)
            && order.external_reference == draft.external_reference
            && order.collector.as_ref().and_then(|c| c.id) == Some(42)
            && order.site_id == draft.site_id
            && order.status.as_deref() == Some("opened")
            && cents(order.total_amount.as_ref()) == Some(30_000)
            && cents(order.paid_amount.as_ref()) == Some(0)
    };
    if !matches_draft(&opened) {
        return Err("unexpected new Merchant Order".into());
    }
    let change = merchant_order::Update {
        additional_info: Field::Value("Store pickup".into()),
        ..Default::default()
    };
    let updated = orders
        .update(&opened.id, &change, &"local-pickup-2".parse()?)
        .await?;
    if updated.id != opened.id
        || !matches_draft(&updated)
        || updated.additional_info.as_deref() != Some("Store pickup")
    {
        return Err("Merchant Order update unconfirmed".into());
    }
    Ok(())
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result {
    let (client, server) = server::simulate(fixture::steps()?).await?;
    // The shop already knows this buyer's Mercado Pago ID before checkout.
    let registered_buyer = 44;
    let preference_id = recover_preference(&client).await?;
    let before = client
        .merchant_order()
        .search(&hosted_search(&preference_id))
        .await?;
    if !reports_zero_matches(&before) {
        return Err("unexpected Merchant Orders page before checkout".into());
    }
    // The simulator advances to a later payment event. A real shop would
    // wait for a verified notification or a scheduled reconciliation.
    reconcile_hosted_sale(&client, &preference_id, registered_buyer).await?;
    separate_merchant_order(&client).await?;
    server.await??;
    println!(
        "Recovered a local preference, observed zero matches, reconciled a later payment and updated a separate unpaid Merchant Order."
    );
    Ok(())
}

#[test]
fn reconcile_a_registered_buyer_and_update_a_separate_unpaid_order() -> Result {
    main()
}

#[test]
fn zero_matches_requires_an_explicit_count_and_no_conflicts() {
    use serde_json::json;
    let check = |json| reports_zero_matches(&serde_json::from_value(json).unwrap());
    assert!(check(json!({"total":0,"elements":null,"next_offset":0})));
    assert!(check(json!({"total":0,"elements":[]})));
    assert!(!check(json!({"elements":null})));
    assert!(!check(json!({"total":1,"elements":[]})));
    assert!(!check(json!({"total":0,"elements":[{"id":501}]})));
    assert!(!check(json!({"total":0,"elements":null,"next_offset":2})));
}

#[test]
fn a_test_merchant_order_must_not_mask_a_conflicting_payment() {
    let check = |json| test_order(&serde_json::from_value(json).unwrap());
    let order = serde_json::json!({"id": 1, "is_test":true, "payments":[{"id":2},{"id":3}]});
    assert!(check(order.clone()));
    for (field, value) in [("is_test", false), ("live_mode", true)] {
        let mut conflict = order.clone();
        conflict[field] = value.into();
        assert!(!check(conflict));
        let mut conflict = order.clone();
        conflict["payments"][1][field] = value.into();
        assert!(!check(conflict));
    }
    assert!(!check(serde_json::json!({"id":1,"live_mode":false})));
}

#[test]
fn only_one_consistent_candidate_can_supply_an_order_id() {
    use serde_json::json;
    let id = "PREF1".parse().unwrap();
    let accepts = |json| {
        let page = serde_json::from_value(json).unwrap();
        matching_candidate(&page, &id, 44).is_ok()
    };
    let row = json!({"id":501,"is_test":true,"preference_id":"PREF1","application_id":"43",
        "site_id":"MLA","external_reference":"hosted-1","collector":{"id":42},"payer":{"id":44}});
    assert!(accepts(json!({"total":1,"elements":[row]})));
    assert!(!accepts(json!({"total":0,"elements":null})));
    assert!(!accepts(json!({"total":2,"elements":[row]})));
    assert!(!accepts(json!({"total":1,"elements":[row,row]})));
    for (key, other) in [
        ("preference_id", json!("PREF2")),
        ("application_id", json!("99")),
        ("site_id", json!("MLB")),
        ("external_reference", json!("hosted-2")),
        ("collector", json!({"id":99})),
        ("payer", json!({"id":99})),
    ] {
        let mut conflict = row.clone();
        conflict[key] = other;
        assert!(!accepts(json!({"total":1,"elements":[conflict]})), "{key}");
    }
}
