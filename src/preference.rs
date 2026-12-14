//! Preference API. See the operation matrix for product and country restrictions.
//!
//! For Checkout Pro, persist the preference ID with the sale. Wallet uses that
//! ID. Direct redirects use `init_point` even during integration tests, per the
//! [preference reference](https://www.mercadopago.com.ar/developers/es/reference/online-payments/checkout-pro-preferences/get-preference/get).
//! Keep URLs private and reconcile payment separately.
mod models;
use crate::{Client, Error};
pub use models::{
    Address, AddressResponse, Amounts, BackUrls, CategoryDescriptor, CounterCurrency, Create,
    DifferentialPricing, Elements, ExcludedPaymentMethods, ExcludedPaymentTypes, FreeMethods,
    Identification, Items, Paging, Passenger, Payer, PaymentMethods, Phone, PreferenceResponse,
    PreferenceSearchResponse, ReceiverAddress, RedirectUrls, Route, Search, Shipments, Tax, Track,
    TrackValues, Update, UserAmounts,
};
use reqwest::Method;

/// Preference operations sharing a connection pool.
#[derive(Debug, Clone, Copy)]
pub struct Api<'a>(&'a Client);

impl Client {
    /// Access Preference operations.
    pub fn preference(&self) -> Api<'_> {
        Api(self)
    }
}
impl<'a> Api<'a> {
    /// `GET /checkout/preferences/{preferenceId}`.
    /// # Errors
    /// Returns a local validation failure or a redacted request error.
    pub async fn get(&self, preference_id: &crate::Id) -> Result<PreferenceResponse, Error> {
        self.0
            .send(
                Method::GET,
                &["checkout", "preferences", preference_id.as_str()],
                None::<&()>,
                None::<&()>,
                None,
            )
            .await
    }

    /// `POST /checkout/preferences`. Use a distinct, persisted key for this intent.
    /// # Errors
    /// Returns a local validation failure or a redacted request error.
    pub async fn create(
        &self,
        input: &Create,
        key: &crate::IdempotencyKey,
    ) -> Result<PreferenceResponse, Error> {
        self.0
            .send(
                Method::POST,
                &["checkout", "preferences"],
                None::<&()>,
                Some(input),
                Some(key),
            )
            .await
    }

    /// `PUT /checkout/preferences/{id}`. Use a distinct, persisted key for this intent.
    /// # Errors
    /// Returns a local validation failure or a redacted request error.
    pub async fn update(
        &self,
        id: &crate::Id,
        input: &Update,
        key: &crate::IdempotencyKey,
    ) -> Result<PreferenceResponse, Error> {
        self.0
            .send(
                Method::PUT,
                &["checkout", "preferences", id.as_str()],
                None::<&()>,
                Some(input),
                Some(key),
            )
            .await
    }

    /// `GET /checkout/preferences/search`.
    ///
    /// The [search window](https://www.mercadopago.com.ar/developers/es/reference/online-payments/checkout-pro-preferences/search-preferences/get)
    /// covers the last 90 days. Use [Self::get] with the stored ID for older preferences.
    /// An empty page cannot establish that creation failed.
    /// # Errors
    /// Returns a local validation failure or a redacted request error.
    pub async fn search(&self, input: &Search) -> Result<PreferenceSearchResponse, Error> {
        self.0
            .send(
                Method::GET,
                &["checkout", "preferences", "search"],
                Some(&input.query()?),
                None::<&()>,
                None,
            )
            .await
    }
}
