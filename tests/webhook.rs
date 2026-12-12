//! Synthetic manifests signed independently with Python's hmac.digest.
//! Upstream case mapping and reproduction instructions live in docs/notifications.md.
use mercadopago::webhook::{Delivery, Notification, VerificationError, VerifiedManifest};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const KEY: &[u8] = b"public-vector";
const TAG: &str = "9f7945a773a7ef79c1296f378ebc52b6f650533a2b395c7f8e78f05c931613e7";
const SIGNATURE: &str =
    "ts=1742505638683,v1=9f7945a773a7ef79c1296f378ebc52b6f650533a2b395c7f8e78f05c931613e7";
const SECONDS: &str =
    "ts=1742505638,v1=c9bc6c7b7cd43077193258ae00601db7b30daf211af85ff19e0119410c1f7d97";
const WINDOW: Duration = Duration::from_secs(60);

fn now() -> SystemTime {
    UNIX_EPOCH + Duration::from_millis(1_742_505_638_683)
}

fn verify(signature: &str) -> Result<VerifiedManifest, VerificationError> {
    Delivery::from_values(&[signature], &["Req-7"], &["ord42"])?.verify_at(KEY, now(), WINDOW)
}

#[test]
fn lowercase_data_id() {
    assert!(verify(SIGNATURE).unwrap().matches_resource_id("ORD42"));
}

#[test]
fn uppercase_data_id_uses_documented_lowercase_only() {
    let delivery = Delivery::from_values(&[SIGNATURE], &["Req-7"], &["ORD42"]).unwrap();
    let verified = delivery.verify_at(KEY, now(), WINDOW).unwrap();
    assert_eq!(verified.canonical_data_id(), Some("ord42"));
    let raw_case =
        "ts=1742505638683,v1=d07197db36520de58aa89aa891525e8d1b352d8a8b6096e2bb48b304230c0e5a";
    let legacy = Delivery::from_values(&[raw_case], &["Req-7"], &["ORD42"]).unwrap();
    assert_eq!(
        legacy.verify_at(KEY, now(), WINDOW).unwrap_err(),
        VerificationError::SignatureMismatch
    );
}

#[test]
fn malformed_header() {
    for raw in [
        "garbage",
        "ts=abc,v1=00",
        "ts=-123456789,v1=1",
        "ts=18446744073709551616,v1=1",
        "ts=12345678901,v1=1",
        "ts=1742505638,v1=not-hex",
        "ts=1742505638,v1=",
        "ts=1742505638,\rv1=x",
    ] {
        assert_eq!(
            verify(raw).unwrap_err(),
            VerificationError::MalformedSignatureHeader
        );
    }
}

#[test]
fn missing_signature_including_qr_is_rejected() {
    for headers in [&[][..], &[""][..], &["  "][..]] {
        let result = Delivery::from_values(headers, &["Req-7"], &["ORD42"])
            .and_then(|delivery| delivery.verify(KEY, WINDOW));
        assert_eq!(
            result.unwrap_err(),
            VerificationError::MissingSignatureHeader
        );
    }
}

#[test]
fn missing_timestamp() {
    assert_eq!(
        verify(&format!("v1={TAG}")).unwrap_err(),
        VerificationError::MissingTimestamp
    );
}

#[test]
fn missing_hash() {
    assert_eq!(
        verify("ts=1742505638").unwrap_err(),
        VerificationError::MissingHash
    );
}

#[test]
fn modified_signature_and_wrong_secret() {
    for position in 0..TAG.len() {
        let mut bytes = TAG.as_bytes().to_vec();
        bytes[position] = if bytes[position] == b'a' { b'b' } else { b'a' };
        let changed = String::from_utf8(bytes).unwrap();
        assert_eq!(
            verify(&format!("ts=1742505638683,v1={changed}")).unwrap_err(),
            VerificationError::SignatureMismatch
        );
    }
    let d = Delivery::from_values(&[SIGNATURE], &["Req-7"], &["ord42"]).unwrap();
    assert_eq!(
        d.verify_at(b"other-vector", now(), WINDOW).unwrap_err(),
        VerificationError::SignatureMismatch
    );
    for secret in [&b""[..], &b"   "[..]] {
        assert_eq!(
            d.verify_at(secret, now(), WINDOW).unwrap_err(),
            VerificationError::InvalidSecret
        );
    }
}

#[test]
fn reject_old_and_future_headers() {
    let d = Delivery::from_values(&[SIGNATURE], &["Req-7"], &["ord42"]).unwrap();
    let drift = WINDOW + Duration::from_nanos(1);
    for clock in [
        now() + drift,
        now() - drift,
        UNIX_EPOCH - Duration::from_secs(1),
    ] {
        assert_eq!(
            d.verify_at(KEY, clock, WINDOW).unwrap_err(),
            VerificationError::TimestampOutOfTolerance
        );
    }
}

#[test]
fn allow_clock_boundary() {
    let d = Delivery::from_values(&[SIGNATURE], &["Req-7"], &["ord42"]).unwrap();
    for clock in [now() + WINDOW, now() - WINDOW, now()] {
        assert_eq!(d.verify_at(KEY, clock, WINDOW).unwrap().timestamp(), now());
    }
}

#[test]
fn omit_absent_data_id() {
    let raw =
        "ts=1742505638683,v1=aa7ade264b68fdfeff55776992c2b2006c35f7df98b5645540ceb2f0cb2502c7";
    let d = Delivery::from_values(&[raw], &["Req-7"], &[]).unwrap();
    let verified = d.verify_at(KEY, now(), WINDOW).unwrap();
    assert_eq!(verified.canonical_data_id(), None);
    assert!(!verified.matches_resource_id("ord42"));
    assert!(!verified.matches_resource_id(""));
}

#[test]
fn omit_absent_request_id() {
    let raw =
        "ts=1742505638683,v1=1c1b1d47410edec85f98bbed0618fa8e6c88c36339a193a78c05862c189b4e86";
    let d = Delivery::from_values(&[raw], &[], &["ORD42"]).unwrap();
    assert!(
        d.verify_at(KEY, now(), WINDOW)
            .unwrap()
            .matches_resource_id("ord42")
    );
}

#[test]
fn timestamp_only_cannot_bind_resource() {
    let raw =
        "ts=1742505638683,v1=3af1f482d15e3b1cb5f47391bc7a1e63866e4c4806ce2f481d0f4100ef126a3f";
    let d = Delivery::from_values(&[raw], &[""], &["   "]).unwrap();
    assert!(
        !d.verify_at(KEY, now(), WINDOW)
            .unwrap()
            .matches_resource_id("ord42")
    );
}

#[test]
fn order_and_payment_use_the_same_algorithm() {
    let raw =
        "ts=1742505638683,v1=db1f675b9a0cbb9b61c15d884118a6b7a3db76f902d42a2205793a0ac40bab76";
    let payment = Delivery::from_values(&[raw], &["Req-7"], &["24"]).unwrap();
    assert!(
        payment
            .verify_at(KEY, now(), WINDOW)
            .unwrap()
            .matches_resource_id("24")
    );
    assert!(verify(SIGNATURE).unwrap().matches_resource_id("ord42"));
}

#[test]
fn v1_and_v2_use_v1_only() {
    assert!(verify(&format!(" v2=aaaa , V1={TAG}, TS = 1742505638683 ")).is_ok());
}

#[test]
fn v2_only_is_unsupported() {
    assert_eq!(
        verify(&format!("ts=1742505638683,v2={TAG}")).unwrap_err(),
        VerificationError::MissingHash
    );
}

#[test]
fn framework_arrays_must_be_unambiguous() {
    let single = Delivery::from_values(&[SIGNATURE], &["Req-7"], &["ORD42"]).unwrap();
    assert!(single.verify_at(KEY, now(), WINDOW).is_ok());
    for duplicate in [
        Delivery::from_values(&[SIGNATURE, SIGNATURE], &[], &[]),
        Delivery::from_values(&[SIGNATURE], &["a", "b"], &[]),
        Delivery::from_values(&[SIGNATURE], &[], &["ord42", "ord42"]),
    ] {
        assert_eq!(duplicate.unwrap_err(), VerificationError::AmbiguousInput);
    }
    for repeated in [
        format!("{SIGNATURE},v1={TAG}"),
        format!("{SIGNATURE},TS=1742505638683"),
    ] {
        assert_eq!(
            verify(&repeated).unwrap_err(),
            VerificationError::AmbiguousInput
        );
    }
}

#[test]
fn issue_458_seconds_and_milliseconds() {
    let d = Delivery::from_values(&[SECONDS], &["Req-7"], &["ORD42"]).unwrap();
    let second = UNIX_EPOCH + Duration::from_secs(1_742_505_638);
    assert_eq!(d.verify_at(KEY, now(), WINDOW).unwrap().timestamp(), second);
    assert_eq!(
        d.verify_at(KEY, second + WINDOW + Duration::from_millis(1), WINDOW)
            .unwrap_err(),
        VerificationError::TimestampOutOfTolerance
    );
}

#[test]
fn issue_459_multibyte_digest_is_an_error() {
    for hash in [
        format!("é{}", "a".repeat(63)),
        format!("é{}", "a".repeat(62)),
    ] {
        assert_eq!(
            verify(&format!("ts=1742505638683,v1={hash}")).unwrap_err(),
            VerificationError::MalformedSignatureHeader
        );
    }
}

#[test]
fn forbid_manifest_field_injection() {
    for (request, id) in [
        ("", "ord42;request-id:Req-7"),
        ("Req-7\n", "ord42"),
        ("Req-7", "ord42,abc"),
        ("Req-7", "ord42\0"),
    ] {
        let result = Delivery::from_values(&[SIGNATURE], &[request], &[id])
            .and_then(|d| d.verify_at(KEY, now(), WINDOW));
        assert_eq!(result.unwrap_err(), VerificationError::InvalidIdentifier);
    }
}

#[test]
fn never_trust_body_or_debug_values() {
    let body = br#"{"type":"order","action":"order.processed","live_mode":false,"data":{"id":"ORD43","type":"qr","status":"processed"}}"#;
    let notification = Notification::parse(body).unwrap();
    let d = Delivery::from_values(&[SIGNATURE], &["Req-7"], &["ORD42"]).unwrap();
    let signed = d.verify_at(KEY, now(), WINDOW).unwrap();
    assert!(!signed.matches_resource_id(&notification.resource_id));
    assert_eq!(notification.topic, "order");
    assert_eq!(notification.action.as_deref(), Some("order.processed"));
    assert_eq!(notification.live_mode, Some(false));
    assert_eq!(notification.product.as_deref(), Some("qr"));
    assert_eq!(notification.id, None);
    let bad =
        Notification::parse(br#"{"type":"order","data":{"id":"wrong","id":"secret-marker"}}"#)
            .unwrap_err();
    let output = format!("{d:?} {signed:?} {notification:?} {bad:?} {bad}");
    for value in [
        "Req-7",
        "ORD42",
        "ord42",
        "ORD43",
        "secret-marker",
        "processed",
        TAG,
    ] {
        assert!(!output.contains(value));
    }
}

#[test]
fn preserve_unknown_notification_topics_and_integer_ids() {
    let n = Notification::parse(br#"{"id":99, "type":"future", "data":{"id":9007199254740993}}"#)
        .unwrap();
    assert_eq!(n.id.as_deref(), Some("99"));
    assert_eq!(n.resource_id, "9007199254740993");
    assert_eq!(n.topic, "future");
    for body in [
        r#"{"type":"order","data":{"id":3.14}}"#,
        r#"{"type":"order","data":{"id":""}}"#,
        r#"{"type":"order","data":{}}"#,
    ] {
        assert!(Notification::parse(body.as_bytes()).is_err());
    }
}

#[test]
fn v1_requires_lowercase_hex() {
    let header = format!("ts=1742505638683,v1={}", TAG.to_uppercase());
    assert_eq!(
        verify(&header).unwrap_err(),
        VerificationError::MalformedSignatureHeader
    );
}
