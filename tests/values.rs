use cifra_sur::{Amount, Currency, Field, Id, IdempotencyKey, NumberAmount};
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
