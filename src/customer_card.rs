//! CustomerCard API. See the operation matrix for product and country restrictions.
mod models;
use crate::{Client, Error};
pub use models::{
    AdditionalInfoResponse, Create, CustomerCardCardholder, CustomerCardIssuer,
    CustomerCardPaymentMethod, CustomerCardResponse, CustomerCardSecurityCode, Identification,
    IssuerRequest, Update,
};
use reqwest::Method;

/// CustomerCard operations sharing a connection pool.
#[derive(Debug, Clone, Copy)]
pub struct Api<'a>(&'a Client);

impl Client {
    /// Access CustomerCard operations.
    pub fn customer_card(&self) -> Api<'_> {
        Api(self)
    }
}
impl<'a> Api<'a> {
    /// `POST /v1/customers/{customerId}/cards`. Use a distinct, persisted key for this intent.
    /// # Errors
    /// Returns a local validation failure or a redacted request error.
    pub async fn create(
        &self,
        customer_id: &crate::Id,
        input: &Create,
        key: &crate::IdempotencyKey,
    ) -> Result<CustomerCardResponse, Error> {
        self.0
            .send(
                Method::POST,
                &["v1", "customers", customer_id.as_str(), "cards"],
                None::<&()>,
                Some(input),
                Some(key),
            )
            .await
    }

    /// `GET /v1/customers/{customerId}/cards/{cardId}`.
    /// # Errors
    /// Returns a local validation failure or a redacted request error.
    pub async fn get(
        &self,
        customer_id: &crate::Id,
        card_id: &crate::Id,
    ) -> Result<CustomerCardResponse, Error> {
        self.0
            .send(
                Method::GET,
                &[
                    "v1",
                    "customers",
                    customer_id.as_str(),
                    "cards",
                    card_id.as_str(),
                ],
                None::<&()>,
                None::<&()>,
                None,
            )
            .await
    }

    /// `DELETE /v1/customers/{customerId}/cards/{cardId}`. Use a distinct, persisted key for this intent.
    /// # Errors
    /// Returns a local validation failure or a redacted request error.
    pub async fn remove(
        &self,
        customer_id: &crate::Id,
        card_id: &crate::Id,
        key: &crate::IdempotencyKey,
    ) -> Result<CustomerCardResponse, Error> {
        self.0
            .send(
                Method::DELETE,
                &[
                    "v1",
                    "customers",
                    customer_id.as_str(),
                    "cards",
                    card_id.as_str(),
                ],
                None::<&()>,
                None::<&()>,
                Some(key),
            )
            .await
    }

    /// `PUT /v1/customers/{customerId}/cards/{cardId}`. Use a distinct, persisted key for this intent.
    /// # Errors
    /// Returns a local validation failure or a redacted request error.
    pub async fn update(
        &self,
        customer_id: &crate::Id,
        card_id: &crate::Id,
        input: &Update,
        key: &crate::IdempotencyKey,
    ) -> Result<CustomerCardResponse, Error> {
        self.0
            .send(
                Method::PUT,
                &[
                    "v1",
                    "customers",
                    customer_id.as_str(),
                    "cards",
                    card_id.as_str(),
                ],
                None::<&()>,
                Some(input),
                Some(key),
            )
            .await
    }

    /// `GET /v1/customers/{customerId}/cards`.
    /// # Errors
    /// Returns a local validation failure or a redacted request error.
    pub async fn list(&self, customer_id: &crate::Id) -> Result<Vec<CustomerCardResponse>, Error> {
        self.0
            .send(
                Method::GET,
                &["v1", "customers", customer_id.as_str(), "cards"],
                None::<&()>,
                None::<&()>,
                None,
            )
            .await
    }
}
