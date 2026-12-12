//! Payment API. See the operation matrix for product and country restrictions.
mod models;
use crate::{Client, Error};
pub use models::{
    Accounts, AdditionalInfo, Address, AddressRequest, Amounts, ApplicationData, BankInfo, Barcode,
    BusinessInfo, Card, Cardholder, CategoryDescriptor, ChargesDetails, ClientsIdentification,
    CollectorBankInfo, Create, CreateAdditionalInfo, CreatePaymentMethod, Data, Discount, Expanded,
    Fee, FeeDetails, ForwardDataRequest, FreeMethods, Gateway, GatewayReference, Identification,
    InvoicePeriodRequest, InvoicePeriodResponse, Items, MerchantAccount, NetworkData,
    NetworkDataRequest, NetworkTransactionData, Passenger, Payer, PayerAdditionalInfo,
    PayerBankInfo, PayerRequest, PaymentMethod, PaymentMethodData, PaymentMethodDataAuthentication,
    PaymentOrder, PaymentReferenceRequest, PaymentResponse, PaymentSearch, PaymentSearchPaging,
    PaymentSearchResult, Phone, PointOfInteraction, PointOfInteractionRequest, ReceiverAddress,
    ReferenceRequest, RefundResponse, Route, Rules, Search, SearchPayer, SearchTransactionDetails,
    Shipments, ShipmentsPayment, ShipmentsReceiverAddress, Source, SubMerchant,
    SubscriptionSequenceRequest, SubscriptionSequenceResponse, Tax, ThreeDSInfo, TransactionData,
    TransactionDataReference, TransactionDataRequest, TransactionDetails,
    TransactionDetailsRequest, Update,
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
                Some(input),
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

    /// Load matching results lazily. Stops on an empty page or when the total is reached.
    pub fn search_all(&self, query: &Search) -> Results<'a> {
        Results {
            api: *self,
            query: query.clone(),
            items: Vec::new().into_iter(),
            done: false,
        }
    }
}
use crate::positive;

/// A lazy cursor with an independent offset. Dropping the cursor stops further reads.
#[derive(Debug)]
pub struct Results<'a> {
    api: Api<'a>,
    query: Search,
    items: std::vec::IntoIter<PaymentSearchResult>,
    done: bool,
}
impl Results<'_> {
    /// Return the next item, fetching one page if needed.
    /// # Errors
    /// Propagates retrieval errors without advancing the offset.
    pub async fn next(&mut self) -> Result<Option<PaymentSearchResult>, Error> {
        if let Some(item) = self.items.next() {
            return Ok(Some(item));
        }
        if self.done {
            return Ok(None);
        }
        let offset = self.query.offset.unwrap_or_default();
        self.query.offset = Some(offset);
        self.query.limit.get_or_insert(100);
        let page = self.api.search(&self.query).await?;
        let items = page.results.unwrap_or_default();
        let next = offset
            .checked_add(items.len() as u64)
            .ok_or(Error::InvalidInput("pagination overflow"))?;
        self.done = items.is_empty()
            || page
                .paging
                .and_then(|p| p.total)
                .is_some_and(|total| next >= total);
        self.query.offset = Some(next);
        self.items = items.into_iter();
        Ok(self.items.next())
    }
}
