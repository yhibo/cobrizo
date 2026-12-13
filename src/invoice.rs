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
    ///
    /// Supply at least one of `id`, `payment_id`, `preapproval_id` or `payer_id`.
    /// The [invoice endpoint](https://www.mercadopago.com.ar/developers/es/reference/online-payments/subscriptions/authorized-payment-search/get)
    /// defaults to 12 results and accepts a limit from 1 through 15.
    /// # Errors
    /// Rejects missing or malformed identifiers, an invalid limit or unsafe
    /// filters before dispatch. Request errors are redacted.
    pub async fn search(&self, input: &Search) -> Result<InvoiceSearchResponse, Error> {
        let limit = input.limit.unwrap_or(12);
        if !(1..=15).contains(&limit) {
            return Err(Error::InvalidInput("invoice limit must be 1 through 15"));
        }
        // Validate the final parameters, including case-normalized custom filters.
        let mut query = input.query()?;
        query.insert("limit".into(), limit.to_string());
        let mut scoped = false;
        for field in ["id", "payment_id", "preapproval_id", "payer_id"] {
            let Some(value) = query.get(field) else {
                continue;
            };
            if value.trim().is_empty()
                || (field != "preapproval_id"
                    && (!value.bytes().all(|b| b.is_ascii_digit())
                        || value.parse::<u64>().is_err()))
            {
                return Err(Error::InvalidInput("invalid invoice search identifier"));
            }
            scoped = true;
        }
        if !scoped {
            return Err(Error::InvalidInput("invoice search requires an identifier"));
        }
        self.0
            .send(
                Method::GET,
                &["authorized_payments", "search"],
                Some(&query),
                None::<&()>,
                None,
            )
            .await
    }
}
