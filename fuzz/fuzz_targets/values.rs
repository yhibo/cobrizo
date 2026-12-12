#![no_main]
//! Exercise both API wire decoding and explicit conversions from plain text.
use cifra_sur::{Amount, Id, NumberAmount};
use libfuzzer_sys::fuzz_target;

fn check_amount(amount: &Amount) {
    let digits = amount.as_str();
    assert!(digits.bytes().all(|b| b.is_ascii_digit() || b == b'.'));
    let quoted = serde_json::to_string(amount).expect("representable amount");
    assert_eq!(quoted, format!("\"{digits}\""));
    let numeric = NumberAmount::from(amount.clone());
    let encoded = serde_json::to_string(&numeric).expect("representable number");
    assert_eq!(encoded, digits);
    assert_eq!(
        serde_json::from_str::<Amount>(&encoded).expect("numeric amount"),
        *amount
    );
}

fn check_id(id: &Id) {
    let text = id.as_str();
    assert_ne!(text.trim(), "");
    assert!(!text.chars().any(char::is_control));
    assert!(!matches!(text, "." | ".."));
    let encoded = serde_json::to_vec(id).expect("representable ID");
    assert_eq!(
        serde_json::from_slice::<Id>(&encoded).expect("JSON identifier"),
        *id
    );
}

fuzz_target!(|input: &[u8]| {
    if let Ok(amount) = serde_json::from_slice::<Amount>(input) {
        check_amount(&amount);
    }
    if let Ok(id) = serde_json::from_slice::<Id>(input) {
        check_id(&id);
    }
    if let Ok(text) = std::str::from_utf8(input) {
        if let Ok(amount) = text.parse::<Amount>() {
            check_amount(&amount);
        }
        if let Ok(id) = text.parse::<Id>() {
            check_id(&id);
        }
    }
});
