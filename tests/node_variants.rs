//! Synthetic HTTP cases for additional contracts from the Node SDK.
mod common;

use cobrizo::{Error, Failure, Id, IdempotencyKey, Options, ReadRetry, order};
use serde_json::{Value, json};
use std::time::Duration;

fn id() -> Id {
    "order-local".parse().unwrap()
}

fn key() -> IdempotencyKey {
    "local-attempt".parse().unwrap()
}

fn check(request: &common::Request, method: &str, path: &str, body: &Value) {
    assert_eq!(request.method, method);
    assert_eq!(request.headers["authorization"], "Bearer fixture");
    assert_eq!(request.target, path);
    assert_eq!(
        request.headers.get("x-idempotency-key").map(String::as_str),
        (method != "GET").then_some("local-attempt")
    );
    if body.is_null() {
        assert!(request.body.is_empty());
    } else {
        assert_eq!(&serde_json::from_str::<Value>(&request.body).unwrap(), body);
    }
}

async fn create(body: Value, response: &Value) -> order::OrderResponse {
    let (client, rx) = common::mock(201, &response.to_string());
    let input = serde_json::from_value(body.clone()).unwrap();
    let result = client.order().create(&input, &key()).await.unwrap();
    check(&rx.await.unwrap(), "POST", "/v1/orders", &body);
    result
}

async fn get(response: &Value) -> order::OrderResponse {
    let (client, rx) = common::mock(200, &response.to_string());
    let result = client.order().get(&id()).await.unwrap();
    check(
        &rx.await.unwrap(),
        "GET",
        "/v1/orders/order-local",
        &Value::Null,
    );
    result
}

async fn cancel(response: &Value) -> order::OrderResponse {
    let (client, rx) = common::mock(200, &response.to_string());
    let result = client.order().cancel(&id(), &key()).await.unwrap();
    let request = rx.await.unwrap();
    check(
        &request,
        "POST",
        "/v1/orders/order-local/cancel",
        &Value::Null,
    );
    assert!(!request.headers.contains_key("x-allow-cancelable-status"));
    result
}

fn checkout() -> Value {
    json!({
        "id":"order-local","type":"online","processing_mode":"manual","status":"created",
        "checkout_url":"https://example.invalid/order-local","client_token":"fixture",
        "config":{
            "online":{"retries":{"allowed":false}},
            "payment_method":{"installments":{"interest_free":{"type":"range","values":[2,4]}}}
        }
    })
}

fn check_checkout(result: &order::OrderResponse) {
    assert_eq!(
        result.checkout_url.as_deref(),
        Some("https://example.invalid/order-local")
    );
    assert_eq!(result.client_token.as_deref(), Some("fixture"));
    assert_eq!(result.processing_mode.as_deref(), Some("manual"));
    assert_eq!(result.status.as_deref(), Some("created"));
    let config = result.config.as_ref().unwrap();
    assert_eq!(
        config
            .online
            .as_ref()
            .unwrap()
            .retries
            .as_ref()
            .unwrap()
            .allowed,
        Some(false)
    );
    let installments = config
        .payment_method
        .as_ref()
        .unwrap()
        .installments
        .as_ref()
        .unwrap();
    let free = installments.interest_free.as_ref().unwrap();
    assert_eq!(free.kind.as_deref(), Some("range"));
    assert_eq!(free.values.as_deref(), Some([2, 4].as_slice()));
}

#[tokio::test]
async fn checkout_configuration_survives_create_and_read() {
    let body = json!({
        "type":"online","processing_mode":"manual","total_amount":"42.00",
        "config":{
            "location":{"state_id":"AR-X"},
            "payment_method":{"installments":{"interest_free":{"type":"range","values":[2,4]}}},
            "online":{
                "callback_url":"https://example.invalid/status",
                "transaction_security":{"validation":"on_fraud_risk","liability_shift":"required"},
                "tracks":[
                    {"type":"google_ad","values":{"conversion_id":"fixture","conversion_label":"local"}},
                    {"type":"facebook_ad","values":{"pixel_id":"local"}}
                ]
            }
        },
        "shipment":{
            "mode":"me2","cost":"2.00","local_pickup":false,"free_shipping":false,
            "free_methods":[{"id":2}],
            "address":{
                "street_name":"Demo","street_number":"1","floor":"2","apartment":"D",
                "neighborhood":"Example","city":"Demo","state":"X","zip_code":"0000",
                "complement":"Test"
            }
        }
    });
    check_checkout(&create(body, &checkout()).await);
    check_checkout(&get(&checkout()).await);
}

#[tokio::test]
async fn checkout_search_keeps_both_pagination_forms() {
    let response = json!({
        "data":[checkout()],
        "paging":{"offset":"8","limit":"4","total":"15","total_pages":"4"}
    });
    let (client, rx) = common::mock(200, &response.to_string());
    let criteria = serde_json::from_value(json!({
        "type":"online","page":3,"page_size":4,"offset":8,"limit":4,
        "external_reference":"ref+1"
    }))
    .unwrap();
    let result = client.order().search(&criteria).await.unwrap();
    let request = rx.await.unwrap();
    assert_eq!(request.method, "GET");
    assert!(request.body.is_empty());
    let (target, query) = request.target.split_once('?').unwrap();
    assert_eq!(target, "/v1/orders");
    let mut pairs = query.split('&').collect::<Vec<_>>();
    pairs.sort_unstable();
    assert_eq!(
        pairs,
        [
            "external_reference=ref%2B1",
            "limit=4",
            "offset=8",
            "page=3",
            "page_size=4",
            "type=online"
        ]
    );
    check_checkout(&result.data.unwrap()[0]);
    let paging = result.paging.unwrap();
    assert_eq!(paging.offset.as_deref(), Some("8"));
    assert_eq!(paging.limit.as_deref(), Some("4"));
    assert_eq!(paging.total.as_deref(), Some("15"));
    assert_eq!(paging.total_pages.as_deref(), Some("4"));
}

#[tokio::test]
async fn automatic_payments_and_stored_credentials_preserve_nested_values() {
    let payment = json!({
        "amount":"43.00",
        "payment_method":{"id":"master","type":"credit_card","token":"fixture","installments":1},
        "stored_credential":{
            "payment_initiator":"customer","reason":"recurring","store_payment_method":true,
            "first_payment":false,"previous_transaction_reference":"local"
        },
        "automatic_payments":{"subscription":{
            "id":"sub-local","sequence":{"number":2,"total":6},
            "invoice":{"id":"invoice-local","billing_date":"2030-01-01","period":{"type":"month","interval":1}}
        }}
    });
    let body = json!({
        "type":"online","currency":"BRL","total_amount":"43.00",
        "transactions":{"payments":[payment]},
        "integration_data":{"platform_id":"test","integrator_id":"local","corporation_id":"demo","sponsor":{"id":"local"}},
        "additional_info":{"payer":{"authentication_type":"fixture"}}
    });
    let response = json!({"id":"order-local","transactions":{"payments":[payment]}});
    for result in [create(body, &response).await, get(&response).await] {
        let payment = result.transactions.unwrap().payments.unwrap().remove(0);
        assert_eq!(
            payment.stored_credential.unwrap().first_payment,
            Some(false)
        );
        let sub = payment.automatic_payments.unwrap().subscription.unwrap();
        assert_eq!(sub.id.unwrap().as_str(), "sub-local");
        assert_eq!(sub.sequence.unwrap().total, Some(6));
        assert_eq!(
            sub.invoice.unwrap().period.unwrap().kind.as_deref(),
            Some("month")
        );
    }
}

#[tokio::test]
async fn boleto_and_asynchronous_capture_are_open_wire_values() {
    let body = json!({
        "type":"online","total_amount":"33.00","capture_mode":"automatic_async",
        "transactions":{"payments":[{"amount":"33.00","payment_method":{"id":"boleto","type":"ticket"}}]}
    });
    let mut reply = body.clone();
    reply["id"] = json!("order-local");
    let result = create(body, &reply).await;
    assert_eq!(result.capture_mode.as_deref(), Some("automatic_async"));
    let payments = result.transactions.unwrap().payments.unwrap();
    assert_eq!(
        payments[0]
            .payment_method
            .as_ref()
            .unwrap()
            .id
            .as_ref()
            .unwrap()
            .as_str(),
        "boleto"
    );
}

#[tokio::test]
async fn point_terminal_and_channel_specific_card_details() {
    let body = json!({
        "type":"point","total_amount":"32.00",
        "config":{"point":{"terminal_id":"local","screen_time":"PT1M","print_on_terminal":"seller_ticket","ticket_number":"1"}}
    });
    let response = json!({
        "id":"order-local","config":{"point":{"terminal_id":"local","screen_time":"PT1M","print_on_terminal":"seller_ticket"}},
        "transactions":{"payments":[{
            "tip_amount":"2.00","confirmed_amount":"32.00","installment_amount":"16.00","authorization_code":"fixture",
            "card":{
                "id":"fixture","first_digits":"000000","first_six_digits":"000000",
                "last_digits":"0000","last_four_digits":"0000","expiration_month":5,"expiration_year":2031,
                "cardholder":{"identification":{"number":"demo"}}
            }
        }]}
    });
    for result in [create(body, &response).await, get(&response).await] {
        let point = result.config.unwrap().point.unwrap();
        assert_eq!(point.terminal_id.as_deref(), Some("local"));
        assert_eq!(point.screen_time.as_deref(), Some("PT1M"));
        assert_eq!(point.print_on_terminal.as_deref(), Some("seller_ticket"));
        let payment = result.transactions.unwrap().payments.unwrap().remove(0);
        assert_eq!(payment.tip_amount.unwrap().as_str(), "2.00");
        assert_eq!(payment.confirmed_amount.unwrap().as_str(), "32.00");
        assert_eq!(payment.installment_amount.unwrap().as_str(), "16.00");
        assert_eq!(payment.authorization_code.as_deref(), Some("fixture"));
        let card = payment.card.unwrap();
        assert_eq!(card.id.unwrap().as_str(), "fixture");
        assert_eq!(card.first_digits.as_deref(), Some("000000"));
        assert_eq!(card.first_digits, card.first_six_digits);
        assert_eq!(card.last_digits.as_deref(), Some("0000"));
        assert_eq!(card.last_digits, card.last_four_digits);
        assert_eq!(card.expiration_month, Some(5));
        assert_eq!(card.expiration_year, Some(2031));
        assert_eq!(
            card.cardholder
                .unwrap()
                .identification
                .unwrap()
                .number
                .as_deref(),
            Some("demo")
        );
    }
    let empty = json!({"id":"order-local","config":{"point":{}}});
    for result in [get(&empty).await, cancel(&empty).await] {
        assert!(result.config.unwrap().point.unwrap().terminal_id.is_none());
    }
}

#[tokio::test]
async fn terminal_cancel_distinguishes_a_request_from_a_final_status() {
    for (opt_in, http_status, status, payment_detail) in [
        (false, 200, "canceled", "canceled_by_api"),
        // The header is ignored if the terminal hasn't picked up the order yet.
        (true, 200, "canceled", "canceled_by_api"),
        (true, 202, "at_terminal", "cancellation_requested"),
    ] {
        let response = json!({
            "id":"order-local","status":status,"status_detail":status,
            "config":{"point":{"terminal_id":"local"}},
            "transactions":{"payments":[{"status":status,"status_detail":payment_detail}]}
        });
        let (client, rx) = common::mock(http_status, &response.to_string());
        let result = if opt_in {
            client
                .order()
                .cancel_at_terminal(&id(), &key())
                .await
                .unwrap()
        } else {
            client.order().cancel(&id(), &key()).await.unwrap()
        };
        let request = rx.await.unwrap();
        check(
            &request,
            "POST",
            "/v1/orders/order-local/cancel",
            &Value::Null,
        );
        assert_eq!(
            request
                .headers
                .get("x-allow-cancelable-status")
                .map(String::as_str),
            opt_in.then_some("at_terminal")
        );
        assert_eq!(result.id, id());
        assert_eq!(result.status.as_deref(), Some(status));
        assert_eq!(result.status_detail.as_deref(), Some(status));
        assert_eq!(
            result.config.unwrap().point.unwrap().terminal_id.as_deref(),
            Some("local")
        );
        let payments = result.transactions.unwrap().payments.unwrap();
        assert_eq!(payments.len(), 1);
        assert_eq!(payments[0].status.as_deref(), Some(status));
        assert_eq!(payments[0].status_detail.as_deref(), Some(payment_detail));
    }
}

#[tokio::test]
async fn terminal_cancel_details_stay_distinct_from_api_cancellation() {
    // Point documents the first spelling, while the virtual terminal returned the second.
    for detail in [
        "canceled_on_terminal",
        "cancel_by_terminal",
        "canceled_by_api",
    ] {
        let order = get(&json!({
            "id":"order-local","type":"point","status":"canceled","status_detail":"canceled",
            "transactions":{"payments":[{"status":"canceled","status_detail":detail}]}
        }))
        .await;
        assert_eq!(order.status_detail.as_deref(), Some("canceled"));
        let payments = order.transactions.unwrap().payments.unwrap();
        assert_eq!(payments[0].status_detail.as_deref(), Some(detail));
    }
}

#[tokio::test]
async fn point_debit_omits_installments_on_the_event_and_reads_one_on_the_receipt() {
    let payload = json!({
        "status":"failed", "status_detail":"bad_filled_card_data",
        "payment_method_type":"debit_card", "payment_method_id":"debvisa"
    });
    let event = serde_json::from_value(payload.clone()).unwrap();
    let (client, rx) = common::mock(204, "");
    client.order().events(&id(), &event, &key()).await.unwrap();
    check(
        &rx.await.unwrap(),
        "POST",
        "/v1/orders/order-local/events",
        &payload,
    );

    let order = get(&json!({
        "id":"order-local", "type":"point", "status":"failed", "status_detail":"failed",
        "transactions":{"payments":[{
            "status":"failed", "status_detail":"bad_filled_card_data",
            "payment_method":{"type":"debit_card","id":"debvisa","installments":1}
        }]}
    }))
    .await;
    assert_eq!(order.status.as_deref(), Some("failed"));
    assert_eq!(order.status_detail.as_deref(), Some("failed"));
    let payments = order.transactions.unwrap().payments.unwrap();
    let payment = &payments[0];
    assert_eq!(payment.status.as_deref(), Some("failed"));
    assert_eq!(
        payment.status_detail.as_deref(),
        Some("bad_filled_card_data")
    );
    let method = payment.payment_method.as_ref().unwrap();
    assert_eq!(method.kind.as_deref(), Some("debit_card"));
    assert_eq!(method.id.as_ref().unwrap().as_str(), "debvisa");
    assert_eq!(method.installments, Some(1));
}

#[tokio::test]
async fn failed_debit_event_preserves_default_options_and_requires_no_content() {
    let payload = json!({"status":"failed","status_detail":"insufficient_amount","payment_method_id":"debvisa","payment_method_type":"debit_card"});
    let event = serde_json::from_value(payload.clone()).unwrap();
    for status in [204, 200, 202] {
        let (client, rx) = common::mock(status, "");
        let view = client
            .with_options(Options {
                platform_id: Some("local".into()),
                ..Options::default()
            })
            .unwrap();
        let result = view.order().events(&id(), &event, &key()).await;
        let request = rx.await.unwrap();
        check(&request, "POST", "/v1/orders/order-local/events", &payload);
        assert_eq!(request.headers["x-platform-id"], "local");
        if status == 204 {
            result.unwrap();
        } else {
            assert!(matches!(
                result,
                Err(Error::Request {
                    kind: Failure::Decode,
                    indeterminate: true,
                    ..
                })
            ));
        }
    }
}

#[tokio::test]
async fn qr_cash_out_is_not_inferred_from_response_details() {
    for mode in ["static", "dynamic", "hybrid"] {
        let config = json!({"qr":{"external_pos_id":"local","mode":mode}});
        let body = json!({
            "type":"qr","config":config,"total_amount":"30.00",
            "transactions":{"payments":[{"amount":"30.00"}]}
        });
        let response = json!({
            "id":"order-local","config":config,
            "transactions":{
                "payments":[{"status_detail":"accredited","discounts":[{"type":"coupon"}]}],
                "cash_outs":[{"amount":"3.50","status_detail":"ready_to_process","additional_info":{"source":"qr","agency_type":"AGTEC"}}]
            }
        });
        let mut created = response.clone();
        created["transactions"]["payments"][0]["status_detail"] = json!("ready_to_process");
        let mut canceled = response.clone();
        for field in ["payments", "cash_outs"] {
            canceled["transactions"][field][0]["status_detail"] = json!("canceled_by_api");
        }
        for (result, payment_detail, cash_detail) in [
            (
                create(body, &created).await,
                "ready_to_process",
                "ready_to_process",
            ),
            (get(&response).await, "accredited", "ready_to_process"),
            (
                cancel(&canceled).await,
                "canceled_by_api",
                "canceled_by_api",
            ),
        ] {
            let qr = result.config.unwrap().qr.unwrap();
            assert_eq!(qr.external_pos_id.as_deref(), Some("local"));
            assert_eq!(qr.mode.as_deref(), Some(mode));
            let transactions = result.transactions.unwrap();
            let payment = transactions.payments.unwrap().remove(0);
            assert_eq!(payment.status_detail.as_deref(), Some(payment_detail));
            assert_eq!(
                payment.discounts.unwrap()[0].kind.as_deref(),
                Some("coupon")
            );
            let cash = transactions.cash_outs.unwrap().remove(0);
            assert_eq!(cash.amount.unwrap().as_str(), "3.50");
            assert_eq!(cash.status_detail.as_deref(), Some(cash_detail));
            let info = cash.additional_info.unwrap();
            assert_eq!(info.source.as_deref(), Some("qr"));
            assert_eq!(info.agency_type.as_deref(), Some("AGTEC"));
        }
    }
}

#[tokio::test]
async fn qr_general_order_accepts_explicit_cash_out_and_price_adjustments() {
    let body = json!({
        "type":"qr","total_amount":"55.00","config":{"qr":{"mode":"dynamic","external_pos_id":"local"}},
        "discounts":{"payment_methods":[{"type":"credit_card","new_total_amount":"50.00"}]},
        "taxes":[{"type":"IVA","value":"5.00"}],
        "shipment":{"address":{"floor":"3","apartment":"L"}},
        "transactions":{"cash_outs":[{"amount":"10.00","additional_info":{"external_cashier_id":8,"fixed_amount":true}}]}
    });
    let mut response = body.clone();
    response["id"] = json!("order-local");
    response["transactions"]["cash_outs"][0]["reference_id"] = json!("cash-local");
    let result = create(body, &response).await;
    assert_eq!(
        result.config.unwrap().qr.unwrap().mode.as_deref(),
        Some("dynamic")
    );
    assert_eq!(
        result
            .shipment
            .unwrap()
            .address
            .unwrap()
            .apartment
            .as_deref(),
        Some("L")
    );
    let method = result.discounts.unwrap().payment_methods.unwrap().remove(0);
    assert_eq!(method.new_total_amount.unwrap().as_str(), "50.00");
    assert_eq!(
        result.taxes.unwrap().remove(0).value.unwrap().as_str(),
        "5.00"
    );
    let cash = result.transactions.unwrap().cash_outs.unwrap().remove(0);
    assert_eq!(cash.reference_id.as_deref(), Some("cash-local"));
    assert_eq!(
        cash.additional_info
            .unwrap()
            .external_cashier_id
            .unwrap()
            .as_u64(),
        Some(8)
    );
}

#[tokio::test]
async fn fixed_split_allocations_and_targeted_refunds() {
    let body = json!({
        "type":"online","total_amount":"45.00","config":{"split_rules":{"amount_type":"fixed"}},
        "splits":[{"receiver_id":"7","receiver_type":"owner","amount":"35.00"},{"receiver_id":"32d617cb-86e9-41fa-8a39-95501a22cf44","receiver_type":"partner","amount":"10.00"}]
    });
    let mut response = body.clone();
    response["id"] = json!("order-local");
    let result = create(body, &response).await;
    let partner = result.splits.unwrap().remove(1);
    assert_eq!(partner.receiver_type.as_deref(), Some("partner"));
    assert_eq!(partner.amount.unwrap().as_str(), "10.00");
    assert_eq!(
        result
            .config
            .unwrap()
            .split_rules
            .unwrap()
            .amount_type
            .as_deref(),
        Some("fixed")
    );
    for target in [
        json!({"receiver_id":"32d617cb-86e9-41fa-8a39-95501a22cf44","amount":"2.00"}),
        json!({"user_id":8,"amount":"2.00"}),
    ] {
        let body = json!({"splits":[target]});
        let input = serde_json::from_value(body.clone()).unwrap();
        let response = json!({"id":"order-local","status_detail":"partially_refunded","transactions":{"refunds":[{"amount":"2.00"}]}});
        let (client, rx) = common::mock(200, &response.to_string());
        let result = client.order().refund(&id(), &input, &key()).await.unwrap();
        check(
            &rx.await.unwrap(),
            "POST",
            "/v1/orders/order-local/refund",
            &body,
        );
        assert_eq!(result.status_detail.as_deref(), Some("partially_refunded"));
        assert_eq!(
            result
                .transactions
                .unwrap()
                .refunds
                .unwrap()
                .remove(0)
                .amount
                .unwrap()
                .as_str(),
            "2.00"
        );
    }
}

#[tokio::test]
async fn process_reads_payment_taxes_without_a_request_body() {
    let (client, rx) = common::mock(
        200,
        r#"{"id":"order-local","transactions":{"payments":[{"taxes_amount":"0.07"}]}}"#,
    );
    let result = client.order().process(&id(), &key()).await.unwrap();
    check(
        &rx.await.unwrap(),
        "POST",
        "/v1/orders/order-local/process",
        &Value::Null,
    );
    let payment = result.transactions.unwrap().payments.unwrap().remove(0);
    assert_eq!(payment.taxes_amount.unwrap().as_str(), "0.07");
}

#[tokio::test]
async fn transaction_payment_method_allows_an_institution_without_a_card() {
    let payment = json!({"payment_method":{"financial_institution":"008"}});
    let body = json!({"payments":[payment]});
    let response =
        json!({"payment_method":{"financial_institution":"008","installment_amount":"1.99"}});
    let (client, rx) = common::mock(201, &json!({"payments":[response]}).to_string());
    let input = serde_json::from_value(body.clone()).unwrap();
    let created = client
        .order()
        .create_transaction(&id(), &input, &key())
        .await
        .unwrap();
    check(
        &rx.await.unwrap(),
        "POST",
        "/v1/orders/order-local/transactions",
        &body,
    );

    let (client, rx) = common::mock(200, &response.to_string());
    let input = serde_json::from_value(payment.clone()).unwrap();
    let updated = client
        .order()
        .update_transaction(&id(), &"tx".parse().unwrap(), &input, &key())
        .await
        .unwrap();
    check(
        &rx.await.unwrap(),
        "PUT",
        "/v1/orders/order-local/transactions/tx",
        &payment,
    );
    for method in [
        created.payments.unwrap().remove(0).payment_method,
        updated.payment_method,
    ] {
        let method = method.unwrap();
        assert_eq!(method.financial_institution.as_deref(), Some("008"));
        assert_eq!(method.installment_amount.unwrap().as_str(), "1.99");
    }
}

#[tokio::test]
async fn transaction_delete_failure_is_typed_and_redacted() {
    let (client, rx) = common::mock(400, r#"{"message":"private-fixture"}"#);
    let error = client
        .order()
        .delete_transaction(&id(), &"tx".parse().unwrap(), &key())
        .await
        .unwrap_err();
    check(
        &rx.await.unwrap(),
        "DELETE",
        "/v1/orders/order-local/transactions/tx",
        &Value::Null,
    );
    assert!(matches!(
        error,
        Error::Request {
            kind: Failure::BadRequest,
            status: Some(400),
            ..
        }
    ));
    let standard: &dyn std::error::Error = &error;
    assert!(standard.source().is_none());
    assert!(!format!("{standard:?} {standard}").contains("private-fixture"));
}

#[tokio::test]
async fn credential_on_file_preserves_network_and_subscription_details() {
    let network = json!({"transaction_id":"local-network","transaction_link_id":"local-link"});
    let transaction = json!({
        "network_transaction_id":"local","network_data":network,"subscription_id":"local-sub",
        "subscription_sequence":{"number":2,"total":8},"billing_date":"2030-01-01",
        "invoice_period":{"type":"monthly","period":1}
    });
    let context = json!({"type":"CREDENTIAL_ON_FILE","transaction_data":transaction});
    let body = json!({"transaction_amount":12.37,"point_of_interaction":context});
    let response = json!({
        "id":7,"point_of_interaction":context,
        "expanded":{"gateway":{"reference":{"network_data":network}}}
    });
    let (client, rx) = common::mock(201, &response.to_string());
    let input = serde_json::from_value(body.clone()).unwrap();
    let result = client.payment().create(&input, &key()).await.unwrap();
    check(&rx.await.unwrap(), "POST", "/v1/payments", &body);
    let data = result
        .point_of_interaction
        .unwrap()
        .transaction_data
        .unwrap();
    assert_eq!(data.subscription_id.as_deref(), Some("local-sub"));
    assert_eq!(data.subscription_sequence.unwrap().total, Some(8));
    assert_eq!(
        data.invoice_period.unwrap().kind.as_deref(),
        Some("monthly")
    );
    assert_eq!(data.billing_date.as_deref(), Some("2030-01-01"));
    let gateway = result.expanded.unwrap().gateway.unwrap().reference.unwrap();
    for network in [data.network_data.unwrap(), gateway.network_data.unwrap()] {
        assert_eq!(network.transaction_id.as_deref(), Some("local-network"));
        assert_eq!(network.transaction_link_id.as_deref(), Some("local-link"));
    }
}

#[tokio::test]
async fn rust_agent_and_read_defaults_do_not_impersonate_node() {
    let defaults = ReadRetry::default();
    assert_eq!(defaults.max_retries, 0);
    assert_eq!(defaults.retry_on, [429, 500, 502, 503, 504]);
    assert_eq!(defaults.initial_delay, Duration::from_secs(1));
    assert_eq!(defaults.max_delay, Duration::from_secs(30));
    assert!(!defaults.jitter);
    let (client, rx) = common::mock(200, r#"{"id":"order-local"}"#);
    client.order().get(&id()).await.unwrap();
    let request = rx.await.unwrap();
    assert_eq!(
        request.headers["user-agent"],
        concat!("cobrizo/", env!("CARGO_PKG_VERSION"))
    );
    assert!(!request.headers.contains_key("x-product-id"));
    assert!(!request.headers.contains_key("x-tracking-id"));
}

#[tokio::test]
async fn retry_connection_loss_but_stop_on_not_found() {
    use tokio::io::AsyncWriteExt;
    let (client, listener) = common::listener();
    let server = tokio::spawn(async move {
        let (mut first, _) = listener.accept().await.unwrap();
        let attempt = common::read(&mut first).await;
        drop(first);
        let (mut second, _) = listener.accept().await.unwrap();
        let retry = common::read(&mut second).await;
        assert_eq!(attempt.method, "GET");
        assert_eq!(attempt.target, retry.target);
        second
            .write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
            .await
            .unwrap();
    });
    let read = client
        .with_options(Options {
            read_retry: Some(ReadRetry {
                max_retries: 2,
                initial_delay: Duration::ZERO,
                ..Default::default()
            }),
            ..Default::default()
        })
        .unwrap();
    let error = read.order().get(&id()).await.unwrap_err();
    assert!(matches!(
        error,
        Error::Request {
            kind: Failure::NotFound,
            status: Some(404),
            ..
        }
    ));
    server.await.unwrap();
}

#[tokio::test]
async fn synthetic_three_ds_shapes_round_trip_without_a_challenge() {
    for validation in ["on_fraud_risk", "always", "never"] {
        let body = json!({
            "type":"online","total_amount":"36.00",
            "transactions":{"payments":[{"amount":"36.00","payment_method":{
                "type":"credit_card","transaction_security":{"validation":validation}
            }}]}
        });
        let mut response = body.clone();
        response["id"] = json!("order-local");
        let security =
            &mut response["transactions"]["payments"][0]["payment_method"]["transaction_security"];
        let state = if validation == "always" {
            "pending_challenge"
        } else {
            "skipped"
        };
        security["status"] = json!(state);
        if validation == "always" {
            security["url"] = json!("https://example.invalid/challenge");
        }
        for order in [create(body, &response).await, get(&response).await] {
            let payment = order.transactions.unwrap().payments.unwrap().remove(0);
            let security = payment
                .payment_method
                .unwrap()
                .transaction_security
                .unwrap();
            assert_eq!(security.validation.as_deref(), Some(validation));
            assert_eq!(security.status.as_deref(), Some(state));
            assert_eq!(
                security.url.as_deref(),
                (validation == "always").then_some("https://example.invalid/challenge")
            );
        }
    }
}

#[tokio::test]
async fn payment_address_and_full_capture_are_distinct_payloads() {
    let body = json!({
        "transaction_amount":14.25,
        "payer":{"address":{
            "zip_code":"0000","street_name":"Demo","street_number":"01",
            "neighborhood":"Local","city":"Test","federal_unit":"XX"
        }}
    });
    let input = serde_json::from_value(body.clone()).unwrap();
    let (client, rx) = common::mock(201, r#"{"id":42}"#);
    let payment = client.payment().create(&input, &key()).await.unwrap();
    check(&rx.await.unwrap(), "POST", "/v1/payments", &body);
    let (client, rx) = common::mock(200, r#"{"id":42,"transaction_amount":14.25}"#);
    let captured = client
        .payment()
        .capture(&payment.id, None, &"capture-local".parse().unwrap())
        .await
        .unwrap();
    assert_eq!(captured.transaction_amount.unwrap().as_str(), "14.25");
    let req = rx.await.unwrap();
    assert_eq!(req.headers["x-idempotency-key"], "capture-local");
    assert_eq!(req.target, "/v1/payments/42");
    assert_eq!(req.method, "PUT");
    assert_eq!(
        serde_json::from_str::<Value>(&req.body).unwrap(),
        json!({"capture":true})
    );
}

#[tokio::test]
async fn transport_failure_hides_the_original_cause() {
    let (client, listener) = common::listener();
    let server = tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.unwrap();
        let request = common::read(&mut stream).await;
        assert_eq!(request.target, "/v1/orders/order-local");
    });
    let error = client.order().get(&id()).await.unwrap_err();
    assert!(matches!(
        error,
        Error::Request {
            kind: Failure::Connection,
            status: None,
            indeterminate: false,
            ..
        }
    ));
    let failure: &dyn std::error::Error = &error;
    assert!(failure.source().is_none());
    assert!(!format!("{failure:?} {failure}").contains("order-local"));
    server.await.unwrap();
}

#[tokio::test]
async fn payment_search_keeps_external_reference_and_request_options() {
    let (client, rx) = common::mock(
        200,
        r#"{"results":[{"id":9,"external_reference":"ref /+?&"}]}"#,
    );
    let view = client
        .with_options(Options {
            meli_session_id: Some("local".into()),
            ..Options::default()
        })
        .unwrap();
    let criteria = cobrizo::payment::Search {
        external_reference: Some("ref /+?&".into()),
        limit: Some(1),
        offset: Some(0),
        ..Default::default()
    };
    let result = view.payment().search(&criteria).await.unwrap();
    let request = rx.await.unwrap();
    assert_eq!(request.method, "GET");
    assert!(request.body.is_empty());
    assert_eq!(request.headers["x-meli-session-id"], "local");
    assert!(!request.headers.contains_key("x-idempotency-key"));
    let (path, query) = request.target.split_once('?').unwrap();
    assert_eq!(path, "/v1/payments/search");
    let mut pairs = query.split('&').collect::<Vec<_>>();
    pairs.sort_unstable();
    assert_eq!(
        pairs,
        ["external_reference=ref+%2F%2B%3F%26", "limit=1", "offset=0"]
    );
    assert_eq!(
        result.results.unwrap()[0].external_reference.as_deref(),
        Some("ref /+?&")
    );
}

#[tokio::test]
async fn order_page_search_omits_unrequested_offset_defaults() {
    // These check request serialization. Product-specific windows and limits
    // are enforced by the provider.
    for (input, query) in [
        (
            json!({"begin_date":"2026-01-01T00:00:00Z","end_date":"2026-01-02T00:00:00Z","page":2,"page_size":10}),
            "begin_date=2026-01-01T00%3A00%3A00Z&end_date=2026-01-02T00%3A00%3A00Z&page=2&page_size=10",
        ),
        (
            json!({"page":2,"page_size":10,"external_reference":"ref+1"}),
            "external_reference=ref%2B1&page=2&page_size=10",
        ),
        (json!({"page":2}), "page=2"),
        (json!({"page_size":7}), "page_size=7"),
        (
            json!({"filters":{"PAGE":"2","PAGE_SIZE":"10"}}),
            "page=2&page_size=10",
        ),
        (json!({"page":2,"limit":5}), "limit=5&page=2"),
        (json!({"page_size":7,"offset":14}), "offset=14&page_size=7"),
        (json!({}), "limit=30&offset=0"),
        (json!({"limit":12}), "limit=12&offset=0"),
        (json!({"offset":12}), "limit=30&offset=12"),
    ] {
        let (client, rx) = common::mock(200, r#"{"data":[]}"#);
        client
            .order()
            .search(&serde_json::from_value(input).unwrap())
            .await
            .unwrap();
        check(
            &rx.await.unwrap(),
            "GET",
            &format!("/v1/orders?{query}"),
            &Value::Null,
        );
    }
}

#[tokio::test]
async fn checkout_api_empty_second_page_keeps_the_requested_window() {
    // Synthetic values for the empty page observed with the Argentine test seller.
    let response = json!({
        "data": [],
        "paging": {"total":"0","total_pages":"0","limit":"1","offset":"1"}
    });
    let (client, rx) = common::mock(200, &response.to_string());
    let criteria = order::Search {
        begin_date: Some("2026-01-15T12:00:00Z".into()),
        end_date: Some("2026-01-15T12:01:00Z".into()),
        external_reference: Some("synthetic-empty".into()),
        kind: Some("online".into()),
        page: Some(2),
        page_size: Some(1),
        ..Default::default()
    };
    let page = client.order().search(&criteria).await.unwrap();
    check(
        &rx.await.unwrap(),
        "GET",
        concat!(
            "/v1/orders?begin_date=2026-01-15T12%3A00%3A00Z",
            "&end_date=2026-01-15T12%3A01%3A00Z&external_reference=synthetic-empty",
            "&page=2&page_size=1&type=online"
        ),
        &Value::Null,
    );
    assert!(page.data.as_ref().is_some_and(Vec::is_empty));
    assert_eq!(serde_json::to_value(page).unwrap(), response);

    // Missing data cannot establish an empty result.
    for incomplete in [json!({}), json!({"data":null})] {
        let page: order::OrderSearchResponse = serde_json::from_value(incomplete).unwrap();
        assert!(page.data.is_none());
    }
}
