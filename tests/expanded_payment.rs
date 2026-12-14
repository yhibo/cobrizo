//! Synthetic credential-on-file references from the Argentine recurring charges guide.
//! <https://www.mercadopago.com.ar/developers/es/docs/automatic-payments/recurring-charges>
mod common;
#[path = "common/sequence.rs"]
mod sequence;

use cobrizo::{Options, payment};
use serde_json::{Value, json};

#[tokio::test]
async fn expanded_references_keep_flat_and_legacy_fields_separate() {
    let legacy = json!({"transaction_id":"net-b","transaction_link_id":"link-b"});
    for expected in [
        json!({"network_transaction_id":"net-a","network_transaction_link_id":"link-a"}),
        json!({"network_transaction_id":"net-a"}),
        json!({"network_data":legacy}),
        json!({"network_transaction_id":"net-a","network_transaction_link_id":"link-a","network_data":legacy}),
    ] {
        let reply = json!({"id":51,"expanded":{"gateway":{"reference":expected}}});
        let (client, rx) = common::mock(200, &reply.to_string());
        let result = client.payment().get(&"51".parse().unwrap()).await.unwrap();
        let request = rx.await.unwrap();
        assert_eq!(request.method, "GET");
        assert_eq!(request.target, "/v1/payments/51");
        assert!(request.body.is_empty());
        assert!(!request.headers.contains_key("x-idempotency-key"));
        let reference = result.expanded.unwrap().gateway.unwrap().reference.unwrap();
        assert!(!format!("{reference:?}").contains("link-"));
        assert_eq!(serde_json::to_value(reference).unwrap(), expected);
    }
}

#[test]
fn malformed_network_identifiers_fail_decoding() {
    for value in [json!(1), json!({"id":"link-a"}), json!(["link-a"])] {
        let raw = json!({"network_transaction_link_id":value});
        assert!(serde_json::from_value::<payment::GatewayReference>(raw).is_err());
    }
}

#[test]
fn expanded_references_require_named_records_at_every_level() {
    let legacy = json!({"transaction_id":"net-b","transaction_link_id":"link-b"});
    let reference = json!({
        "network_transaction_id":"net-a","network_transaction_link_id":"link-a",
        "network_data":legacy
    });
    let gateway = json!({"reference":reference});
    let payment = json!({"id":51,"expanded":{"gateway":gateway}});
    serde_json::from_value::<payment::PaymentResponse>(payment.clone()).unwrap();
    for (path, positional) in [
        ("/expanded", json!([gateway])),
        ("/expanded/gateway", json!([reference])),
        (
            "/expanded/gateway/reference",
            json!(["net-a", "link-a", legacy]),
        ),
        (
            "/expanded/gateway/reference/network_data",
            json!(["net-b", "link-b"]),
        ),
    ] {
        let mut malformed = payment.clone();
        *malformed.pointer_mut(path).unwrap() = positional;
        assert!(
            serde_json::from_value::<payment::PaymentResponse>(malformed).is_err(),
            "accepted positional record at {path}"
        );
    }
}

#[tokio::test]
async fn expansion_is_scoped_and_following_charges_use_nested_identifiers() {
    let (client, listener) = common::listener();
    let task = tokio::spawn(sequence::serve(
        listener,
        vec![
            (
                201,
                json!({"id":51,"status":"approved","expanded":{"gateway":{"reference":{
                    "network_transaction_id":"net-a","network_transaction_link_id":"link-a"
                }}}})
                .to_string(),
            ),
            (201, r#"{"id":52}"#.into()),
        ],
    ));
    let expanded = client
        .with_options(Options {
            expand_response_nodes: Some("gateway.reference".into()),
            ..Default::default()
        })
        .unwrap();
    let first = json!({"transaction_amount":10,"point_of_interaction":{
        "type":"CREDENTIAL_ON_FILE","sub_type":"unscheduled","transaction_data":{
            "first_transaction":true,"storage":"store","transaction_initiator":"customer"
        }
    }});
    let initial = expanded
        .payment()
        .create(
            &serde_json::from_value(first.clone()).unwrap(),
            &"first-charge".parse().unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(initial.status.as_deref(), Some("approved"));
    let reference = initial
        .expanded
        .unwrap()
        .gateway
        .unwrap()
        .reference
        .unwrap();
    let next = payment::Create {
        transaction_amount: Some("12".parse().unwrap()),
        point_of_interaction: Some(payment::PointOfInteractionRequest {
            kind: Some("CREDENTIAL_ON_FILE".into()),
            sub_type: Some("unscheduled".into()),
            transaction_data: Some(payment::TransactionDataRequest {
                first_transaction: Some(false),
                storage: Some("stored".into()),
                transaction_initiator: Some("merchant".into()),
                reference: Some(payment::ReferenceRequest {
                    id: Some(initial.id),
                }),
                network_data: Some(payment::NetworkDataRequest {
                    transaction_id: reference.network_transaction_id,
                    transaction_link_id: reference.network_transaction_link_id,
                }),
                ..Default::default()
            }),
            ..Default::default()
        }),
        ..Default::default()
    };
    let result = client
        .payment()
        .create(&next, &"next-charge".parse().unwrap())
        .await
        .unwrap();
    assert_eq!(result.id.as_str(), "52");
    assert!(result.expanded.is_none());
    let requests = task.await.unwrap();
    for req in &requests {
        assert_eq!(req.method, "POST");
        assert_eq!(req.target, "/v1/payments");
        assert!(!req.headers.contains_key("x-expand-responde-nodes"));
    }
    assert_eq!(
        requests[0].headers["x-expand-response-nodes"],
        "gateway.reference"
    );
    assert!(!requests[1].headers.contains_key("x-expand-response-nodes"));
    assert_eq!(requests[0].headers["x-idempotency-key"], "first-charge");
    assert_eq!(requests[1].headers["x-idempotency-key"], "next-charge");
    assert_eq!(
        serde_json::from_str::<Value>(&requests[0].body).unwrap(),
        first
    );
    assert_eq!(
        serde_json::from_str::<Value>(&requests[1].body).unwrap(),
        json!({
            "transaction_amount":12,"point_of_interaction":{
                "type":"CREDENTIAL_ON_FILE","sub_type":"unscheduled","transaction_data":{
                    "first_transaction":false,"reference":{"id":"51"},
                    "storage":"stored","transaction_initiator":"merchant",
                    "network_data":{"transaction_id":"net-a","transaction_link_id":"link-a"}
                }
            }
        })
    );
}
