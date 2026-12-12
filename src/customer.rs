//! Customer API. See the operation matrix for product and country restrictions.
mod models;
use crate::{Client, Error};
pub use models::{
    AdditionalInfoResponse, Create, CreateCard, CustomerAddressCity, CustomerAddressRequest,
    CustomerCardCardholder, CustomerCardIssuer, CustomerCardPaymentMethod, CustomerCardResponse,
    CustomerCardSecurityCode, CustomerDefaultAddress, CustomerResponse, CustomerSearchResultsPage,
    Identification, IssuerRequest, Location, Paging, Phone, Search, Update,
};
use reqwest::Method;

/// Customer operations sharing a connection pool.
#[derive(Debug, Clone, Copy)]
pub struct Api<'a>(&'a Client);

impl Client {
    /// Access Customer operations.
    pub fn customer(&self) -> Api<'_> {
        Api(self)
    }
}
impl<'a> Api<'a> {
    /// `POST /v1/customers`. Use a distinct, persisted key for this intent.
    /// # Errors
    /// Returns a local validation failure or a redacted request error.
    pub async fn create(
        &self,
        input: &Create,
        key: &crate::IdempotencyKey,
    ) -> Result<CustomerResponse, Error> {
        self.0
            .send(
                Method::POST,
                &["v1", "customers"],
                None::<&()>,
                Some(input),
                Some(key),
            )
            .await
    }

    /// `GET /v1/customers/{customerId}`.
    /// # Errors
    /// Returns a local validation failure or a redacted request error.
    pub async fn get(&self, customer_id: &crate::Id) -> Result<CustomerResponse, Error> {
        self.0
            .send(
                Method::GET,
                &["v1", "customers", customer_id.as_str()],
                None::<&()>,
                None::<&()>,
                None,
            )
            .await
    }

    /// `DELETE /v1/customers/{customerId}`. Use a distinct, persisted key for this intent.
    /// # Errors
    /// Returns a local validation failure or a redacted request error.
    pub async fn remove(
        &self,
        customer_id: &crate::Id,
        key: &crate::IdempotencyKey,
    ) -> Result<CustomerResponse, Error> {
        self.0
            .send(
                Method::DELETE,
                &["v1", "customers", customer_id.as_str()],
                None::<&()>,
                None::<&()>,
                Some(key),
            )
            .await
    }

    /// `PUT /v1/customers/{customerId}`. Use a distinct, persisted key for this intent.
    /// # Errors
    /// Returns a local validation failure or a redacted request error.
    pub async fn update(
        &self,
        customer_id: &crate::Id,
        input: &Update,
        key: &crate::IdempotencyKey,
    ) -> Result<CustomerResponse, Error> {
        self.0
            .send(
                Method::PUT,
                &["v1", "customers", customer_id.as_str()],
                None::<&()>,
                Some(input),
                Some(key),
            )
            .await
    }

    /// `GET /v1/customers/search`.
    /// # Errors
    /// Returns a local validation failure or a redacted request error.
    pub async fn search(&self, input: &Search) -> Result<CustomerSearchResultsPage, Error> {
        self.0
            .send(
                Method::GET,
                &["v1", "customers", "search"],
                Some(&input.query()?),
                None::<&()>,
                None,
            )
            .await
    }

    /// `POST /v1/customers/{customerId}/cards`. Use a distinct, persisted key for this intent.
    /// # Errors
    /// Returns a local validation failure or a redacted request error.
    pub async fn create_card(
        &self,
        customer_id: &crate::Id,
        input: &CreateCard,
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
    pub async fn get_card(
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
    pub async fn remove_card(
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

    /// `GET /v1/customers/{customerId}/cards`.
    /// # Errors
    /// Returns a local validation failure or a redacted request error.
    pub async fn list_cards(
        &self,
        customer_id: &crate::Id,
    ) -> Result<Vec<CustomerCardResponse>, Error> {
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

crate::pagination::cursor!(CustomerResponse);
