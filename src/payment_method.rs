//! PaymentMethod API. See the operation matrix for product and country restrictions.
mod models;
use crate::{Client, Error};
pub use models::{
    PaymentMethodFinancialInstitutions, PaymentMethodResponse, PaymentMethodSettings,
    PaymentMethodSettingsBin, PaymentMethodSettingsCardNumber, PaymentMethodSettingsSecurityCode,
};
use reqwest::Method;

/// PaymentMethod operations sharing a connection pool.
#[derive(Debug, Clone, Copy)]
pub struct Api<'a>(&'a Client);

impl Client {
    /// Access PaymentMethod operations.
    pub fn payment_method(&self) -> Api<'_> {
        Api(self)
    }
}
impl<'a> Api<'a> {
    /// `GET /v1/payment_methods`.
    /// # Errors
    /// Returns a local validation failure or a redacted request error.
    pub async fn get(&self) -> Result<Vec<PaymentMethodResponse>, Error> {
        self.0
            .send(
                Method::GET,
                &["v1", "payment_methods"],
                None::<&()>,
                None::<&()>,
                None,
            )
            .await
    }
}
