//! AdvancedPayment API. See the operation matrix for product and country restrictions.
mod models;
use crate::{Client, Error};
pub use models::{
    AdvancedPaymentDisbursement, AdvancedPaymentDisbursementRequest, AdvancedPaymentPayerRequest,
    AdvancedPaymentPayerRequestAddress, AdvancedPaymentPayerRequestIdentification,
    AdvancedPaymentPaymentRequest, AdvancedPaymentResponse, AdvancedPaymentSearchResponse, Create,
    Paging, PayerResponse, Search, Update,
};
use reqwest::Method;

/// AdvancedPayment operations sharing a connection pool.
#[derive(Debug, Clone, Copy)]
pub struct Api<'a>(&'a Client);

impl Client {
    /// Access AdvancedPayment operations.
    pub fn advanced_payment(&self) -> Api<'_> {
        Api(self)
    }
}
impl<'a> Api<'a> {
    /// `POST /v1/advanced_payments`. Use a distinct, persisted key for this intent.
    /// # Errors
    /// Returns a local validation failure or a redacted request error.
    pub async fn create(
        &self,
        input: &Create,
        key: &crate::IdempotencyKey,
    ) -> Result<AdvancedPaymentResponse, Error> {
        self.0
            .send(
                Method::POST,
                &["v1", "advanced_payments"],
                None::<&()>,
                Some(input),
                Some(key),
            )
            .await
    }

    /// `GET /v1/advanced_payments/{id}`.
    /// # Errors
    /// Returns a local validation failure or a redacted request error.
    pub async fn get(&self, id: &crate::Id) -> Result<AdvancedPaymentResponse, Error> {
        self.0
            .send(
                Method::GET,
                &["v1", "advanced_payments", id.as_str()],
                None::<&()>,
                None::<&()>,
                None,
            )
            .await
    }

    /// `GET /v1/advanced_payments/search`.
    /// # Errors
    /// Returns a local validation failure or a redacted request error.
    pub async fn search(&self, input: &Search) -> Result<AdvancedPaymentSearchResponse, Error> {
        self.0
            .send(
                Method::GET,
                &["v1", "advanced_payments", "search"],
                Some(&input.query()?),
                None::<&()>,
                None,
            )
            .await
    }

    /// `PUT /v1/advanced_payments/{id}`. Use a distinct, persisted key for this intent.
    /// # Errors
    /// Returns a local validation failure or a redacted request error.
    pub async fn update(
        &self,
        id: &crate::Id,
        input: &Update,
        key: &crate::IdempotencyKey,
    ) -> Result<AdvancedPaymentResponse, Error> {
        if matches!(
            input.capture,
            crate::Field::Value(true) | crate::Field::Null
        ) {
            return Err(Error::InvalidInput("use explicit advanced payment capture"));
        }
        self.0
            .send(
                Method::PUT,
                &["v1", "advanced_payments", id.as_str()],
                None::<&()>,
                Some(input),
                Some(key),
            )
            .await
    }

    /// `PUT /v1/advanced_payments/{id}`. Use a distinct, persisted key for this intent.
    /// # Errors
    /// Returns a local validation failure or a redacted request error.
    pub async fn cancel(
        &self,
        id: &crate::Id,
        key: &crate::IdempotencyKey,
    ) -> Result<AdvancedPaymentResponse, Error> {
        self.0
            .send(
                Method::PUT,
                &["v1", "advanced_payments", id.as_str()],
                None::<&()>,
                Some(&serde_json::json!({"status":"cancelled"})),
                Some(key),
            )
            .await
    }

    /// `PUT /v1/advanced_payments/{id}`. Use a distinct, persisted key for this intent.
    /// # Errors
    /// Returns a local validation failure or a redacted request error.
    pub async fn capture(
        &self,
        id: &crate::Id,
        key: &crate::IdempotencyKey,
    ) -> Result<AdvancedPaymentResponse, Error> {
        self.0
            .send(
                Method::PUT,
                &["v1", "advanced_payments", id.as_str()],
                None::<&()>,
                Some(&serde_json::json!({"capture":true})),
                Some(key),
            )
            .await
    }

    /// `POST /v1/advanced_payments/{id}/disburses`. Use a distinct, persisted key for this intent.
    /// # Errors
    /// Returns a local validation failure or a redacted request error.
    pub async fn update_release_date(
        &self,
        id: &crate::Id,
        date: &str,
        key: &crate::IdempotencyKey,
    ) -> Result<AdvancedPaymentResponse, Error> {
        self.0
            .send(
                Method::POST,
                &["v1", "advanced_payments", id.as_str(), "disburses"],
                None::<&()>,
                Some(&serde_json::json!({"money_release_date":date})),
                Some(key),
            )
            .await
    }
}
