//! Hosted Checkout Pro on loopback. The merchant owns the sale record and
//! fulfillment policy. These synthetic sales allow only one full ARS payment.
//! Only the Preferences sale requires a specific registered buyer.
mod common;
#[path = "common/sequence.rs"]
mod sequence;

use cobrizo::{
    Amount, Id, NumberAmount,
    merchant_order::{self, MerchantOrderResponse},
    order, payment, preference,
    webhook::{Delivery, Notification},
};
use serde_json::{Value, json};
use std::{
    collections::HashSet,
    time::{Duration, UNIX_EPOCH},
};

const REFERENCE: &str = "sale-100";
const CENTS: u64 = 250_100;
const SELLER: u64 = 1001;
const APP: &str = "1002";
const REGISTERED_BUYER: u64 = 1003;

// Independently signed with Python hmac.digest as described in docs/notifications.md.
const PAYMENT: &str =
    "ts=1742505638683,v1=1121e5301b48d810da2008b4a46994b426cc36dce19a7bd8ff3fc79b228f36c5";
const ORDER: &str =
    "ts=1742505638683,v1=45390e10e9566271986f871c2e8970b957adebed9b579325455ff4284364d04d";

fn verified_id(signature: &str, query_id: &str, body: &[u8], expected_topic: &str) -> Option<Id> {
    let received = UNIX_EPOCH + Duration::from_millis(1_742_505_638_683);
    let manifest = Delivery::from_values(&[signature], &["Req-7"], &[query_id])
        .ok()?
        .verify_at(b"public-vector", received, Duration::from_secs(60))
        .ok()?;
    let notice = Notification::parse(body).ok()?;
    // The signed manifest does not authenticate the body or pick our API client.
    if notice.topic != expected_topic || !manifest.matches_resource_id(&notice.resource_id) {
        return None;
    }
    notice.resource_id.parse().ok()
}

fn approved(payment: &payment::PaymentResponse, id: &Id) -> bool {
    let cents = |n: &NumberAmount| n.to_minor_units(2);
    payment.id == *id
        && payment.live_mode == Some(false)
        && payment.status.as_deref() == Some("approved")
        && matches!(payment.status_detail.as_deref(), None | Some("accredited"))
        && payment.captured == Some(true)
        && payment.refunds.as_ref().is_none_or(Vec::is_empty)
        && payment.collector_id == Some(SELLER)
        && payment
            .payer
            .as_ref()
            .and_then(|p| p.id.as_ref())
            .is_some_and(|id| id.as_str() == REGISTERED_BUYER.to_string())
        && payment.external_reference.as_deref() == Some(REFERENCE)
        && payment.currency_id.as_ref().map(|c| c.as_str()) == Some("ARS")
        && payment.transaction_amount.as_ref().and_then(cents) == Some(CENTS)
        && payment
            .transaction_details
            .as_ref()
            .and_then(|d| d.total_paid_amount.as_ref())
            .is_none_or(|n| cents(n) == Some(CENTS))
        && payment.transaction_amount_refunded.as_ref().and_then(cents) == Some(0)
}

// This fixture requires exactly one full payment. A zero at one level
// cannot resolve a missing or conflicting refund balance at another.
fn matches_merchant_order(
    order: &MerchantOrderResponse,
    order_id: &Id,
    preference_id: &Id,
    payment_id: &Id,
) -> bool {
    let Some([part]) = order.payments.as_deref() else {
        return false;
    };
    let cents = |n: &NumberAmount| n.to_minor_units(2);
    order.id == *order_id
        && order.is_test == Some(true)
        && order.live_mode != Some(true)
        && order.application_id.as_deref() == Some(APP)
        && order.preference_id.as_deref() == Some(preference_id.as_str())
        && order.collector.as_ref().and_then(|c| c.id) == Some(SELLER)
        && order.payer.as_ref().and_then(|p| p.id) == Some(REGISTERED_BUYER)
        && order.site_id.as_deref() == Some("MLA")
        && order.external_reference.as_deref() == Some(REFERENCE)
        && order.status.as_deref() == Some("closed")
        && order.order_status.as_deref().is_none_or(|s| s == "paid")
        && order.cancelled == Some(false)
        && order.refunded_amount.as_ref().and_then(cents) == Some(0)
        && order.total_amount.as_ref().and_then(cents) == Some(CENTS)
        && order.paid_amount.as_ref().and_then(cents) == Some(CENTS)
        && part.live_mode != Some(true)
        && part.is_test != Some(false)
        && part
            .id
            .is_some_and(|id| id.to_string() == payment_id.as_str())
        && part.status.as_deref() == Some("approved")
        && matches!(part.status_detail.as_deref(), None | Some("accredited"))
        && matches!(part.status_details.as_deref(), None | Some("accredited"))
        && part.currency_id.as_ref().map(|c| c.as_str()) == Some("ARS")
        && part.transaction_amount.as_ref().and_then(cents) == Some(CENTS)
        && part
            .total_paid_amount
            .as_ref()
            .is_none_or(|n| cents(n) == Some(CENTS))
        && part.amount_refunded.as_ref().and_then(cents) == Some(0)
}

fn merchant_receipt() -> Value {
    json!({"id":501,"is_test":true,"preference_id":"pref-101","application_id":APP,
        "site_id":"MLA","status":"closed","canceled":false,"external_reference":REFERENCE,
        "payer":{"id":1003},
        "collector":{"id":SELLER},"total_amount":2501,"paid_amount":2501,"refunded_amount":0,
        "payments":[{"id":701,"transaction_amount":2501,"currency_id":"ARS",
            "status":"approved","amount_refunded":0}]})
}

fn approved_order_id<'a>(payment: &'a payment::PaymentResponse, id: &Id) -> Option<&'a Id> {
    let link = payment.order.as_ref()?;
    if !approved(payment, id) || link.kind.as_deref().is_some_and(|k| k != "mercadopago") {
        return None;
    }
    link.id.as_ref()
}

fn can_fulfill(payment: Value, order: Value) -> bool {
    let id = "701".parse().unwrap();
    let preference = "pref-101".parse().unwrap();
    let payment = serde_json::from_value(payment).unwrap();
    let order = serde_json::from_value(order).unwrap();
    approved_order_id(&payment, &id)
        .is_some_and(|order_id| matches_merchant_order(&order, order_id, &preference, &id))
}

#[test]
fn an_approved_payment_needs_a_consistent_merchant_order_link_and_no_reversals() {
    for link in [
        Value::Null,
        json!({}),
        json!({"id":"999"}),
        json!({"id":"501","type":"other"}),
    ] {
        let mut payment = receipt();
        payment["order"] = link;
        assert!(!can_fulfill(payment, merchant_receipt()));
    }
    let mut payment = receipt();
    payment["refunds"] = json!([{"id":99, "amount": 1}]);
    assert!(!can_fulfill(payment, merchant_receipt()));
    let mut order = merchant_receipt();
    order["order_status"] = json!("payment_required");
    assert!(!can_fulfill(receipt(), order));
}

#[test]
fn a_test_payment_cannot_override_a_conflicting_merchant_order() {
    let allow = |order| can_fulfill(receipt(), order);
    assert!(allow(merchant_receipt()));
    for (key, flag) in [("live_mode", true), ("is_test", false)] {
        for pointer in ["", "/payments/0"] {
            let mut mismatch = merchant_receipt();
            mismatch.pointer_mut(pointer).unwrap()[key] = flag.into();
            assert!(!allow(mismatch));
        }
    }
    for (pointer, key) in [("", "refunded_amount"), ("/payments/0", "amount_refunded")] {
        let mut mismatch = merchant_receipt();
        mismatch.pointer_mut(pointer).unwrap()[key] = json!(1);
        assert!(!allow(mismatch.clone()));
        mismatch
            .pointer_mut(pointer)
            .unwrap()
            .as_object_mut()
            .unwrap()
            .remove(key);
        assert!(!allow(mismatch));
    }
    let mut missing = merchant_receipt();
    missing.as_object_mut().unwrap().remove("is_test");
    assert!(!allow(missing));
}

fn receipt() -> Value {
    json!({"id":701,"status":"approved","captured":true,"live_mode":false,
        "payer":{"id":"1003"},
        "collector_id":SELLER,"external_reference":REFERENCE,"currency_id":"ARS",
        "transaction_amount":2501,"transaction_amount_refunded":0,
        "order":{"type":"mercadopago","id":"501"}})
}

fn settled_receipts() -> (Value, Value) {
    let mut payment = receipt();
    payment["status_detail"] = json!("accredited");
    payment["transaction_details"] = json!({"total_paid_amount":2501});
    let mut order = merchant_receipt();
    order["order_status"] = json!("paid");
    order["payments"][0]["status_detail"] = json!("accredited");
    order["payments"][0]["total_paid_amount"] = json!(2501);
    (payment, order)
}

#[test]
fn fulfillment_requires_the_application_and_consistent_settlement_details() {
    let (payment, order) = settled_receipts();
    assert!(can_fulfill(payment, order));

    let mut missing = merchant_receipt();
    missing.as_object_mut().unwrap().remove("application_id");
    assert!(!can_fulfill(receipt(), missing));

    for app in [Value::Null, json!("1009")] {
        let mut other = merchant_receipt();
        other["application_id"] = app;
        assert!(!can_fulfill(receipt(), other));
    }

    for (field, value) in [
        ("status_detail", json!("partially_refunded")),
        ("status_details", json!("partially_refunded")),
        ("total_paid_amount", json!(2500)),
    ] {
        let (payment, mut order) = settled_receipts();
        order["payments"][0][field] = value;
        assert!(!can_fulfill(payment, order), "order {field}");
    }
}

#[test]
fn both_receipts_must_identify_the_registered_buyer_saved_with_the_sale() {
    assert!(can_fulfill(receipt(), merchant_receipt()));
    for (case, payer) in [
        ("seller as payer", json!({"id": SELLER})),
        ("different buyer", json!({"id": 1004})),
        ("missing ID", json!({})),
        ("null payer", Value::Null),
    ] {
        let mut payment = receipt();
        payment["payer"] = payer.clone();
        let mut order = merchant_receipt();
        order["payer"] = payer;
        assert!(
            !can_fulfill(payment.clone(), merchant_receipt()),
            "payment, {case}"
        );
        assert!(
            !can_fulfill(receipt(), order.clone()),
            "Merchant Order, {case}"
        );
        assert!(!can_fulfill(payment, order), "both receipts, {case}");
    }
}

fn assert_read(request: &common::Request, path: &str) {
    assert_eq!(request.method, "GET");
    assert_eq!(request.target, path);
    assert!(!request.headers.contains_key("x-idempotency-key"));
    assert!(request.body.is_empty());
}

fn assert_linked_test_purchase(
    preference: &Id,
    order: &MerchantOrderResponse,
    hit: &payment::PaymentSearchResult,
) {
    let Some([part]) = order.payments.as_deref() else {
        panic!("expected one linked payment");
    };
    assert_eq!(order.id.as_str(), "501");
    assert_eq!(order.preference_id.as_deref(), Some(preference.as_str()));
    assert!(order.application_id.is_none());
    assert_eq!(order.site_id.as_deref(), Some("MLA"));
    assert_eq!(order.is_test, Some(true));
    assert!(order.live_mode.is_none());
    assert_eq!(order.status.as_deref(), Some("closed"));
    assert_eq!(order.order_status.as_deref(), Some("paid"));
    assert_eq!(order.cancelled, Some(false));
    assert_eq!(order.external_reference.as_deref(), Some(REFERENCE));
    assert_eq!(order.collector.as_ref().and_then(|c| c.id), Some(SELLER));
    assert_eq!(
        order.payer.as_ref().and_then(|p| p.id),
        Some(REGISTERED_BUYER)
    );
    assert_eq!(part.id, Some(701));
    assert!(part.live_mode.is_none() && part.is_test.is_none());
    assert_eq!(part.status.as_deref(), Some("approved"));
    assert_eq!(part.status_detail.as_deref(), Some("accredited"));
    assert_eq!(part.currency_id.as_ref().map(|c| c.as_str()), Some("ARS"));

    let payment_id = hit.id.as_ref().expect("payment ID");
    assert_eq!(payment_id.as_str(), part.id.unwrap().to_string());
    let link = hit.order.as_ref().expect("Merchant Order link");
    assert_eq!(link.id.as_ref(), Some(&order.id));
    assert_eq!(link.kind.as_deref(), Some("mercadopago"));
    assert_eq!(hit.payment_method_id.as_deref(), Some("visa"));
    assert_eq!(hit.installments, Some(1));
    assert!(matches!(hit.refunds.as_deref(), Some([])));
    assert_eq!(hit.live_mode, Some(true));
    assert_eq!(hit.captured, Some(true));
    assert_eq!(hit.status, part.status);
    assert_eq!(hit.status_detail, part.status_detail);
    assert_eq!(hit.currency_id, part.currency_id);
    assert_eq!(hit.external_reference, order.external_reference);
    assert_eq!(
        hit.collector_id.as_ref().unwrap().as_str(),
        SELLER.to_string()
    );
    let buyer = hit
        .payer
        .as_ref()
        .and_then(|p| p.id.as_ref())
        .expect("registered buyer");
    assert_eq!(buyer.as_str(), REGISTERED_BUYER.to_string());
    let details = hit.transaction_details.as_ref().expect("payment details");
    for (amount, expected) in [
        (&order.total_amount, CENTS),
        (&order.paid_amount, CENTS),
        (&part.transaction_amount, CENTS),
        (&part.total_paid_amount, CENTS),
        (&hit.transaction_amount, CENTS),
        (&details.total_paid_amount, CENTS),
        (&order.refunded_amount, 0),
        (&part.amount_refunded, 0),
        (&hit.transaction_amount_refunded, 0),
    ] {
        assert_eq!(
            amount.as_ref().and_then(|n| n.to_minor_units(2)),
            Some(expected)
        );
    }

    // Matching IDs corroborate the test purchase. The application is unconfirmed
    // and the payment reports live mode. Stop before any lookup by ID or write.
    assert!(!matches_merchant_order(
        order, &order.id, preference, payment_id
    ));
}

#[tokio::test]
async fn conflicting_modes_allow_read_only_correlation_of_a_preference_purchase() {
    let (mut payment, mut order) = settled_receipts();
    order.as_object_mut().unwrap().remove("application_id");
    payment["payment_method_id"] = json!("visa");
    payment["installments"] = json!(1);
    payment["refunds"] = json!([]);
    payment["live_mode"] = json!(true);
    let empty = json!({"total":0,"next_offset":0,"elements":null});
    let orders = json!({"total":1,"elements":[order]});
    let payments = json!({"paging":{"total":1,"limit":2,"offset":0},"results":[payment]});
    let (client, listener) = common::listener();
    let task = tokio::spawn(sequence::serve(
        listener,
        vec![
            (200, empty.to_string()),
            (200, orders.to_string()),
            (200, payments.to_string()),
        ],
    ));

    let preference: Id = "pref-101".parse().unwrap();
    let orders = client.merchant_order();
    let by_preference = merchant_order::Search {
        preference_id: Some(preference.as_str().into()),
        limit: Some(2),
        ..Default::default()
    };
    let filtered = orders
        .search(&merchant_order::Search {
            application_id: Some(APP.into()),
            site_id: Some("MLA".into()),
            external_reference: Some(REFERENCE.into()),
            ..by_preference.clone()
        })
        .await
        .unwrap();
    assert_eq!(filtered.total, Some(0));
    assert_eq!(filtered.next_offset, Some(0));
    assert!(filtered.elements.is_none());

    // Zero matches describe only the first query. Broaden the read, never repeat creation.
    let page = orders.search(&by_preference).await.unwrap();
    assert_eq!(page.total, Some(1));
    let Some([order]) = page.elements.as_deref() else {
        panic!("expected one Merchant Order for the preference");
    };
    let hits = client
        .payment()
        .search(&payment::Search {
            external_reference: Some(REFERENCE.into()),
            limit: Some(2),
            ..Default::default()
        })
        .await
        .unwrap();
    assert_eq!(hits.paging.as_ref().and_then(|p| p.total), Some(1));
    let Some([hit]) = hits.results.as_deref() else {
        panic!("expected one payment for the sale reference");
    };
    assert_linked_test_purchase(&preference, order, hit);

    let requests = task.await.unwrap();
    assert_eq!(requests.len(), 3);
    assert_read(
        &requests[0],
        concat!(
            "/merchant_orders/search?application_id=1002&external_reference=sale-100",
            "&limit=2&offset=0&preference_id=pref-101&site_id=MLA"
        ),
    );
    assert_read(
        &requests[1],
        "/merchant_orders/search?limit=2&offset=0&preference_id=pref-101",
    );
    assert_read(
        &requests[2],
        "/v1/payments/search?external_reference=sale-100&limit=2&offset=0",
    );
}

#[tokio::test]
async fn preference_payment_and_merchant_order_gate_one_fulfillment() {
    let (client, listener) = common::listener();
    let mut pending = receipt();
    pending["status"] = json!("pending");
    let merchant = merchant_receipt();
    let created = json!({"id":"pref-101","collector_id":SELLER,"client_id":APP,
        "external_reference":REFERENCE,"site_id":"MLA",
        "init_point":"https://checkout.example.invalid/start?pref_id=pref-101",
        "sandbox_init_point":"https://legacy.example.invalid/start?pref_id=pref-101"});
    let task = tokio::spawn(sequence::serve(
        listener,
        vec![
            (201, created.to_string()),
            (200, pending.to_string()),
            (200, receipt().to_string()),
            (200, merchant.to_string()),
            (200, receipt().to_string()),
            (200, merchant.to_string()),
        ],
    ));

    let urls = preference::BackUrls {
        success: Some("https://example.invalid/done".into()),
        pending: Some("https://example.invalid/wait".into()),
        failure: Some("https://example.invalid/failed".into()),
    };
    let create = preference::Create {
        items: Some(vec![preference::Items {
            id: Some("NOTE-A5".parse().unwrap()),
            title: Some("Notebook".into()),
            quantity: Some(2),
            currency_id: Some("ARS".parse().unwrap()),
            unit_price: Some("1250.50".parse().unwrap()),
            ..Default::default()
        }]),
        auto_return: Some("approved".into()),
        back_urls: Some(urls),
        external_reference: Some(REFERENCE.into()),
        notification_url: Some("https://example.invalid/notifications".into()),
        ..Default::default()
    };
    let pref = client
        .preference()
        .create(&create, &"local-pref".parse().unwrap())
        .await
        .unwrap();
    assert_ne!(pref.live_mode, Some(true));
    assert_eq!(pref.client_id.as_deref(), Some(APP));
    assert_eq!(pref.collector_id, Some(SELLER));
    assert_eq!(pref.external_reference, create.external_reference);
    assert_eq!(pref.site_id.as_deref(), Some("MLA"));
    assert_eq!(pref.id.as_str(), "pref-101");
    assert_eq!(
        pref.init_point.as_deref(),
        Some("https://checkout.example.invalid/start?pref_id=pref-101")
    );
    assert!(!format!("{pref:?}").contains("checkout.example.invalid"));

    // Browser redirects never enter this path. A duplicate delivery may arrive
    // after a pending transition. In production persist an atomic unique sale key.
    let body = br#"{"type":"payment","data":{"id":701},"status":"approved"}"#;
    assert!(verified_id(PAYMENT, "702", body, "payment").is_none());
    assert!(
        verified_id(
            PAYMENT,
            "701",
            br#"{"type":"payment","data":{"id":702}}"#,
            "payment"
        )
        .is_none()
    );
    assert!(verified_id(PAYMENT, "701", body, "order").is_none());
    let mut fulfilled = HashSet::new();
    for attempt in 0..3 {
        let id = verified_id(PAYMENT, "701", body, "payment").unwrap();
        let payment = client.payment().get(&id).await.unwrap();
        let Some(order_id) = approved_order_id(&payment, &id) else {
            assert_eq!(attempt, 0);
            assert!(fulfilled.is_empty());
            continue;
        };
        let mo = client.merchant_order().get(order_id).await.unwrap();
        assert!(matches_merchant_order(&mo, order_id, &pref.id, &id));
        assert_eq!(fulfilled.insert(REFERENCE), attempt == 1);
    }
    assert_eq!(fulfilled.len(), 1);
    let requests = task.await.unwrap();
    assert_eq!(requests[0].method, "POST");
    assert_eq!(requests[0].target, "/checkout/preferences");
    assert_eq!(requests[0].headers["x-idempotency-key"], "local-pref");
    let sent: Value = serde_json::from_str(&requests[0].body).unwrap();
    assert_eq!(sent["items"][0]["unit_price"].to_string(), "1250.50");
    assert_eq!(sent["items"][0]["id"], "NOTE-A5");
    assert_eq!(sent["items"][0]["quantity"], 2);
    assert_eq!(sent["back_urls"]["success"], "https://example.invalid/done");
    assert_eq!(sent["auto_return"], "approved");
    assert_eq!(
        sent["notification_url"],
        "https://example.invalid/notifications"
    );
    for i in [1, 2, 4] {
        assert_read(&requests[i], "/v1/payments/701");
    }
    for i in [3, 5] {
        assert_read(&requests[i], "/merchant_orders/501");
    }
}

#[test]
fn approved_status_alone_does_not_release_an_order() {
    let id = "701".parse().unwrap();
    for (field, bad) in [
        ("id", json!(702)),
        ("live_mode", json!(true)),
        ("captured", json!(false)),
        ("external_reference", json!("another")),
        ("collector_id", json!(1009)),
        ("currency_id", json!("BRL")),
        ("transaction_amount", json!(2500)),
        ("transaction_details", json!({"total_paid_amount":2500})),
        ("status_detail", json!("partially_refunded")),
        ("transaction_amount_refunded", json!(1)),
        ("transaction_amount_refunded", Value::Null),
        ("status", json!("rejected")),
        ("status", json!("refunded")),
        ("status", json!("future")),
    ] {
        let mut data = receipt();
        data[field] = bad;
        assert!(
            !approved(&serde_json::from_value(data).unwrap(), &id),
            "{field}"
        );
    }
}

// One fully paid, unsplit sale. Missing settlement evidence requires review.
fn accredited_order(o: &order::OrderResponse, expected: &Id) -> bool {
    let Some(tx) = o.transactions.as_ref() else {
        return false;
    };
    let Some([p]) = tx.payments.as_deref() else {
        return false;
    };
    let cents = |v: &Option<Amount>| v.as_ref().and_then(|v| v.to_minor_units(2));
    &o.id == expected
        && !o.reports_live_mode()
        && o.kind.as_deref() == Some("online")
        && o.processing_mode.as_deref() == Some("manual")
        && o.country_code.as_deref() == Some("ARG")
        && o.currency.as_ref().is_some_and(|v| v.as_str() == "ARS")
        && o.external_reference.as_deref() == Some(REFERENCE)
        && o.user_id
            .as_ref()
            .is_some_and(|id| id.as_str() == SELLER.to_string())
        && o.integration_data
            .as_ref()
            .and_then(|x| x.application_id.as_ref())
            .is_some_and(|id| id.as_str() == APP)
        && o.status.as_deref() == Some("processed")
        && o.status_detail.as_deref() == Some("accredited")
        && cents(&o.total_amount) == Some(CENTS)
        && cents(&o.total_paid_amount) == Some(CENTS)
        && o.splits.as_ref().is_none_or(Vec::is_empty)
        && tx.cash_outs.as_ref().is_none_or(Vec::is_empty)
        && tx.refunds.as_ref().is_some_and(Vec::is_empty)
        && tx.chargebacks.as_ref().is_some_and(Vec::is_empty)
        && p.id.is_some()
        && p.status.as_deref() == Some("processed")
        && p.status_detail.as_deref() == Some("accredited")
        && cents(&p.amount) == Some(CENTS)
        && cents(&p.paid_amount) == Some(CENTS)
        && p.confirmed_amount
            .as_ref()
            .is_none_or(|a| a.to_minor_units(2) == Some(CENTS))
        && cents(&p.refunded_amount) == Some(0)
}

fn settled_order(mut settled: Value) -> Value {
    let fields = settled.as_object_mut().unwrap();
    fields.remove("checkout_url");
    fields.remove("client_token");
    settled["status"] = json!("processed");
    settled["status_detail"] = json!("accredited");
    settled["total_paid_amount"] = json!("2501.0");
    settled["transactions"] = json!({"payments":[{
        "id":"PAY42","amount":"2501.00","confirmed_amount":"2501","paid_amount":"2501.00","refunded_amount":"0",
        "status":"processed","status_detail":"accredited"
    }],"refunds":[],"chargebacks":[]});
    settled
}

fn order_receipt() -> Value {
    let checkout = "https://checkout.example.invalid/start?order_id=ORDTST42";
    json!({
        "id":"ORDTST42","type":"online","processing_mode":"manual",
        "status":"created","status_detail":"created","country_code":"ARG","currency":"ARS",
        "total_amount":"2501.00","total_paid_amount":"0.00","external_reference":REFERENCE,
        "checkout_url":checkout,"client_token":"private-fixture","user_id":SELLER,
        "integration_data":{"application_id":APP}
    })
}

#[test]
fn processed_alone_or_missing_payment_evidence_never_confirms_a_sale() {
    let mut receipt = settled_order(order_receipt());
    receipt["live_mode"] = json!(false);
    receipt["transactions"]["payments"][0]["live_mode"] = json!(false);
    let id = "ORDTST42".parse().unwrap();
    let check = |v: Value| accredited_order(&serde_json::from_value(v).unwrap(), &id);
    assert!(check(receipt.clone()));
    let mut no_capture_field = receipt.clone();
    no_capture_field["transactions"]["payments"][0]
        .as_object_mut()
        .unwrap()
        .remove("confirmed_amount");
    assert!(check(no_capture_field));
    let mut split = receipt.clone();
    split["splits"] = json!([{"receiver_id":"4","receiver_type":"user","amount":"100.00"}]);
    assert!(!check(split));
    let mut cash = receipt.clone();
    cash["transactions"]["cash_outs"] = json!([{"id":"OUT1","amount":"1.00","status":"processed"}]);
    assert!(!check(cash));
    for (path, value) in [
        ("/live_mode", json!(true)),
        ("/transactions/payments/0/live_mode", json!(true)),
        ("/id", json!("ORDTST43")),
        ("/processing_mode", json!("automatic")),
        ("/country_code", json!("BRA")),
        ("/status", json!("processing")),
        ("/status_detail", json!("partially_refunded")),
        ("/total_paid_amount", Value::Null),
        ("/transactions/refunds", Value::Null),
        ("/transactions/payments/0/id", Value::Null),
        ("/transactions/payments/0/amount", json!("1")),
        ("/transactions/payments/0/paid_amount", json!("2500.99")),
        ("/transactions/payments/0/confirmed_amount", json!("1.00")),
        ("/transactions/payments/0/status", json!("failed")),
        ("/transactions/payments/0/status_detail", json!("rejected")),
        ("/transactions/payments/0/refunded_amount", json!("0.01")),
    ] {
        let mut changed = receipt.clone();
        *changed.pointer_mut(path).unwrap() = value;
        assert!(!check(changed), "{path}");
    }
}

#[tokio::test]
async fn hosted_order_exposes_the_redirect_then_reads_back_the_bound_sale() {
    let checkout = "https://checkout.example.invalid/start?order_id=ORDTST42";
    let created = order_receipt();
    let settled = settled_order(created.clone());
    let (client, listener) = common::listener();
    let task = tokio::spawn(sequence::serve(
        listener,
        vec![(201, created.to_string()), (200, settled.to_string())],
    ));
    let request = order::Create {
        kind: Some("online".into()),
        processing_mode: Some("manual".into()),
        total_amount: Some("2501.00".parse().unwrap()),
        external_reference: Some(REFERENCE.into()),
        items: Some(vec![order::Item {
            title: Some("Notebook".into()),
            unit_price: Some("1250.50".parse().unwrap()),
            quantity: Some(2),
            ..Default::default()
        }]),
        ..Default::default()
    };
    let opened = client
        .order()
        .create(&request, &"local-hosted".parse().unwrap())
        .await
        .unwrap();
    assert!(!opened.reports_live_mode());
    assert_eq!(opened.status.as_deref(), Some("created"));
    assert_eq!(opened.checkout_url.as_deref(), Some(checkout));
    assert_eq!(
        opened.total_paid_amount.as_ref().unwrap().to_minor_units(2),
        Some(0)
    );
    assert!(opened.client_token.is_some());
    let debug = format!("{opened:?}");
    assert!(!debug.contains(checkout) && !debug.contains("private-fixture"));

    let body = br#"{"type":"order","data":{"id":"ORDTST42","type":"online"}}"#;
    let id = verified_id(ORDER, "ORDTST42", body, "order").unwrap();
    assert_eq!(id, opened.id);
    let current = client.order().get(&opened.id).await.unwrap();
    assert_eq!(current.id, opened.id);
    assert!(current.checkout_url.is_none() && current.client_token.is_none());
    assert!(accredited_order(&current, &id));
    let requests = task.await.unwrap();
    assert_eq!(requests[0].method, "POST");
    assert_eq!(requests[0].target, "/v1/orders");
    assert_eq!(requests[0].headers["x-idempotency-key"], "local-hosted");
    assert_eq!(
        serde_json::from_str::<Value>(&requests[0].body).unwrap(),
        json!({
            "type":"online","processing_mode":"manual","total_amount":"2501.00",
            "external_reference":REFERENCE,"items":[{"title":"Notebook","quantity":2,"unit_price":"1250.50"}]
        })
    );
    assert_read(&requests[1], "/v1/orders/ORDTST42");
}

#[tokio::test]
async fn malformed_order_receipt_needs_reconciliation() {
    let (client, request) = common::mock(201, r#"{"checkout_url":"https://example.invalid"}"#);
    let input = order::Create {
        kind: Some("online".into()),
        processing_mode: Some("manual".into()),
        description: Some("Notebook".into()),
        external_reference: Some(REFERENCE.into()),
        total_amount: Some("2501.00".parse::<Amount>().unwrap()),
        ..Default::default()
    };
    let error = client
        .order()
        .create(&input, &"local-once".parse().unwrap())
        .await
        .unwrap_err();
    assert!(error.is_indeterminate());
    assert_eq!(
        request.await.unwrap().headers["x-idempotency-key"],
        "local-once"
    );
}

#[tokio::test]
async fn hosted_search_summary_is_not_the_full_checkout_receipt() {
    let mut full = order_receipt();
    let fields = full.as_object_mut().unwrap();
    for field in ["total_paid_amount", "status_detail", "client_token"] {
        fields.remove(field);
    }
    full["items"] = json!([{"title":"Notebook","quantity":2,"unit_price":"1250.50"}]);
    let mut hit = full.clone();
    let summary = hit.as_object_mut().unwrap();
    summary.remove("country_code");
    summary.remove("checkout_url");
    let (client, listener) = common::listener();
    let task = tokio::spawn(sequence::serve(
        listener,
        vec![
            (200, json!({"data":[hit]}).to_string()),
            (200, full.to_string()),
        ],
    ));
    let api = client.order();
    let page = api
        .search(&order::Search {
            begin_date: Some("2026-01-01T01:00:00Z".into()),
            end_date: Some("2026-01-01T01:05:00Z".into()),
            external_reference: Some(REFERENCE.into()),
            limit: Some(2),
            ..Default::default()
        })
        .await
        .unwrap();
    let Some([candidate]) = page.data.as_deref() else {
        panic!("expected one search hit")
    };
    assert!(!candidate.reports_live_mode());
    assert!(candidate.country_code.is_none() && candidate.checkout_url.is_none());
    assert_eq!(candidate.external_reference.as_deref(), Some(REFERENCE));
    let receipt = api.get(&candidate.id).await.unwrap();
    assert!(!receipt.reports_live_mode());
    assert_eq!(candidate.id, receipt.id);
    for o in [candidate, &receipt] {
        assert_eq!(o.kind.as_deref(), Some("online"));
        assert_eq!(o.processing_mode.as_deref(), Some("manual"));
        assert_eq!(o.external_reference.as_deref(), Some(REFERENCE));
        assert_eq!(o.status.as_deref(), Some("created"));
        assert!(o.total_paid_amount.is_none() && o.status_detail.is_none());
        assert_eq!(
            o.total_amount.as_ref().unwrap().to_minor_units(2),
            Some(CENTS)
        );
        assert_eq!(o.currency.as_ref().unwrap().as_str(), "ARS");
        assert_eq!(o.user_id.as_ref().unwrap().as_str(), SELLER.to_string());
        assert_eq!(
            o.integration_data
                .as_ref()
                .unwrap()
                .application_id
                .as_ref()
                .unwrap()
                .as_str(),
            APP
        );
        assert!(!accredited_order(o, &candidate.id));
    }
    let Some([line]) = receipt.items.as_deref() else {
        panic!("expected one line")
    };
    assert_eq!(line.quantity, Some(2));
    assert_eq!(
        line.unit_price.as_ref().unwrap().to_minor_units(2),
        Some(125050)
    );
    assert_eq!(receipt.country_code.as_deref(), Some("ARG"));
    assert_eq!(
        receipt.checkout_url.as_deref(),
        Some("https://checkout.example.invalid/start?order_id=ORDTST42")
    );
    let reqs = task.await.unwrap();
    assert_eq!(reqs.len(), 2);
    assert_eq!(reqs[0].method, "GET");
    assert!(reqs[0].target.starts_with("/v1/orders?begin_date="));
    assert!(
        reqs[0]
            .target
            .contains(&format!("external_reference={REFERENCE}"))
    );
    assert_read(&reqs[1], "/v1/orders/ORDTST42");
}
