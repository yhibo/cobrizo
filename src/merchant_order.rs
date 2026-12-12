//! MerchantOrder API. See the operation matrix for product and country restrictions.
mod models;
use crate::{Client, Error};
pub use models::{
    Collector, Create, MerchantOrderCollector, MerchantOrderItem, MerchantOrderItemRequest,
    MerchantOrderPayer, MerchantOrderPayerRequest, MerchantOrderPayment,
    MerchantOrderReceiverAddress, MerchantOrderReceiverAddressCity,
    MerchantOrderReceiverAddressCityRequest, MerchantOrderReceiverAddressCountry,
    MerchantOrderReceiverAddressCountryRequest, MerchantOrderReceiverAddressRequest,
    MerchantOrderReceiverAddressState, MerchantOrderReceiverAddressStateRequest,
    MerchantOrderResponse, MerchantOrderSearchResultsPage, MerchantOrderShipment,
    MerchantOrderShipmentRequest, MerchantOrderShippingEstimateDelivery,
    MerchantOrderShippingEstimateDeliveryRequest, MerchantOrderShippingOption,
    MerchantOrderShippingOptionRequest, MerchantOrderShippingSpeed,
    MerchantOrderShippingSpeedRequest, Search, Update,
};
use reqwest::Method;

/// MerchantOrder operations sharing a connection pool.
#[derive(Debug, Clone, Copy)]
pub struct Api<'a>(&'a Client);

impl Client {
    /// Access MerchantOrder operations.
    pub fn merchant_order(&self) -> Api<'_> {
        Api(self)
    }
}
impl<'a> Api<'a> {
    /// `POST /merchant_orders`. Use a distinct, persisted key for this intent.
    /// # Errors
    /// Returns a local validation failure or a redacted request error.
    pub async fn create(
        &self,
        input: &Create,
        key: &crate::IdempotencyKey,
    ) -> Result<MerchantOrderResponse, Error> {
        self.0
            .send(
                Method::POST,
                &["merchant_orders"],
                None::<&()>,
                Some(input),
                Some(key),
            )
            .await
    }

    /// `GET /merchant_orders/{merchantOrderId}`.
    /// # Errors
    /// Returns a local validation failure or a redacted request error.
    pub async fn get(&self, merchant_order_id: &crate::Id) -> Result<MerchantOrderResponse, Error> {
        self.0
            .send(
                Method::GET,
                &["merchant_orders", merchant_order_id.as_str()],
                None::<&()>,
                None::<&()>,
                None,
            )
            .await
    }

    /// `PUT /merchant_orders/{merchantOrderId}`. Use a distinct, persisted key for this intent.
    /// # Errors
    /// Returns a local validation failure or a redacted request error.
    pub async fn update(
        &self,
        merchant_order_id: &crate::Id,
        input: &Update,
        key: &crate::IdempotencyKey,
    ) -> Result<MerchantOrderResponse, Error> {
        self.0
            .send(
                Method::PUT,
                &["merchant_orders", merchant_order_id.as_str()],
                None::<&()>,
                Some(input),
                Some(key),
            )
            .await
    }

    /// `GET /merchant_orders/search`.
    /// # Errors
    /// Returns a local validation failure or a redacted request error.
    pub async fn search(&self, input: &Search) -> Result<MerchantOrderSearchResultsPage, Error> {
        self.0
            .send(
                Method::GET,
                &["merchant_orders", "search"],
                Some(&input.query()?),
                None::<&()>,
                None,
            )
            .await
    }
}
