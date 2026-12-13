//! Cobrizo is an unofficial async Mercado Pago SDK for Rust servers.
//!
//! For Checkout Pro choose [preference] or [order] according to the API selected
//! in the application. Use [payment] and [payment_refund] for the Payments API
//! and [qr] for Argentine QR orders. [pre_approval] and [pre_approval_plan]
//! handle subscriptions.
//! [webhook] verifies signed deliveries. Check the resource with the stored
//! seller's client before acting on a notification.
//!
//! Try the [local examples](https://github.com/yhibo/cobrizo#quick-start)
//! without credentials. Check the [country and product matrix](https://github.com/yhibo/cobrizo/blob/main/docs/compatibility.md)
//! and [verification record](https://github.com/yhibo/cobrizo/blob/main/docs/verification.md)
//! before using an external service.
//!
//! Keep a single pooled [Client] per account. Persist an [IdempotencyKey] per
//! intended write before polling its future. On cancellation or ambiguous failure,
//! reconcile with an authenticated read before deciding whether to retry.
//!
//! ```
//! use cobrizo::{Amount, NumberAmount};
//! # fn main() -> Result<(), cobrizo::Error> {
//! let order: Amount = "9007199254740993.10".parse()?;
//! let payment = NumberAmount::from(order);
//! assert_eq!(payment.as_str(), "9007199254740993.10");
//! # Ok(())
//! # }
//! ```
#![warn(missing_docs, missing_debug_implementations)]

macro_rules! redact {
    ($($name:ident),+ $(,)?) => {$(
        impl std::fmt::Debug for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str(concat!(stringify!($name), "([redacted])"))
            }
        }
    )+}
}
pub(crate) use redact;

mod error;
mod values;
pub use error::{Error, Failure};
pub use values::{Amount, Currency, Field, Id, IdempotencyKey, NumberAmount};

#[cfg(test)]
mod client_tests;

mod client;
mod retry;
pub use client::{Client, Options, ResponseInfo};
pub use retry::ReadRetry;

pub mod webhook;

pub mod qr;

mod models;
mod pagination;
mod response_fields;

/// The Orders and Payments APIs have used both warranty representations.
#[derive(Clone, serde::Deserialize, serde::Serialize)]
#[serde(untagged)]
pub enum Warranty {
    /// Boolean request flag.
    Current(bool),
    /// Text supplied by older responses.
    Legacy(String),
}
redact!(Warranty);
pub(crate) use models::{model, patch};
pub mod advanced_payment;
pub mod card_token;
pub mod chargeback;
pub mod customer;
pub mod customer_card;
pub mod disbursement_refund;
pub mod identification_type;
pub mod invoice;
pub mod merchant_order;
pub mod oauth;
pub mod order;
pub mod payment;
pub mod payment_method;
pub mod payment_refund;
pub mod point;
pub mod pre_approval;
pub mod pre_approval_plan;
pub mod preference;
pub mod user;

fn positive(amount: &str) -> Result<(), Error> {
    if amount.bytes().any(|b| matches!(b, b'1'..=b'9')) {
        Ok(())
    } else {
        Err(Error::InvalidInput("amount must be positive"))
    }
}

pub mod installments;
pub mod terminals;
