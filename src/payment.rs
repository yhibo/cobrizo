//! Payment API. See the operation matrix for product and country restrictions.
mod models;
use crate::{Client, Error};
pub use models::{
    Accounts, AdditionalInfo, Address, AddressRequest, Amounts, AmountsRequest, AmountsResponse,
    ApplicationData, BackUrls, BankInfo, Barcode, BarcodeRequest, BusinessInfo, Card, Cardholder,
    CategoryDescriptor, ChargesDetails, ClientsIdentification, CollectorAmountResponse,
    CollectorBankInfo, Conversion, CounterCurrency, CounterCurrencyRequest, Create,
    CreateAdditionalInfo, CreatePaymentMethod, Data, Discount, Expanded, Fee, FeeDetails,
    ForwardDataRequest, FreeMethods, Gateway, GatewayReference, Identification,
    InvoicePeriodRequest, InvoicePeriodResponse, Items, MerchantAccount, MerchantServicesRequest,
    NetworkData, NetworkDataRequest, NetworkTransactionData, OrderRequest, Passenger, Payer,
    PayerAdditionalInfo, PayerAmountResponse, PayerBankInfo, PayerRequest, PaymentMethod,
    PaymentMethodData, PaymentMethodDataAuthentication, PaymentOrder, PaymentReferenceRequest,
    PaymentResponse, PaymentSearch, PaymentSearchPaging, PaymentSearchResult, Phone,
    PointOfInteraction, PointOfInteractionRequest, ReceiverAddress, ReferenceRequest,
    RefundResponse, Route, Rules, Search, SearchPayer, SearchTransactionDetails, Shipments,
    ShipmentsPayment, ShipmentsReceiverAddress, Source, SubMerchant, SubscriptionSequenceRequest,
    SubscriptionSequenceResponse, Tax, TaxRequest, ThreeDSInfo, TransactionData,
    TransactionDataReference, TransactionDataRequest, TransactionDetails,
    TransactionDetailsRequest, Update, UserAmountsRequest,
};
use reqwest::Method;

/// Payment operations sharing a connection pool.
#[derive(Debug, Clone, Copy)]
pub struct Api<'a>(&'a Client);

impl Client {
    /// Access Payment operations.
    pub fn payment(&self) -> Api<'_> {
        Api(self)
    }
}
impl<'a> Api<'a> {
    /// `GET /v1/payments/search`.
    /// # Errors
    /// Returns a local validation failure or a redacted request error.
    pub async fn search(&self, input: &Search) -> Result<PaymentSearch, Error> {
        self.0
            .send(
                Method::GET,
                &["v1", "payments", "search"],
                Some(&input.query()?),
                None::<&()>,
                None,
            )
            .await
    }

    /// `PUT /v1/payments/{id}`. Use a distinct, persisted key for this intent.
    /// # Errors
    /// Returns a local validation failure or a redacted request error.
    pub async fn cancel(
        &self,
        id: &crate::Id,
        key: &crate::IdempotencyKey,
    ) -> Result<PaymentResponse, Error> {
        self.0
            .send(
                Method::PUT,
                &["v1", "payments", id.as_str()],
                None::<&()>,
                Some(&serde_json::json!({"status":"cancelled"})),
                Some(key),
            )
            .await
    }

    /// `PUT /v1/payments/{id}`. Use a distinct, persisted key for this intent.
    /// # Errors
    /// Returns a local validation failure or a redacted request error.
    pub async fn capture(
        &self,
        id: &crate::Id,
        amount: Option<&crate::NumberAmount>,
        key: &crate::IdempotencyKey,
    ) -> Result<PaymentResponse, Error> {
        let mut data = serde_json::json!({"capture":true});
        if let Some(value) = amount {
            positive(value.as_str())?;
            data["transaction_amount"] =
                serde_json::to_value(value).map_err(|_| Error::InvalidInput("invalid amount"))?;
        }
        self.0
            .send(
                Method::PUT,
                &["v1", "payments", id.as_str()],
                None::<&()>,
                Some(&data),
                Some(key),
            )
            .await
    }

    /// `POST /v1/payments`. Use a distinct, persisted key for this intent.
    /// # Errors
    /// Returns a local validation failure or a redacted request error.
    pub async fn create(
        &self,
        input: &Create,
        key: &crate::IdempotencyKey,
    ) -> Result<PaymentResponse, Error> {
        self.0
            .send(
                Method::POST,
                &["v1", "payments"],
                None::<&()>,
                Some(input),
                Some(key),
            )
            .await
    }

    /// `GET /v1/payments/{id}`.
    /// # Errors
    /// Returns a local validation failure or a redacted request error.
    pub async fn get(&self, id: &crate::Id) -> Result<PaymentResponse, Error> {
        self.0
            .send(
                Method::GET,
                &["v1", "payments", id.as_str()],
                None::<&()>,
                None::<&()>,
                None,
            )
            .await
    }

    /// `PUT /v1/payments/{id}`. Use a distinct, persisted key for this intent.
    /// # Errors
    /// Returns a local validation failure or a redacted request error.
    pub async fn update(
        &self,
        id: &crate::Id,
        input: &Update,
        key: &crate::IdempotencyKey,
    ) -> Result<PaymentResponse, Error> {
        match (&input.capture, &input.transaction_amount) {
            (crate::Field::Value(true), crate::Field::Value(amount)) => positive(amount.as_str())?,
            (crate::Field::Value(true) | crate::Field::Null, _) => {
                return Err(Error::InvalidInput(
                    "use explicit capture or provide a positive amount",
                ));
            }
            _ => {}
        }
        self.0
            .send(
                Method::PUT,
                &["v1", "payments", id.as_str()],
                None::<&()>,
                Some(input),
                Some(key),
            )
            .await
    }
}

use crate::positive;
impl Api<'_> {
    /// Capture part of an authorized payment.
    /// # Errors
    /// Returns an error for zero amounts or a failed request.
    pub async fn capture_amount(
        &self,
        id: &crate::Id,
        amount: &crate::NumberAmount,
        key: &crate::IdempotencyKey,
    ) -> Result<PaymentResponse, Error> {
        self.capture(id, Some(amount), key).await
    }
}

crate::pagination::cursor!(PaymentSearchResult);
