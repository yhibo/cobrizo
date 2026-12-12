//! CardToken API. See the operation matrix for product and country restrictions.
mod models;
use crate::{Client, Error};
pub use models::{CardTokenResponse, Create, CustomerCardCardholder, Identification};
use reqwest::Method;

/// CardToken operations sharing a connection pool.
#[derive(Debug, Clone, Copy)]
pub struct Api<'a>(&'a Client);

impl Client {
    /// Access CardToken operations.
    pub fn card_token(&self) -> Api<'_> {
        Api(self)
    }
}
impl<'a> Api<'a> {
    /// `POST /v1/card_tokens`. Use a distinct, persisted key for this intent.
    /// # Errors
    /// Returns a local validation failure or a redacted request error.
    pub async fn create(
        &self,
        input: &Create,
        key: &crate::IdempotencyKey,
    ) -> Result<CardTokenResponse, Error> {
        self.0
            .send(
                Method::POST,
                &["v1", "card_tokens"],
                None::<&()>,
                Some(input),
                Some(key),
            )
            .await
    }

    /// `GET /v1/card_tokens/{id}`.
    /// # Errors
    /// Returns a local validation failure or a redacted request error.
    pub async fn get(&self, id: &crate::Id) -> Result<CardTokenResponse, Error> {
        self.0
            .send(
                Method::GET,
                &["v1", "card_tokens", id.as_str()],
                None::<&()>,
                None::<&()>,
                None,
            )
            .await
    }
}
