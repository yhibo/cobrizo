//! An unofficial, asynchronous Mercado Pago server SDK.
//!
//! Keep a single pooled [Client] per account. Persist an [IdempotencyKey] per
//! intended write before polling its future. On cancellation or ambiguous failure,
//! reconcile with an authenticated read before deciding whether to retry.
//!
//! ```
//! use cifra_sur::{Amount, NumberAmount};
//! # fn main() -> Result<(), cifra_sur::Error> {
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
pub use client::{Client, Options};

pub mod webhook;

pub mod qr;
