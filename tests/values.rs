use cobrizo::{Amount, Currency, Field, Id, IdempotencyKey, NumberAmount};
use proptest::prelude::*;
use serde_json::{from_str, to_string};

#[test]
fn exact_amounts_for_orders_and_payments() {
    for s in ["0", "0.10", "9007199254740993.01", "123456789.12345678"] {
        assert_eq!(
            to_string(&s.parse::<Amount>().unwrap()).unwrap(),
            format!("\"{s}\"")
        );
        assert_eq!(to_string(&s.parse::<NumberAmount>().unwrap()).unwrap(), s);
        assert_eq!(from_str::<Amount>(s).unwrap().as_str(), s);
    }
    for bad in [
        "", "1e2", "-10", "1.", "00.10", " 1", "NaN", "+1", "1,2", ".25", "1.2.3", "0x1",
    ] {
        assert!(bad.parse::<Amount>().is_err(), "{bad}");
    }
}
#[test]
fn identifier_and_header_boundaries() {
    for bad in ["", ".", "..", "a\rb", "a\nb"] {
        assert!(bad.parse::<Id>().is_err());
        assert!(bad.parse::<IdempotencyKey>().is_err());
    }
    assert!("a".repeat(129).parse::<IdempotencyKey>().is_err());
    assert_eq!(
        from_str::<Id>("9007199254740993").unwrap().as_str(),
        "9007199254740993"
    );
    assert!("ARS".parse::<Currency>().is_ok());
    assert!("xxx".parse::<Currency>().is_err());
    let key: IdempotencyKey = "do-not-log".parse().unwrap();
    assert!(!format!("{key:?}").contains("do-not-log"));
}
#[test]
fn omission_differs_from_clearing() {
    #[derive(serde::Serialize)]
    struct Patch {
        #[serde(skip_serializing_if = "Field::is_omitted")]
        name: Field<String>,
    }
    for (name, expected) in [
        (Field::Omitted, "{}"),
        (Field::Null, r#"{"name":null}"#),
        (Field::Value("abc".into()), r#"{"name":"abc"}"#),
    ] {
        assert_eq!(to_string(&Patch { name }).unwrap(), expected);
    }
}
proptest! {
    #[test]
    fn decimal_roundtrip(whole in any::<u64>(), cents in 0..100u8) {
        let raw=format!("{whole}.{cents:02}");
        let value=from_str::<NumberAmount>(&raw).unwrap();
        prop_assert_eq!(to_string(&value).unwrap(),raw);
    }
}

#[test]
fn numeric_objects_and_fractional_identifiers_are_not_scalars() {
    for invalid in [
        r#"{"$serde_json::private::Number":"10"}"#,
        "[]",
        "{}",
        "true",
    ] {
        assert!(from_str::<Amount>(invalid).is_err());
        assert!(from_str::<Id>(invalid).is_err());
    }
    for invalid in ["1.2", "-2", "1e5"] {
        assert!(from_str::<Id>(invalid).is_err());
    }
}

#[test]
fn minor_units_are_exact_and_never_round_or_wrap() {
    for (text, scale, expected) in [
        ("1", 0, Some(1)),
        ("1", 2, Some(100)),
        ("1.0", 2, Some(100)),
        ("1.00", 2, Some(100)),
        ("1.000", 2, None),
        ("1.001", 2, None),
        ("1.001", 3, Some(1_001)),
        ("0.01", 0, None),
        ("9007199254740993.01", 2, Some(900_719_925_474_099_301)),
        ("184467440737095516.15", 2, Some(u64::MAX)),
        ("184467440737095516.16", 2, None),
        ("18446744073709551616", 0, None),
        ("0", u8::MAX, Some(0)),
        ("1", u8::MAX, None),
    ] {
        let amount: Amount = text.parse().unwrap();
        assert_eq!(amount.to_minor_units(scale), expected);
        assert_eq!(NumberAmount::from(amount).to_minor_units(scale), expected);
    }
}
