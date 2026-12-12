//! Chargeback API. See the operation matrix for product and country restrictions.
mod models;
use crate::{Client, Error};
pub use models::{ChargebackResponse, ChargebackSearchResponse, Paging, Search};
use reqwest::Method;

/// Chargeback operations sharing a connection pool.
#[derive(Debug, Clone, Copy)]
pub struct Api<'a>(&'a Client);

impl Client {
    /// Access Chargeback operations.
    pub fn chargeback(&self) -> Api<'_> {
        Api(self)
    }
}
impl<'a> Api<'a> {
    /// `GET /v1/chargebacks/{id}`.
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
