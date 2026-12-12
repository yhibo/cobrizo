//! Explicitly opt-in, read-only checks of pre-existing, dedicated test resources.
#![cfg(feature = "sandbox")]

use cobrizo::{Client, Id};

fn required(name: &str) -> Result<String, &'static str> {
    std::env::var(name)
        .ok()
        .filter(|s| !s.trim().is_empty())
        .ok_or("incomplete private test configuration")
}

#[tokio::test]
#[ignore = "requires a confirmed Argentine test application, seller, register and order"]
async fn isolated_qr_readback() -> Result<(), Box<dyn std::error::Error>> {
    if std::env::var_os("CI").is_some()
        || required("COBRIZO_TEST_CONTEXT")? != "confirmed-dedicated-mla-qr-test"
    {
        return Err("sandbox readback disabled".into());
    }
    let seller: Id = required("COBRIZO_TEST_SELLER")?.parse()?;
    let app: Id = required("COBRIZO_TEST_APPLICATION")?.parse()?;
    let register: Id = required("COBRIZO_TEST_REGISTER")?.parse()?;
    let order_id: Id = required("COBRIZO_TEST_ORDER")?.parse()?;
    let client = Client::new(&required("COBRIZO_TEST_ACCESS_TOKEN")?)?;
    let user = client.user().get().await?;
    if user.id != seller
        || user.site_id.as_deref() != Some("MLA")
        || !user
            .tags
            .is_some_and(|tags| tags.iter().any(|s| s == "test_user"))
    {
        return Err("seller was not independently identified as a test user".into());
    }
    let pos = client.qr().get_register(&register).await?;
    if pos.user_id.as_ref() != Some(&seller) || pos.id != register {
        return Err("unexpected register ownership".into());
    }
    let order = client.qr().get(&order_id).await?;
    if order.id != order_id
        || order.kind.as_deref() != Some("qr")
        || order.user_id.as_ref() != Some(&seller)
        || order
            .integration_data
            .and_then(|data| data.application_id)
            .as_ref()
            != Some(&app)
        || order
            .config
            .as_ref()
            .is_none_or(|cfg| Some(&cfg.qr.external_pos_id) != pos.external_id.as_ref())
    {
        return Err("unexpected test order identity".into());
    }
    Ok(())
}
