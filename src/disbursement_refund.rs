//! DisbursementRefund API. See the operation matrix for product and country restrictions.
mod models;
use crate::{Client, Error};
pub use models::{
    Create, CreateAll, DisbursementRefundListAllResponse, DisbursementRefundResponse,
};
use reqwest::Method;

/// DisbursementRefund operations sharing a connection pool.
#[derive(Debug, Clone, Copy)]
pub struct Api<'a>(&'a Client);

impl Client {
    /// Access DisbursementRefund operations.
    pub fn disbursement_refund(&self) -> Api<'_> {
        Api(self)
    }
}
impl<'a> Api<'a> {
    /// `GET /v1/advanced_payments/{advancedPaymentId}/refunds`.
    /// # Errors
    /// Returns a local validation failure or a redacted request error.
    pub async fn list_all(
        &self,
        advanced_payment_id: &crate::Id,
    ) -> Result<DisbursementRefundListAllResponse, Error> {
        self.0
            .send(
                Method::GET,
                &[
                    "v1",
                    "advanced_payments",
                    advanced_payment_id.as_str(),
                    "refunds",
                ],
                None::<&()>,
                None::<&()>,
                None,
            )
            .await
    }

    /// `POST /v1/advanced_payments/{advancedPaymentId}/refunds`. Use a distinct, persisted key for this intent.
    /// # Errors
    /// Returns a local validation failure or a redacted request error.
    pub async fn create_all(
        &self,
        advanced_payment_id: &crate::Id,
        input: &CreateAll,
        key: &crate::IdempotencyKey,
    ) -> Result<DisbursementRefundResponse, Error> {
        positive(input.amount.as_str())?;
        self.0
            .send(
                Method::POST,
                &[
                    "v1",
                    "advanced_payments",
                    advanced_payment_id.as_str(),
                    "refunds",
                ],
                None::<&()>,
                Some(input),
                Some(key),
            )
            .await
    }

    /// `POST /v1/advanced_payments/{advancedPaymentId}/disbursements/{disbursementId}/refunds`. Use a distinct, persisted key for this intent.
    /// # Errors
    /// Returns a local validation failure or a redacted request error.
    pub async fn create(
        &self,
        advanced_payment_id: &crate::Id,
        disbursement_id: &crate::Id,
        input: &Create,
        key: &crate::IdempotencyKey,
    ) -> Result<DisbursementRefundResponse, Error> {
        positive(input.amount.as_str())?;
        self.0
            .send(
                Method::POST,
                &[
                    "v1",
                    "advanced_payments",
                    advanced_payment_id.as_str(),
                    "disbursements",
                    disbursement_id.as_str(),
                    "refunds",
                ],
                None::<&()>,
                Some(input),
                Some(key),
            )
            .await
    }
}
use crate::positive;

impl Api<'_> {
    /// Refund the full amount of one disbursement.
    /// # Errors
    /// Returns a redacted request error if the response cannot be confirmed.
    pub async fn total(
        &self,
        advanced_payment_id: &crate::Id,
        disbursement_id: &crate::Id,
        key: &crate::IdempotencyKey,
    ) -> Result<DisbursementRefundResponse, Error> {
        self.0
            .send(
                Method::POST,
                &[
                    "v1",
                    "advanced_payments",
                    advanced_payment_id.as_str(),
                    "disbursements",
                    disbursement_id.as_str(),
                    "refunds",
                ],
                None::<&()>,
                Some(&serde_json::json!({})),
                Some(key),
            )
            .await
    }

    /// Refund the full advanced payment across all disbursements.
    /// # Errors
    /// Returns a redacted request error if the response cannot be confirmed.
    pub async fn total_all(
        &self,
        advanced_payment_id: &crate::Id,
        key: &crate::IdempotencyKey,
    ) -> Result<DisbursementRefundResponse, Error> {
        self.0
            .send(
                Method::POST,
                &[
                    "v1",
                    "advanced_payments",
                    advanced_payment_id.as_str(),
                    "refunds",
                ],
                None::<&()>,
                Some(&serde_json::json!({})),
                Some(key),
            )
            .await
    }
}
