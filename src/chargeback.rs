//! Chargeback lookup by payment or case ID.
//!
//! The Argentine [search](https://www.mercadopago.com.ar/developers/es/reference/online-payments/checkout-api/chargebacks/search-chargebacks/get)
//! and [case detail](https://www.mercadopago.com.ar/developers/es/reference/online-payments/checkout-api/chargebacks/get-chargeback/get)
//! references require the authenticated seller's `X-Caller-Id`. Use [Api::for_seller]
//! with a trusted seller ID from your account configuration. A notification alone
//! cannot establish the seller's identity.
//!
//! ```no_run
//! use cobrizo::{Client, chargeback::Search};
//! # async fn inspect(client: &Client, seller_id: u64, payment_id: u64) -> Result<(), Box<dyn std::error::Error>> {
//! let cases = client.chargeback().for_seller(seller_id)?;
//! let page = cases.search(&Search {
//!     payment_id: Some(payment_id),
//!     limit: Some(10),
//!     ..Search::default()
//! }).await?;
//! for hit in page.results.into_iter().flatten() {
//!     let case = cases.get(&hit.id).await?;
//!     if case.id != hit.id || !case.payments.as_deref().unwrap_or_default().contains(&payment_id) {
//!         return Err("unexpected chargeback case or payment".into());
//!     }
//! }
//! # Ok(())
//! # }
//! ```
mod models;
use crate::{Client, Error};
pub use models::{ChargebackResponse, ChargebackSearchResponse, Documentation, Paging, Search};
use reqwest::Method;
use std::num::NonZeroU64;

/// Chargeback operations sharing a connection pool.
#[derive(Debug, Clone, Copy)]
pub struct Api<'a>(&'a Client);

/// Chargeback reads scoped to one seller. Shares the pool and keeps the caller ID private.
#[derive(Clone, Debug)]
pub struct SellerApi(Client);

impl Client {
    /// Access Chargeback operations.
    pub fn chargeback(&self) -> Api<'_> {
        Api(self)
    }
}
impl<'a> Api<'a> {
    /// Include the authenticated seller's numeric `X-Caller-Id` on both chargeback reads.
    /// This does not change the parent client's headers or its access token.
    ///
    /// # Errors
    /// Rejects zero seller IDs.
    pub fn for_seller(&self, seller_id: u64) -> Result<SellerApi, Error> {
        let seller_id = NonZeroU64::new(seller_id)
            .ok_or(Error::InvalidInput("expected a positive seller ID"))?;
        Ok(SellerApi(self.0.for_chargeback_seller(seller_id)))
    }

    /// `GET /v1/chargebacks/{id}`.
    /// Legacy SDK request without `X-Caller-Id`. Use [Self::for_seller] for the current API.
    /// # Errors
    /// Returns a local validation failure or a redacted request error.
    pub async fn get(&self, id: &crate::Id) -> Result<ChargebackResponse, Error> {
        self.0
            .send(
                Method::GET,
                &["v1", "chargebacks", id.as_str()],
                None::<&()>,
                None::<&()>,
                None,
            )
            .await
    }

    /// `GET /v1/chargebacks/search`.
    /// Legacy SDK request without `X-Caller-Id`. Use [Self::for_seller] for the current API.
    /// # Errors
    /// Returns a local validation failure or a redacted request error.
    pub async fn search(&self, input: &Search) -> Result<ChargebackSearchResponse, Error> {
        self.0
            .send(
                Method::GET,
                &["v1", "chargebacks", "search"],
                Some(&input.query()?),
                None::<&()>,
                None,
            )
            .await
    }
}

impl SellerApi {
    /// Retrieve one case by its numeric case ID.
    ///
    /// # Errors
    /// Rejects invalid case IDs and returns redacted request or response failures.
    pub async fn get(&self, id: &crate::Id) -> Result<ChargebackResponse, Error> {
        let value = id.as_str();
        if !value.bytes().all(|b| b.is_ascii_digit()) || value.bytes().all(|b| b == b'0') {
            return Err(Error::InvalidInput("expected a positive numeric case ID"));
        }
        self.0.chargeback().get(id).await
    }

    /// Search cases for a payment. Set [Search::payment_id] explicitly.
    /// The page size defaults to 10, starting at offset zero.
    /// Only the legacy [Api::search] accepts status and custom filters.
    ///
    /// # Errors
    /// Rejects missing or zero payment IDs, zero limits and unsupported filters.
    /// Returns redacted request or response failures.
    pub async fn search(&self, input: &Search) -> Result<ChargebackSearchResponse, Error> {
        if input.payment_id.is_none_or(|id| id == 0) {
            return Err(Error::InvalidInput("expected a positive payment ID"));
        }
        if input.limit == Some(0) || input.status.is_some() || !input.filters.is_empty() {
            return Err(Error::InvalidInput("invalid chargeback search options"));
        }
        self.0
            .chargeback()
            .search(&Search {
                payment_id: input.payment_id,
                limit: Some(input.limit.unwrap_or(10)),
                offset: input.offset,
                ..Search::default()
            })
            .await
    }
}
