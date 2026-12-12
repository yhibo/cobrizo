//! Serialize a payment and a partial refund entirely in memory.
use cifra_sur::{NumberAmount, payment, payment_refund};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let amount: NumberAmount = "19.95".parse()?;
    let payment = payment::Create {
        transaction_amount: Some(amount),
        external_reference: Some("local-example".into()),
        ..Default::default()
    };
    let partial = payment_refund::Create {
        amount: "4.20".parse()?,
    };
    let body = serde_json::to_string(&payment)?;
    assert!(body.contains(r#""transaction_amount":19.95"#));
    assert_eq!(serde_json::to_string(&partial)?, r#"{"amount":4.20}"#);
    println!("Verified numeric payment and partial refund amounts locally.");
    Ok(())
}
