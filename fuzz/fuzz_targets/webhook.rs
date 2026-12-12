#![no_main]
//! Raw JSON bodies and newline-delimited signature, request ID and query ID.
use cifra_sur::webhook::{Delivery, Notification, VerificationError};
use libfuzzer_sys::fuzz_target;
use std::time::{Duration, UNIX_EPOCH};

fuzz_target!(|input: &[u8]| {
    if let Ok(notification) = Notification::parse(input) {
        assert_ne!(notification.topic.trim(), "");
        assert_ne!(notification.resource_id, "");
        assert!(notification.resource_id.is_ascii());
    }
    let Ok(raw) = std::str::from_utf8(input) else {
        return;
    };
    let mut lines = raw.splitn(3, '\n');
    let signature = lines.next().unwrap_or_default();
    let request_id = lines.next().unwrap_or("Req-7");
    let data_id = lines.next().unwrap_or("ORD42");
    let Ok(delivery) = Delivery::from_values(&[signature], &[request_id], &[data_id]) else {
        return;
    };
    let now = UNIX_EPOCH + Duration::from_millis(1_742_505_638_683);
    let tolerance = Duration::from_secs(60);
    if let Ok(manifest) = delivery.verify_at(b"public-vector", now, tolerance) {
        assert!(manifest.timestamp() >= now - tolerance);
        assert!(manifest.timestamp() <= now + tolerance);
        assert!(!manifest.matches_resource_id(""));
        assert_eq!(
            manifest.matches_resource_id(data_id),
            !data_id.trim().is_empty()
        );
        assert_eq!(
            delivery.verify_at(b"public-vector", now + Duration::from_secs(121), tolerance),
            Err(VerificationError::TimestampOutOfTolerance)
        );
    }
});
