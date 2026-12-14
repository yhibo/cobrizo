//! Provision a synthetic branch and attended register. Retire both after use.
#[path = "support/server.rs"]
pub mod server;

use cobrizo::qr::{
    Hours, Location, OperatingMode, RegisterRequest, RegisterSearch, RegisterUpdate, StoreRef,
    StoreRequest, StoreUpdate, Weekday,
};
use serde_json::{Value, json};
use server::{Step, simulate};

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let seller = "42".parse()?;
    let branch = StoreRequest {
        name: "Cobrizo".into(),
        external_id: "STORE01".into(),
        business_hours: [(
            Weekday::Monday,
            vec![Hours {
                open: "09:00".into(),
                close: "18:00".into(),
            }],
        )]
        .into(),
        location: Location {
            street_number: "003".into(),
            street_name: "Example".into(),
            city_name: "Sample".into(),
            state_name: "Sample".into(),
            latitude: -30.3,
            longitude: -64.1,
            reference: None,
        },
    };
    // These keys belong to three distinct POS writes. Store creation has no key.
    let create = "fixture-pos-create".parse()?;
    let update = "fixture-pos-update".parse()?;
    let delete = "fixture-pos-delete".parse()?;
    let store = json!({"id":7,"external_id":"STORE01","name":"Cobrizo"});
    let pos = json!({"id":9,"store_id":"7","external_id":"POS123","status":"active",
        "qr_response":{"qr_code":"synthetic-static-value"}});
    let page = json!({"total":1,"limit":30,"offset":0});
    let (client, worker) = simulate(vec![
        Step::json(
            "POST",
            "/users/42/stores",
            None,
            serde_json::to_value(&branch)?,
            store.clone(),
        )
        .status(201),
        Step::get("/stores/7", store.clone()),
        Step::get(
            "/users/42/stores/search?external_id=STORE01",
            json!({"paging":page,"results":[store]}),
        ),
        Step::json(
            "PUT",
            "/users/42/stores/7",
            None,
            json!({"name":"Centro"}),
            json!({"id":7,"name":"Centro"}),
        ),
        Step::json(
            "POST",
            "/v2/pos",
            Some(&create),
            json!({"store_id":"7","external_id":"POS123",
            "config":{"qr":{"operating_mode":"pdv"}}}),
            pos.clone(),
        )
        .status(201),
        Step::get("/v2/pos/9", pos.clone()),
        Step::get(
            "/v2/pos?external_id=POS123&limit=30",
            json!({"paging":page,"data":[pos]}),
        ),
        Step::json(
            "PATCH",
            "/v2/pos/9",
            Some(&update),
            json!({"external_store_id":"STORE01","name":"Caja 1"}),
            json!({"id":9,"name":"Caja 1"}),
        ),
        Step::request(
            "DELETE",
            "/v2/pos/9",
            Some(&delete),
            vec![],
            Some(Value::Null),
        )
        .status(204),
        Step::request(
            "DELETE",
            "/users/42/stores/7",
            None,
            vec![],
            Some(json!({"store":7,"user":42})),
        ),
    ])
    .await?;

    let qr = client.qr();
    let store = qr.create_store(&seller, &branch).await?;
    let fetched = qr.get_store(&store.id).await?;
    assert_eq!(
        fetched.external_id.as_deref(),
        Some(branch.external_id.as_str())
    );
    let found = qr.search_stores(&seller, Some(&branch.external_id)).await?;
    assert_eq!(found.results.len(), 1);
    assert_eq!(found.results[0].id, store.id);
    let rename = StoreUpdate {
        name: Some("Centro".into()),
        ..Default::default()
    };
    let renamed = qr.update_store(&seller, &store.id, &rename).await?;
    assert_eq!(renamed.name, rename.name);

    let request =
        RegisterRequest::new(StoreRef::Id(store.id.clone()), "POS123", OperatingMode::Pdv);
    let register = qr.create_register(&request, &create).await?;
    // Render the static code verbatim in the store. Keep it out of logs.
    assert!(register.qr_response.and_then(|r| r.qr_code).is_some());
    let current = qr.get_register(&register.id).await?;
    assert_eq!(current.store_id.as_ref(), Some(&store.id));
    let search = RegisterSearch {
        external_id: Some("POS123".into()),
        limit: Some(30),
        ..Default::default()
    };
    let matches = qr.search_registers(&search).await?;
    assert_eq!(matches.data.len(), 1);
    assert_eq!(matches.data[0].id, register.id);
    let mut patch = RegisterUpdate::new(StoreRef::External(branch.external_id));
    patch.name = Some("Caja 1".into());
    let renamed = qr.update_register(&register.id, &patch, &update).await?;
    assert_eq!(renamed.name, patch.name);

    // Only these disposable fixtures are removed, in dependency order.
    qr.delete_register(&register.id, &delete).await?;
    let deleted = qr.delete_store(&seller, &store.id).await?;
    assert_eq!((deleted.store, deleted.user), (store.id, seller));
    worker.await??;
    println!("Verified the store and reusable QR register lifecycle locally.");
    Ok(())
}
