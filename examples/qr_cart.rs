//! One local ticket, three presentation modes and four alternative wallet prices.
#[path = "support/server.rs"]
pub mod server;

use cobrizo::{
    Amount, Id, IdempotencyKey,
    qr::{CreateOrder, Discount, DiscountMethod, Item, Mode, Order},
};
use serde_json::{Value, json};
use server::{Step, simulate};
use std::time::Duration;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

// Print this on the merchant's display. The wallet controls its own layout.
fn ticket(items: &[Item], total: &Amount) -> Result<()> {
    println!("Merienda Cobrizo                         ARS");
    println!("--------------------------------------------");
    let mut sum = 0_u64;
    for item in items {
        let unit = item.unit_price.to_minor_units(2).ok_or("invalid price")?;
        let line = unit
            .checked_mul(item.quantity.into())
            .ok_or("line overflow")?;
        sum = sum.checked_add(line).ok_or("cart overflow")?;
        println!(
            "{:<16} {:>2} × {:>8}   {:>7}.{:02}",
            item.title,
            item.quantity,
            item.unit_price.as_str(),
            line / 100,
            line % 100
        );
    }
    if total.to_minor_units(2) != Some(sum) {
        return Err("cart total differs".into());
    }
    println!("--------------------------------------------");
    println!("Total before offers             {:>12}", total.as_str());
    Ok(())
}

// The fixture models a single QR payment at a specific Argentine test register.
struct Cart<'a> {
    reference: &'a str,
    mode: &'a str,
    items: &'a [Item],
    total: &'a Amount,
}

impl Cart<'_> {
    fn verify<'a>(&self, order: &'a Order, state: &str) -> Result<&'a Id> {
        let [payment] = order.transactions.payments.as_slice() else {
            return Err("expected exactly one QR payment".into());
        };
        let register = &order.config.as_ref().ok_or("missing register")?.qr;
        let application = order
            .integration_data
            .as_ref()
            .and_then(|i| i.application_id.as_ref());
        if order.live_mode != Some(false)
            || payment.live_mode != Some(false)
            || order.user_id.as_ref().map(Id::as_str) != Some("1001")
            || application.map(Id::as_str) != Some("1002")
            || order.kind.as_deref() != Some("qr")
            || register.external_pos_id != "POS123"
            || register.mode.as_deref() != Some(self.mode)
            || order.country_code.as_deref() != Some("ARG")
            || order.currency.as_ref().map(|c| c.as_str()) != Some("ARS")
            || order.external_reference.as_deref() != Some(self.reference)
            || order.id == payment.id
        {
            return Err("unexpected QR account, register or order".into());
        }
        if order.total_amount.as_ref() != Some(self.total)
            || &payment.amount != self.total
            || serde_json::to_value(&order.items)? != serde_json::to_value(self.items)?
        {
            return Err("cart lines or amount changed".into());
        }

        // A wallet offer is distinct from a discount applied to an actual payment.
        // Check the method and exact replacement price together, in any order.
        let offers = &order
            .discounts
            .as_ref()
            .ok_or("missing prices")?
            .payment_methods;
        let prices = [
            ("account_money", 495_000),
            ("credit_card", 540_000),
            ("debit_card", 510_000),
            ("prepaid_card", 520_000),
        ];
        if offers.len() != prices.len()
            || !prices.iter().all(|(kind, price)| {
                offers.iter().any(|offer| {
                    offer.kind == *kind && offer.new_total_amount.to_minor_units(2) == Some(*price)
                })
            })
        {
            return Err("unexpected wallet prices".into());
        }

        // Missing amounts alone cannot establish an unpaid state. Require matching
        // status details and reject any evidence of payment or refund activity.
        if order.status != state
            || order.status_detail.as_deref() != Some(state)
            || payment.status != state
            || !matches!(
                (state, payment.status_detail.as_deref()),
                ("created", Some("created" | "ready_to_process"))
                    | ("canceled", Some("canceled_by_api"))
            )
            || payment.payment_method.is_some()
            || payment.reference_id.is_some()
            || !payment.discounts.is_empty()
            || !order.transactions.refunds.is_empty()
            || [
                &order.total_paid_amount,
                &payment.paid_amount,
                &payment.refunded_amount,
            ]
            .into_iter()
            .flatten()
            .any(|a| a.to_minor_units(2) != Some(0))
        {
            return Err("inconsistent or potentially paid QR order".into());
        }
        Ok(&payment.id)
    }
}

fn prices() -> Value {
    json!({"payment_methods":[
        {"type":"account_money","new_total_amount":"4950.00"},
        {"type":"credit_card","new_total_amount":"5400.00"},
        {"type":"debit_card","new_total_amount":"5100.00"},
        {"type":"prepaid_card","new_total_amount":"5200.00"}
    ]})
}

fn snapshot(name: &str, items: &[Item], state: &str) -> Value {
    let detail = if state == "created" {
        "ready_to_process"
    } else {
        "canceled_by_api"
    };
    json!({
        "id":format!("ORD{name}"),"type":"qr","status":state,"status_detail":state,"live_mode":false,
        "user_id":"1001","integration_data":{"application_id":"1002"},"country_code":"ARG",
        "currency":"ARS","config":{"qr":{"external_pos_id":"POS123","mode":name}},
        "external_reference":format!("cart_{name}"),"items":items,"discounts":prices(),
        "total_amount":"5500.00",
        "transactions":{"payments":[{
            "id":format!("PAY{name}"),"status":state,"status_detail":detail,
            "amount":"5500.00","live_mode":false
        }]}
    })
}

async fn run(mode: Mode, items: &[Item]) -> Result<()> {
    let name = match mode {
        Mode::Static => "static",
        Mode::Dynamic => "dynamic",
        Mode::Hybrid => "hybrid",
    };
    let reference = format!("cart_{name}");
    let create: IdempotencyKey = format!("create-{name}").parse()?;
    let cancel: IdempotencyKey = format!("cancel-{name}").parse()?;
    let mut cart = CreateOrder::new(&reference, "POS123", mode, items.to_vec())?;
    cart.description = Some("Merienda Cobrizo".into());
    cart.expiration_time = Some(Duration::from_secs(900));
    for (method, price) in [
        (DiscountMethod::AccountMoney, "4950.00"),
        (DiscountMethod::CreditCard, "5400.00"),
        (DiscountMethod::DebitCard, "5100.00"),
        (DiscountMethod::PrepaidCard, "5200.00"),
    ] {
        // The new price replaces the whole total for this method only.
        cart.discounts.push(Discount {
            method,
            new_total_amount: price.parse()?,
        });
    }
    cart.validate()?;
    if mode == Mode::Static {
        ticket(items, cart.total_amount())?;
    }
    let body = json!({
        "type":"qr","external_reference":reference,"description":"Merienda Cobrizo",
        "expiration_time":"PT900S","items":items,"config":{"qr":{"external_pos_id":"POS123","mode":name}},
        "total_amount":"5500.00","transactions":{"payments":[{"amount":"5500.00"}]},
        "discounts":prices()
    });
    let expected = Cart {
        reference: &reference,
        mode: name,
        items,
        total: cart.total_amount(),
    };
    let path = format!("/v1/orders/ORD{name}");
    let mut created = snapshot(name, items, "created");
    if mode != Mode::Static {
        created["type_response"] = json!({"qr_data":"fixture-only"});
    }
    let canceled = snapshot(name, items, "canceled");
    let (client, worker) = simulate(vec![
        Step::json("POST", "/v1/orders", Some(&create), body, created),
        Step::get(&path, snapshot(name, items, "created")),
        Step::post(
            &format!("{path}/cancel"),
            &cancel,
            vec![],
            Some(canceled.clone()),
        ),
        Step::get(&path, canceled),
    ])
    .await?;

    let qr = client.qr();
    let order = qr.create(&cart, &create).await?;
    let payment_id = expected.verify(&order, "created")?;
    // Static uses the register's reusable QR. Hybrid accepts either code.
    if order.qr_data().is_some() != (mode != Mode::Static) {
        return Err("unexpected QR presentation".into());
    }
    let current = qr.get(&order.id).await?;
    if current.id != order.id || expected.verify(&current, "created")? != payment_id {
        return Err("order or payment ID changed before cancellation".into());
    }

    // This sale was abandoned. A cancellation conflict requires a fresh lookup.
    let ack = qr.cancel(&order.id, &cancel).await?;
    let last = qr.get(&order.id).await?;
    for response in [&ack, &last] {
        if response.id != order.id || expected.verify(response, "canceled")? != payment_id {
            return Err("order or payment ID changed after cancellation".into());
        }
    }
    worker.await??;
    println!("{name} QR · itemized order canceled before payment");
    Ok(())
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    let items = [
        Item::new("Medialuna", "1000.00".parse()?, 2, "unit"),
        Item::new("Café", "2000.00".parse()?, 1, "unit"),
        Item::new("Pan", "1500.00".parse()?, 1, "unit"),
    ];
    for mode in [Mode::Static, Mode::Dynamic, Mode::Hybrid] {
        run(mode, &items).await?;
    }
    Ok(())
}

#[test]
fn reject_a_mismatched_ticket() -> Result<()> {
    assert!(
        ticket(
            &[Item::new("A", "0.01".parse()?, 2, "unit")],
            &"0.01".parse()?
        )
        .is_err()
    );
    Ok(())
}

#[test]
fn reject_mismatches_before_canceling() -> Result<()> {
    let items = [Item::new("Sample", "5500.00".parse()?, 1, "unit")];
    let total = "5500.00".parse()?;
    let cart = Cart {
        reference: "cart_hybrid",
        mode: "hybrid",
        items: &items,
        total: &total,
    };
    let original = snapshot("hybrid", &items, "created");
    let mut reordered = original.clone();
    reordered["discounts"]["payment_methods"]
        .as_array_mut()
        .ok_or("missing prices")?
        .reverse();
    cart.verify(&serde_json::from_value(reordered)?, "created")?;

    let payment = &original["transactions"]["payments"][0];
    for (path, value) in [
        ("/user_id", json!("other")),
        ("/integration_data/application_id", json!("other")),
        ("/config/qr/external_pos_id", json!("other")),
        ("/config/qr/mode", json!("static")),
        ("/currency", json!("USD")),
        ("/country_code", json!("BRA")),
        ("/external_reference", json!("other")),
        ("/items/0/quantity", json!(2)),
        ("/live_mode", json!(true)),
        ("/status_detail", json!("processed")),
        ("/transactions/payments", json!([payment, payment])),
        ("/transactions/payments/0/live_mode", json!(true)),
        (
            "/transactions/payments/0/status_detail",
            json!("accredited"),
        ),
        ("/discounts/payment_methods/1/type", json!("account_money")),
        (
            "/discounts/payment_methods/2/new_total_amount",
            json!("5100.01"),
        ),
        (
            "/discounts/payment_methods/3/new_total_amount",
            json!("5200.001"),
        ),
    ] {
        let mut altered = original.clone();
        *altered.pointer_mut(path).ok_or("missing fixture field")? = value;
        let order = serde_json::from_value(altered)?;
        assert!(cart.verify(&order, "created").is_err(), "{path}");
    }
    for path in [
        "/total_paid_amount",
        "/transactions/payments/0/paid_amount",
        "/transactions/payments/0/refunded_amount",
    ] {
        let mut altered = original.clone();
        let (parent, field) = path.rsplit_once('/').ok_or("missing fixture path")?;
        altered
            .pointer_mut(parent)
            .ok_or("missing fixture object")?[field] = json!("0.01");
        assert!(
            cart.verify(&serde_json::from_value(altered)?, "created")
                .is_err(),
            "{path}"
        );
    }
    Ok(())
}
