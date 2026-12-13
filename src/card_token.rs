//! CardToken API. See the operation matrix for product and country restrictions.
//!
//! A token's `active` status describes its lifecycle. For a test-only flow,
//! check the application and seller independently and require
//! [`CardTokenResponse::live_mode`] to be `Some(false)`. A missing value
//! leaves the environment unknown. Stop before creating a payment if any
//! signal conflicts. Never log a token or a URL containing its ID.
//!
//! For [Checkout API with cards](https://www.mercadopago.com.ar/developers/es/docs/checkout-api-orders/payment-integration/websites/cards),
//! use the provider's secure fields in the browser. Validate the tokenization
//! result there before forwarding a token. The server client cannot infer
//! its environment from an opaque token string.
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
