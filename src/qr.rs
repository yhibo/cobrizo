//! Argentine QR Orders and the stores and registers that receive them.
//!
//! Use the **external** register ID to create an order. Preserve the order ID,
//! payment ID, external reference and a distinct idempotency key per write.
//! A QR payload, a scan and a notification are all insufficient evidence of
//! settlement. Check the order and its transactions with [Qr::get].
//!
//! ```
//! use cobrizo::qr::{CreateOrder, Item, Mode};
//! # fn main() -> Result<(), cobrizo::Error> {
//! let item = Item::new("Sample", "12.25".parse()?, 2, "unit");
//! let order = CreateOrder::new("sale_01", "POS01", Mode::Hybrid, vec![item])?;
//! assert_eq!(order.total_amount().as_str(), "24.50");
//! # Ok(())
//! # }
//! ```

// QR receipts mix required, optional and defaulted fields. Keep their
// public definitions and the private object decoder on one field list.
macro_rules! receipt {
    ($(#[$meta:meta])* pub struct $name:ident {
        $($(#[doc = $doc:expr])* $(#[serde($($rule:tt)*)])? pub $field:ident: $ty:ty,)*
    }) => {
        $(#[$meta])*
        pub struct $name {
            $($(#[doc = $doc])* pub $field: $ty,)*
        }
        $crate::models::object_decoder!($name {
            $($(#[serde($($rule)*)])? $field: $ty,)*
        });
    };
}

mod orders;
mod registers;
mod stores;

use crate::Client;
use serde::Deserialize;

pub use orders::{
    AppliedDiscount, CreateOrder, Discount, DiscountMethod, Integration, Item, MethodPrice, Mode,
    Order, OrderConfig, OrderDiscounts, OrderIntegration, OrderQr, Payment, PaymentMethod,
    QrPayload, Refund, RefundRecord, Sponsor, Transactions,
};
pub use registers::{
    OperatingMode, Register, RegisterConfig, RegisterQr, RegisterRequest, RegisterSearch,
    RegisterSetup, RegisterUpdate, Registers, StaticQr, StoreRef,
};
pub use stores::{
    BusinessHours, DeletedStore, Hours, Location, Store, StoreLocation, StoreRequest, StoreUpdate,
    Stores, Weekday,
};

/// Borrowed access to the client's shared connection pool and credentials.
#[derive(Clone, Copy, Debug)]
pub struct Qr<'a>(&'a Client);

impl Client {
    /// Open QR order, register and store operations.
    pub fn qr(&self) -> Qr<'_> {
        Qr(self)
    }
}

/// Returned pagination metadata for stores and registers.
#[derive(Clone, Copy, Deserialize)]
#[non_exhaustive]
pub struct Paging {
    /// Number of matching entries across pages.
    pub total: u64,
    /// Number of entries skipped.
    pub offset: u64,
    /// Maximum entries in this page.
    pub limit: u64,
}

crate::redact!(Paging);

fn external_id(s: &str, limit: usize) -> bool {
    (1..=limit).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphanumeric())
}
