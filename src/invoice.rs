//! Invoice API. See the operation matrix for product and country restrictions.
mod models;
use crate::{Client, Error};
pub use models::{InvoicePayment, InvoiceResponse, InvoiceSearchResponse, Paging, Search};
use reqwest::Method;

/// Invoice operations sharing a connection pool.
#[derive(Debug, Clone, Copy)]
pub struct Api<'a>(&'a Client);

impl Client {
    /// Access Invoice operations.
    pub fn invoice(&self) -> Api<'_> {
        Api(self)
    }
}
impl<'a> Api<'a> {
    /// `GET /authorized_payments/{id}`.
    /// # Errors
    /// Returns a local validation failure or a redacted request error.
    pub async fn get(&self, id: &crate::Id) -> Result<InvoiceResponse, Error> {
        self.0
            .send(
                Method::GET,
                &["authorized_payments", id.as_str()],
                None::<&()>,
                None::<&()>,
                None,
            )
            .await
    }

    /// `GET /authorized_payments/search`.
    /// # Errors
    /// Returns a local validation failure or a redacted request error.
    pub async fn search(&self, input: &Search) -> Result<InvoiceSearchResponse, Error> {
        self.0
            .send(
                Method::GET,
                &["authorized_payments", "search"],
                Some(&input.query()?),
                None::<&()>,
                None,
            )
            .await
    }
}
