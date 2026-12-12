//! Verify an incoming v1 Webhook manifest and parse an **untrusted** notification.
//!
//! A signature covers the query ID, request ID and timestamp when present.
//! It does **not** cover the JSON, the topic, the original letter case of the ID,
//! or proof of payment. Match against a locally stored ID, deduplicate, then
//! fetch the resource with your authenticated client. Reject missing or invalid
//! signatures, including on QR routes. See `docs/notifications.md` for product
//! caveats and the separate reconciliation procedure.
//!
//! ```
//! use mercadopago::webhook::{Delivery, VerificationError};
//! use std::time::Duration;
//!
//! fn matches_order(
//!     signatures: &[&str], request_ids: &[&str], query_ids: &[&str],
//!     signing_key: &[u8], stored_id: &str,
//! ) -> Result<bool, VerificationError> {
//!     let manifest = Delivery::from_values(signatures, request_ids, query_ids)?
//!         .verify(signing_key, Duration::from_secs(300))?;
//!     Ok(manifest.matches_resource_id(stored_id))
//! }
//! # assert_eq!(matches_order(&[], &[], &[], b"", "ORD1"), Err(VerificationError::MissingSignatureHeader));
//! ```

use hmac::{Hmac, KeyInit, Mac};
use serde::Deserialize;
use sha2::Sha256;
use std::{
    fmt,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

/// A verification failure. No untrusted input is included in diagnostics.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum VerificationError {
    /// No nonempty signature header was received.
    MissingSignatureHeader,
    /// The header has invalid syntax or an unsupported timestamp length.
    MalformedSignatureHeader,
    /// No timestamp field was present.
    MissingTimestamp,
    /// No supported signature version was present.
    MissingHash,
    /// The supplied v1 tag did not authenticate the manifest.
    SignatureMismatch,
    /// The delivery is too old or too far in the future.
    TimestampOutOfTolerance,
    /// Repeated header, query parameter, timestamp or v1 tag.
    AmbiguousInput,
    /// An identifier cannot be included in a manifest safely.
    InvalidIdentifier,
    /// The signing key was empty or invalid.
    InvalidSecret,
}

impl fmt::Display for VerificationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::MissingSignatureHeader => "missing webhook signature",
            Self::MalformedSignatureHeader => "malformed webhook signature",
            Self::MissingTimestamp => "missing webhook timestamp",
            Self::MissingHash => "missing v1 signature",
            Self::SignatureMismatch => "webhook signature mismatch",
            Self::TimestampOutOfTolerance => "webhook timestamp outside tolerance",
            Self::AmbiguousInput => "repeated webhook field",
            Self::InvalidIdentifier => "invalid webhook identifier",
            Self::InvalidSecret => "invalid webhook signing key",
        })
    }
}
impl std::error::Error for VerificationError {}

/// Unverified fields borrowed from a single incoming HTTP request.
#[derive(Clone, Copy)]
pub struct Delivery<'a> {
    signature: &'a str,
    request_id: Option<&'a str>,
    data_id: Option<&'a str>,
}

impl fmt::Debug for Delivery<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Delivery([redacted])")
    }
}

impl<'a> Delivery<'a> {
    /// Pass all values of `x-signature`, `x-request-id` and the decoded `data.id`
    /// query parameter in that order. Use an empty slice for an absent field.
    /// Never substitute a body ID or combine repeated headers.
    ///
    /// # Errors
    ///
    /// Rejects ambiguous fields, missing signatures and unsafe identifiers.
    pub fn from_values(
        signatures: &[&'a str],
        request_ids: &[&'a str],
        data_ids: &[&'a str],
    ) -> Result<Self, VerificationError> {
        let signature = single(signatures)?.ok_or(VerificationError::MissingSignatureHeader)?;
        let request_id = single(request_ids)?;
        let data_id = single(data_ids)?;
        for id in [request_id, data_id].into_iter().flatten() {
            if !valid_id(id) {
                return Err(VerificationError::InvalidIdentifier);
            }
        }
        Ok(Self {
            signature,
            request_id,
            data_id,
        })
    }

    /// Verify with the application Webhook signing key and the system clock.
    /// A tolerance bounds clock drift in both directions. Deduplicate separately.
    ///
    /// # Errors
    ///
    /// Returns a [`VerificationError`] for any invalid, missing or stale signature.
    pub fn verify(
        &self,
        secret: &[u8],
        tolerance: Duration,
    ) -> Result<VerifiedManifest, VerificationError> {
        self.verify_at(secret, SystemTime::now(), tolerance)
    }

    /// Verify against a trusted receipt time, e.g. from an injected clock.
    /// Never take `now` from the sender.
    ///
    /// # Errors
    ///
    /// Returns a [`VerificationError`] if parsing, authentication or freshness fails.
    pub fn verify_at(
        &self,
        secret: &[u8],
        now: SystemTime,
        tolerance: Duration,
    ) -> Result<VerifiedManifest, VerificationError> {
        let (ts, tag) = parse_header(self.signature)?;
        if secret.iter().all(u8::is_ascii_whitespace) {
            return Err(VerificationError::InvalidSecret);
        }
        let mut mac =
            Hmac::<Sha256>::new_from_slice(secret).map_err(|_| VerificationError::InvalidSecret)?;
        // The product guides specify lowercase for data.id only.
        let data_id = self.data_id.map(str::to_ascii_lowercase);
        if let Some(id) = &data_id {
            mac.update(b"id:");
            mac.update(id.as_bytes());
            mac.update(b";");
        }
        if let Some(id) = self.request_id {
            mac.update(b"request-id:");
            mac.update(id.as_bytes());
            mac.update(b";");
        }
        mac.update(b"ts:");
        mac.update(ts.as_bytes());
        mac.update(b";");
        mac.verify_slice(&tag)
            .map_err(|_| VerificationError::SignatureMismatch)?;

        let timestamp = parse_time(ts)?;
        let drift = now
            .duration_since(timestamp)
            .unwrap_or_else(|err| err.duration());
        if drift > tolerance {
            return Err(VerificationError::TimestampOutOfTolerance);
        }
        Ok(VerifiedManifest { data_id, timestamp })
    }
}

/// Verified v1 fields only. The notification body remains untrusted.
#[derive(Clone, PartialEq, Eq)]
pub struct VerifiedManifest {
    data_id: Option<String>,
    timestamp: SystemTime,
}

impl VerifiedManifest {
    /// Signed query ID in canonical lowercase, if present.
    /// Use the original, locally stored ID for case-sensitive API paths.
    #[must_use]
    pub fn canonical_data_id(&self) -> Option<&str> {
        self.data_id.as_deref()
    }
    /// Does the signature bind this previously stored resource ID?
    /// An omitted query ID always returns false.
    #[must_use]
    pub fn matches_resource_id(&self, id: &str) -> bool {
        self.data_id
            .as_ref()
            .is_some_and(|data| data.eq_ignore_ascii_case(id))
    }
    /// Signed timestamp converted from Unix seconds or milliseconds.
    #[must_use]
    pub fn timestamp(&self) -> SystemTime {
        self.timestamp
    }
}

fn single<'a>(values: &[&'a str]) -> Result<Option<&'a str>, VerificationError> {
    match values {
        [] => Ok(None),
        [value] if value.trim_matches([' ', '\t']).is_empty() => Ok(None),
        [value] => Ok(Some(value)),
        _ => Err(VerificationError::AmbiguousInput),
    }
}

fn valid_id(id: &str) -> bool {
    (1..=512).contains(&id.len())
        && !matches!(id, "." | "..")
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
}

fn parse_header(raw: &str) -> Result<(&str, [u8; 32]), VerificationError> {
    use VerificationError::{AmbiguousInput, MalformedSignatureHeader as Malformed};
    if raw.len() > 8192
        || !raw
            .bytes()
            .all(|b| b.is_ascii_graphic() || matches!(b, b' ' | b'\t'))
    {
        return Err(Malformed);
    }
    let (mut timestamp, mut tag) = (None, None);
    for part in raw.split(',') {
        let (name, value) = part.split_once('=').ok_or(Malformed)?;
        let (name, value) = (name.trim(), value.trim());
        if name.is_empty() || value.is_empty() {
            return Err(Malformed);
        }
        let field = if name.eq_ignore_ascii_case("ts") {
            &mut timestamp
        } else if name.eq_ignore_ascii_case("v1") {
            &mut tag
        } else {
            continue;
        };
        if field.replace(value).is_some() {
            return Err(AmbiguousInput);
        }
    }
    let ts = timestamp.ok_or(VerificationError::MissingTimestamp)?;
    if !matches!(ts.len(), 10 | 13) || !ts.bytes().all(|b| b.is_ascii_digit()) {
        return Err(Malformed);
    }
    let hex = tag.ok_or(VerificationError::MissingHash)?;
    let mut bytes = [0; 32];
    if hex.len() != bytes.len() * 2 {
        return Err(Malformed);
    }
    for (target, pair) in bytes.iter_mut().zip(hex.as_bytes().as_chunks::<2>().0) {
        let pair = std::str::from_utf8(pair).map_err(|_| Malformed)?;
        if !pair.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
            return Err(Malformed);
        }
        *target = u8::from_str_radix(pair, 16).map_err(|_| Malformed)?;
    }
    Ok((ts, bytes))
}

fn parse_time(ts: &str) -> Result<SystemTime, VerificationError> {
    let raw = ts
        .parse()
        .map_err(|_| VerificationError::MalformedSignatureHeader)?;
    let since_epoch = if ts.len() == 10 {
        Duration::from_secs(raw)
    } else {
        Duration::from_millis(raw)
    };
    UNIX_EPOCH
        .checked_add(since_epoch)
        .ok_or(VerificationError::MalformedSignatureHeader)
}

/// An untrusted routing hint from a Webhook body. It cannot authorize any action.
#[derive(Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Notification {
    /// Optional notification ID. Some order events omit it.
    pub id: Option<String>,
    /// The resource identifier supplied by the body (`data.id`).
    pub resource_id: String,
    /// Open-ended top-level `type`, such as `payment` or `order`.
    pub topic: String,
    /// Reported action, if any.
    pub action: Option<String>,
    /// Reported `data.type`, such as `qr` or `point`.
    pub product: Option<String>,
    /// Environment claim in the body. Never choose credentials from this flag.
    pub live_mode: Option<bool>,
}
crate::redact!(VerifiedManifest, Notification);

/// The notification body could not be read safely.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ParseNotificationError;
impl fmt::Display for ParseNotificationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("invalid webhook notification")
    }
}
impl std::error::Error for ParseNotificationError {}

#[derive(Deserialize)]
#[serde(untagged)]
enum WireId {
    Text(String),
    Integer(u64),
}

impl WireId {
    fn into_text(self) -> Result<String, ParseNotificationError> {
        match self {
            WireId::Text(s) if valid_id(&s) => Ok(s),
            WireId::Integer(i) => Ok(i.to_string()),
            WireId::Text(_) => Err(ParseNotificationError),
        }
    }
}

#[derive(Deserialize)]
struct Envelope {
    id: Option<WireId>,
    data: Resource,
    #[serde(rename = "type")]
    topic: String,
    action: Option<String>,
    live_mode: Option<bool>,
}

#[derive(Deserialize)]
struct Resource {
    id: WireId,
    #[serde(rename = "type")]
    product: Option<String>,
}

impl Notification {
    /// Read an untrusted Webhook body without retaining unrelated payment fields.
    /// Limit the incoming request size before buffering it.
    ///
    /// # Errors
    ///
    /// Rejects invalid JSON, missing topics, malformed identifiers, duplicate
    /// routing fields and bodies over one MiB. The error contains no input.
    pub fn parse(body: &[u8]) -> Result<Self, ParseNotificationError> {
        if body.len() > 1024 * 1024 {
            return Err(ParseNotificationError);
        }
        let wire: Envelope = serde_json::from_slice(body).map_err(|_| ParseNotificationError)?;
        if wire.topic.trim().is_empty() {
            return Err(ParseNotificationError);
        }
        Ok(Self {
            id: wire.id.map(WireId::into_text).transpose()?,
            resource_id: wire.data.id.into_text()?,
            topic: wire.topic,
            product: wire.data.product,
            action: wire.action,
            live_mode: wire.live_mode,
        })
    }
}
