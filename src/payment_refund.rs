//! PaymentRefund API. See the operation matrix for product and country restrictions.
mod models;
use crate::{Client, Error};
pub use models::{Create, RefundResponse, Source};
use reqwest::Method;

/// PaymentRefund operations sharing a connection pool.
#[derive(Debug, Clone, Copy)]
pub struct Api<'a>(&'a Client);

impl Client {
    /// Access PaymentRefund operations.
    pub fn payment_refund(&self) -> Api<'_> {
        Api(self)
    }
}
impl<'a> Api<'a> {
    /// `GET /v1/payments/{payment_id}/refunds/{refund_id}`.
    /// # Errors
    /// Returns a local validation failure or a redacted request error.
    pub async fn get(
        &self,
        payment_id: &crate::Id,
        refund_id: &crate::Id,
    ) -> Result<RefundResponse, Error> {
        self.0
            .send(
                Method::GET,
                &[
                    "v1",
                    "payments",
                    payment_id.as_str(),
                    "refunds",
                    refund_id.as_str(),
                ],
                None::<&()>,
                None::<&()>,
                None,
            )
            .await
    }

    /// `POST /v1/payments/{payment_id}/refunds`. Use a distinct, persisted key for this intent.
    /// # Errors
    /// Returns a local validation failure or a redacted request error.
    pub async fn create(
        &self,
        payment_id: &crate::Id,
        input: &Create,
        key: &crate::IdempotencyKey,
    ) -> Result<RefundResponse, Error> {
        positive(input.amount.as_str())?;
        self.0
            .send(
                Method::POST,
                &["v1", "payments", payment_id.as_str(), "refunds"],
                None::<&()>,
                Some(input),
                Some(key),
            )
            .await
    }

    /// `POST /v1/payments/{payment_id}/refunds`. Use a distinct, persisted key for this intent.
    /// # Errors
    /// Returns a local validation failure or a redacted request error.
    pub async fn total(
        &self,
        payment_id: &crate::Id,
        key: &crate::IdempotencyKey,
    ) -> Result<RefundResponse, Error> {
        self.0
            .send(
                Method::POST,
                &["v1", "payments", payment_id.as_str(), "refunds"],
                None::<&()>,
                Some(&serde_json::json!({})),
                Some(key),
            )
            .await
    }

    /// `GET /v1/payments/{payment_id}/refunds/`.
    /// # Errors
    /// Returns a local validation failure or a redacted request error.
    pub async fn list(&self, payment_id: &crate::Id) -> Result<Vec<RefundResponse>, Error> {
        self.0
            .send(
                Method::GET,
                &["v1", "payments", payment_id.as_str(), "refunds", ""],
                None::<&()>,
                None::<&()>,
                None,
            )
            .await
    }
}
use crate::positive;
