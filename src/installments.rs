//! Installment quotes from the Argentine OpenAPI snapshot.
//!
//! An Argentine test seller received quotes with a method and amount alone.
//! Availability depends on the account and site. Never pass a full card number.
//!
//! ```
//! use cobrizo::installments::Query;
//! # fn main() -> Result<(), cobrizo::Error> {
//! let mut query = Query::new("visa".parse()?, "25.50".parse()?);
//! query.issuer_id = Some("7".parse()?);
//! # Ok(())
//! # }
//! ```

use std::str::FromStr;

use reqwest::Method;
use serde::Serialize;

use crate::{Amount, Client, Error, Id, NumberAmount};

/// Installment lookups through the authenticated client.
#[derive(Clone, Copy, Debug)]
pub struct Api<'a>(&'a Client);

impl Client {
    /// Access the installment quote endpoint.
    pub fn installments(&self) -> Api<'_> {
        Api(self)
    }
}

/// The six-digit bank identification prefix from the published query schema.
/// Parse from a string to preserve leading zeroes. Never pass full card data.
#[derive(Clone, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub struct Bin(String);

impl FromStr for Bin {
    type Err = Error;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        if s.len() != 6 || !s.bytes().all(|c| c.is_ascii_digit()) {
            return Err(Error::InvalidInput("expected a six-digit issuer prefix"));
        }
        Ok(Self(s.to_owned()))
    }
}

/// Available financing for an amount, method and optional issuer.
#[derive(Clone, Serialize)]
pub struct Query {
    /// Payment method identifier returned by the site's method catalog.
    pub payment_method_id: Id,
    /// Positive amount sent as exact decimal query text.
    pub amount: Amount,
    /// Restrict the quote to one issuer.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub issuer_id: Option<Id>,
    /// Optional six-digit prefix. This value travels in the query string.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bin: Option<Bin>,
}

impl Query {
    /// Request pricing without submitting any card data.
    pub fn new(payment_method_id: Id, amount: Amount) -> Self {
        Self {
            payment_method_id,
            amount,
            issuer_id: None,
            bin: None,
        }
    }
}

// Keep each field list in one place and require named JSON fields for pricing.
macro_rules! quote_object {
    ($(#[$meta:meta])* pub struct $name:ident {
        $($(#[$doc:meta])* pub $field:ident: $ty:ty,)*
    }) => {
        $(#[$meta])*
        pub struct $name {
            $($(#[$doc])* pub $field: $ty,)*
        }
        $crate::models::object_decoder!($name { $($field: $ty,)* });
    };
}

quote_object! {
    /// Available installment choices for one issuer and payment method.
    #[derive(Clone)]
    #[non_exhaustive]
    pub struct Quote {
        /// Method that produced this quote.
        pub payment_method_id: Id,
        /// Provider payment family.
        pub payment_type_id: Option<String>,
        /// Issuer information when supplied.
        pub issuer: Option<Issuer>,
        /// Price breakdown by number of installments.
        pub payer_costs: Vec<PayerCost>,
    }
}

quote_object! {
    /// Issuer returned by the service.
    #[derive(Clone)]
    #[non_exhaustive]
    pub struct Issuer {
        /// Provider identifier.
        pub id: Option<Id>,
        /// Display name.
        pub name: Option<String>,
    }
}

quote_object! {
    /// One installment plan. Preserve the provider's pricing and rounding.
    #[derive(Clone)]
    #[non_exhaustive]
    pub struct PayerCost {
        /// Number of payments.
        pub installments: u32,
        /// Rate supplied by the provider.
        pub installment_rate: Option<NumberAmount>,
        /// Discount rate when supplied.
        pub discount_rate: Option<NumberAmount>,
        /// Reimbursement rate when supplied.
        pub reimbursement_rate: Option<NumberAmount>,
        /// Provider labels, which may include CFT and TEA in Argentina.
        pub labels: Option<Vec<String>>,
        /// Minimum amount eligible for this plan, including zero when supplied.
        pub min_allowed_amount: Option<NumberAmount>,
        /// Maximum amount eligible for this plan.
        pub max_allowed_amount: Option<NumberAmount>,
        /// Exact total charged under this plan.
        pub total_amount: NumberAmount,
        /// Exact per-installment amount as quoted.
        pub installment_amount: NumberAmount,
        /// Localized explanation returned by some deployments.
        pub recommended_message: Option<String>,
    }
}

crate::redact!(Bin, Query, Quote, Issuer, PayerCost);

impl Api<'_> {
    /// Retrieve possible installment prices. A quote never authorizes a payment.
    ///
    /// # Errors
    ///
    /// Rejects zero amounts and returns redacted transport, provider or response errors.
    pub async fn get(&self, query: &Query) -> Result<Vec<Quote>, Error> {
        crate::positive(query.amount.as_str())?;
        self.0
            .send(
                Method::GET,
                &["v1", "payment_methods", "installments"],
                Some(query),
                None::<&()>,
                None,
            )
            .await
    }
}
