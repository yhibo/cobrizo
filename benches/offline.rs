//! CPU-side costs for a fixed local fixture. No network or runtime.
use cobrizo::{
    qr::{CreateOrder, Item, Mode, Order},
    webhook::Delivery,
};
use stats_alloc::{INSTRUMENTED_SYSTEM, Region, StatsAlloc};
use std::{
    alloc::System,
    hint::black_box,
    time::{Duration, Instant, UNIX_EPOCH},
};

#[global_allocator]
static GLOBAL: &StatsAlloc<System> = &INSTRUMENTED_SYSTEM;

fn measure<T>(label: &str, mut run: impl FnMut() -> T) {
    const N: usize = 10_000;
    black_box(run());
    let region = Region::new(GLOBAL);
    let start = Instant::now();
    for _ in 0..N {
        black_box(run());
    }
    let ns = start.elapsed().as_nanos() / N as u128;
    let stats = region.change();
    println!(
        "{label}  {ns} ns/op  {} allocations/op  {} reallocations/op  {} B allocated/op",
        stats.allocations / N,
        stats.reallocations / N,
        stats.bytes_allocated / N
    );
}

fn main() {
    measure("build and encode", || {
        let item = Item::new("Sample", "24.99".parse().unwrap(), 2, "unit");
        let order =
            CreateOrder::new("example_sale", "TESTPOS01", Mode::Hybrid, vec![item]).unwrap();
        serde_json::to_vec(&order).unwrap()
    });
    let response = r#"{"id":"ORD1","status":"created","type":"qr","currency":"ARS","external_reference":"example_sale","total_amount":"49.98","transactions":{"payments":[{"id":"PAY1","amount":"49.98","status":"created"}]}}"#;
    measure("decode order", || {
        serde_json::from_str::<Order>(black_box(response)).unwrap()
    });
    let signature =
        "ts=1742505638683,v1=9f7945a773a7ef79c1296f378ebc52b6f650533a2b395c7f8e78f05c931613e7";
    let now = UNIX_EPOCH + Duration::from_millis(1_742_505_638_683);
    measure("verify webhook", || {
        Delivery::from_values(&[black_box(signature)], &["Req-7"], &["ord42"])
            .unwrap()
            .verify_at(b"public-vector", now, Duration::from_secs(60))
            .unwrap()
    });
}
