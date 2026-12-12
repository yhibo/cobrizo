//! Check a public v1 signature vector offline. No credentials, clock or network needed.
use std::time::{Duration, UNIX_EPOCH};

use cobrizo::webhook::Delivery;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Synthetic inputs from the independently signed vector in tests/webhook.rs.
    // In a server, pass all header and query values as received, including duplicates.
    let signatures = [concat!(
        "ts=1742505638683,v1=",
        "9f7945a773a7ef79c1296f378ebc52b6f650533a2b395c7f8e78f05c931613e7"
    )];
    let request_ids = ["Req-7"];
    let query_ids = ["ord42"];
    let delivery = Delivery::from_values(&signatures, &request_ids, &query_ids)?;
    let received_at = UNIX_EPOCH + Duration::from_millis(1_742_505_638_683);
    let tolerance = Duration::from_secs(60);
    let manifest = delivery.verify_at(b"public-vector", received_at, tolerance)?;

    // Only the expected resource may advance to an authenticated lookup.
    if !manifest.matches_resource_id("ORD42") || manifest.matches_resource_id("ORD99") {
        return Err("unexpected resource binding".into());
    }
    let altered = Delivery::from_values(&signatures, &request_ids, &["ord99"])?;
    if altered
        .verify_at(b"public-vector", received_at, tolerance)
        .is_ok()
    {
        return Err("altered query ID passed verification".into());
    }
    println!("Verified a signed webhook and rejected an altered ID. Payment status is unknown.");
    Ok(())
}
