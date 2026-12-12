//! Point API. See the operation matrix for product and country restrictions.
mod models;
use crate::{Client, Error};
pub use models::{
    AdditionalInfo, CancelPaymentIntentResponse, ChangeDeviceOperatingMode,
    ChangeDeviceOperatingModeResponse, CreatePaymentIntent, Device, DeviceSearch, Event,
    GetDevicesResponse, GetPaymentIntentListResponse, IntentSearch, Paging, Payment,
    PaymentIntentResponse, PaymentIntentStatusResponse,
};
use reqwest::Method;

/// Point operations sharing a connection pool.
#[derive(Debug, Clone, Copy)]
pub struct Api<'a>(&'a Client);

impl Client {
    /// Access Point operations.
    pub fn point(&self) -> Api<'_> {
        Api(self)
    }
}
impl<'a> Api<'a> {
    /// `POST /point/integration-api/devices/{device_id}/payment-intents`. Use a distinct, persisted key for this intent.
    /// # Errors
    /// Returns a local validation failure or a redacted request error.
    /// Supply the amount in minor units. For example ARS 15.00 is 1500.
    pub async fn create_payment_intent(
        &self,
        device_id: &crate::Id,
        input: &CreatePaymentIntent,
        key: &crate::IdempotencyKey,
    ) -> Result<PaymentIntentResponse, Error> {
        if input.amount.unwrap_or_default() == 0 {
            return Err(Error::InvalidInput("expected positive Point minor units"));
        }
        self.0
            .send(
                Method::POST,
                &[
                    "point",
                    "integration-api",
                    "devices",
                    device_id.as_str(),
                    "payment-intents",
                ],
                None::<&()>,
                Some(input),
                Some(key),
            )
            .await
    }

    /// `GET /point/integration-api/payment-intents/{payment_intent_id}`.
    /// # Errors
    /// Returns a local validation failure or a redacted request error.
    pub async fn search_payment_intent(
        &self,
        payment_intent_id: &crate::Id,
    ) -> Result<PaymentIntentResponse, Error> {
        self.0
            .send(
                Method::GET,
                &[
                    "point",
                    "integration-api",
                    "payment-intents",
                    payment_intent_id.as_str(),
                ],
                None::<&()>,
                None::<&()>,
                None,
            )
            .await
    }

    /// `DELETE /point/integration-api/devices/{device_id}/payment-intents/{payment_intent_id}`. Use a distinct, persisted key for this intent.
    /// # Errors
    /// Returns a local validation failure or a redacted request error.
    pub async fn cancel_payment_intent(
        &self,
        device_id: &crate::Id,
        payment_intent_id: &crate::Id,
        key: &crate::IdempotencyKey,
    ) -> Result<CancelPaymentIntentResponse, Error> {
        self.0
            .send(
                Method::DELETE,
                &[
                    "point",
                    "integration-api",
                    "devices",
                    device_id.as_str(),
                    "payment-intents",
                    payment_intent_id.as_str(),
                ],
                None::<&()>,
                None::<&()>,
                Some(key),
            )
            .await
    }

    /// `GET /point/integration-api/payment-intents/events`.
    /// # Errors
    /// Returns a local validation failure or a redacted request error.
    pub async fn get_payment_intent_list(
        &self,
        input: &IntentSearch,
    ) -> Result<GetPaymentIntentListResponse, Error> {
        self.0
            .send(
                Method::GET,
                &["point", "integration-api", "payment-intents", "events"],
                Some(input),
                None::<&()>,
                None,
            )
            .await
    }

    /// `GET /point/integration-api/payment-intents/{payment_intent_id}/events`.
    /// # Errors
    /// Returns a local validation failure or a redacted request error.
    pub async fn get_payment_intent_status(
        &self,
        payment_intent_id: &crate::Id,
    ) -> Result<PaymentIntentStatusResponse, Error> {
        self.0
            .send(
                Method::GET,
                &[
                    "point",
                    "integration-api",
                    "payment-intents",
                    payment_intent_id.as_str(),
                    "events",
                ],
                None::<&()>,
                None::<&()>,
                None,
            )
            .await
    }

    /// `GET /point/integration-api/devices`.
    /// # Errors
    /// Returns a local validation failure or a redacted request error.
    pub async fn get_devices(&self, input: &DeviceSearch) -> Result<GetDevicesResponse, Error> {
        self.0
            .send(
                Method::GET,
                &["point", "integration-api", "devices"],
                Some(input),
                None::<&()>,
                None,
            )
            .await
    }

    /// `PATCH /point/integration-api/devices/{device_id}`. Use a distinct, persisted key for this intent.
    /// # Errors
    /// Returns a local validation failure or a redacted request error.
    pub async fn change_device_operating_mode(
        &self,
        device_id: &crate::Id,
        input: &ChangeDeviceOperatingMode,
        key: &crate::IdempotencyKey,
    ) -> Result<ChangeDeviceOperatingModeResponse, Error> {
        self.0
            .send(
                Method::PATCH,
                &["point", "integration-api", "devices", device_id.as_str()],
                None::<&()>,
                Some(input),
                Some(key),
            )
            .await
    }
}
