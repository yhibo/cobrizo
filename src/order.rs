//! Order API. See the operation matrix for product and country restrictions.
//!
//! [Checkout Pro](https://www.mercadopago.com.ar/developers/es/docs/checkout-pro-orders/create-order)
//! uses an online order with manual processing. Persist the ID and use the
//! complete `checkout_url` from creation. Check the current state before
//! offering the link. A canceled order can still carry a checkout URL.
//! Reconcile against an authenticated read by ID before fulfillment.
//!
//! For Argentine cash vouchers, the ticket URL and barcode can also survive
//! cancellation. Offer them only for the expected unpaid ticket while both
//! the order and its payment report `action_required` and `waiting_payment`.
//! In Point simulations, check the payment amount when the order omits
//! `total_amount`. A paid total can persist after a refund. Reconcile
//! `refunded_amount` with the refund linked to the original payment.
mod models;
use crate::{Client, Error};
pub use models::{
    AdditionalInfo, AdditionalPayer, Address, Attempt, AutomaticPayments, AutomaticPaymentsInvoice,
    AutomaticPaymentsPeriod, AutomaticPaymentsSubscription, CashOutAdditionalInfo, CashOutRequest,
    CashOutResponse, ChargebackResponse, Config, Create, CreateOrderConfig,
    CreateOrderConfigLocation, CreateOrderConfigPoint, CreatePaymentMethodRequest,
    CreateTransaction, DifferentialPricing, DifferentialPricingRequest,
    DiscountPaymentMethodResponse, DiscountResponse, DiscountsResponse, Events,
    ExternalCategoryResponse, Identification, InstallmentsAvailableResponse, InstallmentsConfig,
    InstallmentsInterestFreeConfig, InstallmentsInterestFreeResponse, InstallmentsResponse,
    IntegrationDataRequest, IntegrationDataResponse, InvoicePeriod, Item, OnlineConfig,
    OnlineConfigRequest, OrderDiscountsRequest, OrderDiscountsRequestPaymentMethods, OrderResponse,
    OrderSearchResponse, OrderShipmentAddressResponse, OrderShipmentResponse,
    OrderShipmentResponseFreeMethods, OrderSplitRequest, OrderSplitResponse, OrderTaxRequest,
    PagingResponse, PayerRequest, PayerResponse, PaymentApiResponse, PaymentCardResponse,
    PaymentCardResponseCardholder, PaymentMethodConfig, PaymentMethodConfigRequest,
    PaymentMethodRequest, PaymentMethodResponse, PaymentRequest, PaymentResponse, Phone,
    PointConfigResponse, QrConfigRequest, QrConfigResponse, Refund, RefundItem, RefundResponse,
    RetriesConfig, Search, ShipmentAddressRequest, ShipmentRequest, ShippingFreeMethod,
    SplitRefund, SplitRules, SponsorRequest, SponsorResponse, StoredCredential, SubMerchant,
    SubscriptionData, SubscriptionSequence, TaxResponse, Track, TrackValues,
    TransactionRefundRequest, TransactionSecurity, TransactionSecurityResponse,
    TransactionsApiResponse, TransactionsRequest, TransactionsResponse, TravelPassenger,
    TravelRoute, TypeResponse, UpdateTransaction,
};
use reqwest::Method;

impl OrderResponse {
    /// Returns true if the order or any of its payments explicitly reports live mode.
    ///
    /// A false result includes responses without environment flags. It cannot
    /// confirm test mode. Verify the application, credentials and seller separately.
    #[must_use]
    pub fn reports_live_mode(&self) -> bool {
        self.live_mode == Some(true)
            || self
                .transactions
                .as_ref()
                .and_then(|tx| tx.payments.as_ref())
                .is_some_and(|payments| payments.iter().any(|p| p.live_mode == Some(true)))
    }
}

/// One participant in a split order. Use the same identifier kind as the original split.
/// The identifier is redacted in debug output.
#[derive(Clone, Copy, Eq, Hash, PartialEq, serde::Serialize)]
pub enum SplitTarget<'a> {
    /// Receiver identifier from a 1:N split, preserved as text.
    #[serde(rename = "receiver_id")]
    Receiver(&'a str),
    /// Numeric user identifier for integrations using `user_id`.
    #[serde(rename = "user_id")]
    User(u64),
}

impl std::fmt::Debug for SplitTarget<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("SplitTarget([redacted])")
    }
}

impl SplitTarget<'_> {
    fn validate(self) -> Result<(), Error> {
        let valid = match self {
            Self::User(user) => user > 0,
            Self::Receiver(receiver) => {
                !receiver.is_empty()
                    && !receiver
                        .chars()
                        .any(|c| c.is_whitespace() || c.is_control())
            }
        };
        if valid {
            Ok(())
        } else {
            Err(Error::InvalidInput("invalid split recipient"))
        }
    }
}

/// Order operations sharing a connection pool.
#[derive(Debug, Clone, Copy)]
pub struct Api<'a>(&'a Client);

impl Client {
    /// Access Order operations.
    pub fn order(&self) -> Api<'_> {
        Api(self)
    }
}
impl<'a> Api<'a> {
    /// `POST /v1/orders`. Use a distinct, persisted key for this intent.
    /// # Errors
    /// Returns a local validation failure or a redacted request error.
    pub async fn create(
        &self,
        input: &Create,
        key: &crate::IdempotencyKey,
    ) -> Result<OrderResponse, Error> {
        self.0
            .send(
                Method::POST,
                &["v1", "orders"],
                None::<&()>,
                Some(input),
                Some(key),
            )
            .await
    }

    /// `GET /v1/orders/{id}`.
    /// # Errors
    /// Returns a local validation failure or a redacted request error.
    pub async fn get(&self, id: &crate::Id) -> Result<OrderResponse, Error> {
        self.0
            .send(
                Method::GET,
                &["v1", "orders", id.as_str()],
                None::<&()>,
                None::<&()>,
                None,
            )
            .await
    }

    /// `POST /v1/orders/{id}/process`. Use a distinct, persisted key for this intent.
    /// # Errors
    /// Returns a local validation failure or a redacted request error.
    pub async fn process(
        &self,
        id: &crate::Id,
        key: &crate::IdempotencyKey,
    ) -> Result<OrderResponse, Error> {
        self.0
            .send(
                Method::POST,
                &["v1", "orders", id.as_str(), "process"],
                None::<&()>,
                None::<&()>,
                Some(key),
            )
            .await
    }

    /// `POST /v1/orders/{id}/capture`. Use a distinct, persisted key for this intent.
    /// # Errors
    /// Returns a local validation failure or a redacted request error.
    pub async fn capture(
        &self,
        id: &crate::Id,
        key: &crate::IdempotencyKey,
    ) -> Result<OrderResponse, Error> {
        self.0
            .send(
                Method::POST,
                &["v1", "orders", id.as_str(), "capture"],
                None::<&()>,
                None::<&()>,
                Some(key),
            )
            .await
    }

    /// `POST /v1/orders/{id}/events`. Only for Point test orders.
    /// A simulated QR payment method on Point is distinct from a QR order.
    /// Never send events to standalone QR orders.
    ///
    /// HTTP 204 acknowledges the event. Use [`Self::get`] to check the same order
    /// and payment. Early reads can still show `created` or `at_terminal`.
    /// For `action_required`, inspect both status details for `check_on_terminal`.
    /// Read the payment method and provider from the payment response. The
    /// simulated `payment_method_type` need not match the returned method type.
    /// The client sends an idempotency key, but the event endpoint documents
    /// no deduplication guarantee. Wait for the transition without replaying it.
    /// # Errors
    /// Returns a local validation failure or a redacted request error.
    pub async fn events(
        &self,
        id: &crate::Id,
        input: &Events,
        key: &crate::IdempotencyKey,
    ) -> Result<(), Error> {
        input.validate()?;
        self.0
            .send(
                Method::POST,
                &["v1", "orders", id.as_str(), "events"],
                None::<&()>,
                Some(input),
                Some(key),
            )
            .await
    }

    /// `POST /v1/orders/{id}/cancel`. Use a distinct, persisted key for this intent.
    /// # Errors
    /// Returns a local validation failure or a redacted request error.
    pub async fn cancel(
        &self,
        id: &crate::Id,
        key: &crate::IdempotencyKey,
    ) -> Result<OrderResponse, Error> {
        self.0
            .send(
                Method::POST,
                &["v1", "orders", id.as_str(), "cancel"],
                None::<&()>,
                None::<&()>,
                Some(key),
            )
            .await
    }

    /// Refund specified positive amounts by transaction or by split participant.
    /// For a single online payment, build the request with [`Refund::online_partial`].
    /// Use a single identifier kind per split batch. For a full refund of one
    /// participant, call [`Self::refund_split_total`]. Persist one key per intent.
    /// # Errors
    /// Returns a local validation failure or a redacted request error.
    pub async fn refund(
        &self,
        id: &crate::Id,
        input: &Refund,
        key: &crate::IdempotencyKey,
    ) -> Result<OrderResponse, Error> {
        input.validate()?;
        self.send_refund(id, Some(input), key).await
    }

    /// Refund the full amount of one participant's split. Other participants
    /// are excluded. For the entire order use [`Self::refund_total`].
    ///
    /// Sends exactly one target in `splits`, without an amount. Use the identifier
    /// from the original allocation and a distinct, persisted key for this intent.
    /// See [split refunds](https://www.mercadopago.com.ar/developers/es/docs/checkout-api-orders/resources/split-payments-1-n).
    ///
    /// # Errors
    /// Returns a validation error for an invalid target or a redacted request
    /// error. Reconcile any indeterminate result before attempting another write.
    pub async fn refund_split_total(
        &self,
        id: &crate::Id,
        target: SplitTarget<'_>,
        key: &crate::IdempotencyKey,
    ) -> Result<OrderResponse, Error> {
        #[derive(serde::Serialize)]
        struct SingleSplit<'a> {
            splits: [SplitTarget<'a>; 1],
        }
        target.validate()?;
        self.send_refund(id, Some(&SingleSplit { splits: [target] }), key)
            .await
    }

    async fn send_refund(
        &self,
        id: &crate::Id,
        body: Option<&impl serde::Serialize>,
        key: &crate::IdempotencyKey,
    ) -> Result<OrderResponse, Error> {
        self.0
            .send(
                Method::POST,
                &["v1", "orders", id.as_str(), "refund"],
                None::<&()>,
                body,
                Some(key),
            )
            .await
    }

    /// `GET /v1/orders`. Choosing `page` or `page_size` suppresses automatic
    /// offset and limit defaults. An explicit zero limit retains Go's default of 30.
    /// Use the pagination scheme and date range documented for your integration.
    /// # Errors
    /// Returns a local validation failure or a redacted request error.
    pub async fn search(&self, input: &Search) -> Result<OrderSearchResponse, Error> {
        let mut query = input.query()?;
        // Do not add offset=0 to a request for a later page.
        if query.contains_key("page") || query.contains_key("page_size") {
            if input.limit.is_none() {
                query.remove("limit");
            }
            if input.offset.is_none() {
                query.remove("offset");
            }
        }
        self.0
            .send(
                Method::GET,
                &["v1", "orders"],
                Some(&query),
                None::<&()>,
                None,
            )
            .await
    }

    /// `POST /v1/orders/{id}/transactions`. Use a distinct, persisted key for this intent.
    /// # Errors
    /// Returns a local validation failure or a redacted request error.
    pub async fn create_transaction(
        &self,
        id: &crate::Id,
        input: &CreateTransaction,
        key: &crate::IdempotencyKey,
    ) -> Result<TransactionsApiResponse, Error> {
        self.0
            .send::<TransactionReceipt<TransactionsResponse>>(
                Method::POST,
                &["v1", "orders", id.as_str(), "transactions"],
                None::<&()>,
                Some(input),
                Some(key),
            )
            .await
            .map(|receipt| receipt.0)
    }

    /// `PUT /v1/orders/{id}/transactions/{transactionId}`. Use a distinct, persisted key for this intent.
    /// # Errors
    /// Returns a local validation failure or a redacted request error.
    pub async fn update_transaction(
        &self,
        id: &crate::Id,
        transaction_id: &crate::Id,
        input: &UpdateTransaction,
        key: &crate::IdempotencyKey,
    ) -> Result<PaymentApiResponse, Error> {
        self.0
            .send::<TransactionReceipt<PaymentResponse>>(
                Method::PUT,
                &[
                    "v1",
                    "orders",
                    id.as_str(),
                    "transactions",
                    transaction_id.as_str(),
                ],
                None::<&()>,
                Some(input),
                Some(key),
            )
            .await
            .map(|receipt| receipt.0)
    }

    /// `DELETE /v1/orders/{id}/transactions/{transactionId}`. Use a distinct, persisted key for this intent.
    /// # Errors
    /// Returns a local validation failure or a redacted request error.
    pub async fn delete_transaction(
        &self,
        id: &crate::Id,
        transaction_id: &crate::Id,
        key: &crate::IdempotencyKey,
    ) -> Result<(), Error> {
        self.0
            .send(
                Method::DELETE,
                &[
                    "v1",
                    "orders",
                    id.as_str(),
                    "transactions",
                    transaction_id.as_str(),
                ],
                None::<&()>,
                None::<&()>,
                Some(key),
            )
            .await
    }
}

impl Api<'_> {
    /// Request cancellation even when a Point order is already at the terminal.
    ///
    /// A successful request can leave the order and payment `at_terminal` with
    /// payment detail `cancellation_requested` (HTTP 202). Wait for the cancellation
    /// notification and reconcile both states with [`Self::get`] before treating
    /// the sale as canceled.
    /// # Errors
    /// Returns an API failure, including when the order is no longer cancelable.
    pub async fn cancel_at_terminal(
        &self,
        id: &crate::Id,
        key: &crate::IdempotencyKey,
    ) -> Result<OrderResponse, Error> {
        self.0.allow_terminal_cancel().order().cancel(id, key).await
    }
    /// Explicitly refund the remaining order balance, without a partial request body.
    /// # Errors
    /// Reconcile on an indeterminate result before another attempt.
    pub async fn refund_total(
        &self,
        id: &crate::Id,
        key: &crate::IdempotencyKey,
    ) -> Result<OrderResponse, Error> {
        self.send_refund(id, None::<&()>, key).await
    }
}
impl Events {
    fn validate(&self) -> Result<(), Error> {
        let detail = self.status_detail.as_deref();
        let method = self.payment_method_id.as_deref();
        let kind = self.payment_method_type.as_deref();
        let valid = match self.status.as_str() {
            "processed" => matches!(detail, None | Some("accredited")),
            "failed" => matches!(
                detail,
                None | Some(
                    "bad_filled_card_data"
                        | "required_call_for_authorize"
                        | "card_disabled"
                        | "high_risk"
                        | "insufficient_amount"
                        | "invalid_installments"
                        | "max_attempts_exceeded"
                        | "rejected_other_reason"
                        | "processing_error"
                )
            ),
            "canceled" | "expired" | "refunded" | "action_required" => {
                detail.is_none() && method.is_none()
            }
            _ => false,
        } && matches!(
            method,
            None | Some(
                "amex"
                    | "master"
                    | "visa"
                    | "debmaster"
                    | "debvisa"
                    | "argencard"
                    | "cabal"
                    | "cencosud"
                    | "cmr"
                    | "diners"
                    | "naranja"
                    | "debcabal"
                    | "elo"
                    | "hipercard"
                    | "voucher_card"
            )
        ) && matches!(
            kind,
            None | Some("credit_card" | "debit_card" | "qr" | "voucher_card")
        ) && self
            .installments
            .is_none_or(|n| n > 0 && kind == Some("credit_card"));
        if !valid {
            return Err(Error::InvalidInput("inconsistent Point event"));
        }
        Ok(())
    }
}
impl Refund {
    /// Build a [Checkout API partial refund](https://www.mercadopago.com.ar/developers/es/reference/online-payments/checkout-api/refund-order/post)
    /// for one payment in an online order. Keeps the amount's exact wire scale.
    ///
    /// Use the original `transactions.payments[].id`. Check the remaining
    /// refundable balance separately. This constructor validates the initial
    /// request only. Pass it unchanged to [`Api::refund`] with a persisted key.
    ///
    /// ```
    /// use cobrizo::order::Refund;
    /// let request = Refund::online_partial("PAY1".parse()?, "501.00".parse()?)?;
    /// let body = serde_json::to_value(request)?;
    /// assert_eq!(body["transactions"][0]["amount"], "501.00");
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    ///
    /// # Errors
    /// Returns [`Error::InvalidInput`] for zero or a fractional part other
    /// than two digits. Whole numbers are accepted without a decimal point.
    pub fn online_partial(payment_id: crate::Id, amount: crate::Amount) -> Result<Self, Error> {
        let value = amount.as_str();
        crate::positive(value)?;
        if value
            .split_once('.')
            .is_some_and(|(_, fraction)| fraction.len() != 2)
        {
            return Err(Error::InvalidInput(
                "expected a whole amount or two decimal places",
            ));
        }
        Ok(Self {
            transactions: Some(vec![TransactionRefundRequest {
                id: Some(payment_id),
                amount: Some(amount),
            }]),
            splits: None,
        })
    }

    fn validate(&self) -> Result<(), Error> {
        let invalid = Error::InvalidInput("expected distinct refund targets with positive amounts");
        match (&self.transactions, &self.splits) {
            (Some(list), None) if !list.is_empty() => {
                let mut seen = std::collections::HashSet::with_capacity(list.len());
                for item in list {
                    let (Some(id), Some(amount)) = (&item.id, &item.amount) else {
                        return Err(invalid);
                    };
                    if !seen.insert(id.as_str()) {
                        return Err(invalid);
                    }
                    crate::positive(amount.as_str())?;
                }
            }
            (None, Some(list)) if !list.is_empty() => {
                let mut seen = std::collections::HashSet::with_capacity(list.len());
                let kind = std::mem::discriminant(&list[0]);
                for item in list {
                    let (target, amount) = match item {
                        SplitRefund::Receiver {
                            receiver_id,
                            amount,
                        } => (SplitTarget::Receiver(receiver_id), amount),
                        SplitRefund::User { user_id, amount } => {
                            (SplitTarget::User(*user_id), amount)
                        }
                    };
                    target.validate()?;
                    if std::mem::discriminant(item) != kind || !seen.insert(target) {
                        return Err(invalid);
                    }
                    let Some(amount) = amount else {
                        return Err(invalid);
                    };
                    crate::positive(amount.as_str())?;
                }
            }
            _ => return Err(invalid),
        }
        Ok(())
    }
}

// A partial nested resource may omit its fields. A write receipt needs recognizable data.
// Validation at decoding time preserves the response metadata and the indeterminate flag.
struct TransactionReceipt<T>(T);

trait Receipt {
    fn recognizable(&self) -> bool;
}

impl Receipt for PaymentResponse {
    fn recognizable(&self) -> bool {
        self.id.is_some()
            || self.amount.is_some()
            || self.payment_method.as_ref().is_some_and(|method| {
                method.id.is_some()
                    || method
                        .financial_institution
                        .as_deref()
                        .is_some_and(|s| !s.trim().is_empty())
                    || method.kind.as_deref().is_some_and(|s| !s.trim().is_empty())
            })
    }
}

impl Receipt for TransactionsResponse {
    fn recognizable(&self) -> bool {
        self.payments.iter().flatten().any(Receipt::recognizable)
            || self
                .cash_outs
                .iter()
                .flatten()
                .any(|entry| entry.id.is_some() || entry.amount.is_some())
    }
}

impl<'de, T: serde::Deserialize<'de> + Receipt> serde::Deserialize<'de> for TransactionReceipt<T> {
    fn deserialize<D: serde::Deserializer<'de>>(de: D) -> Result<Self, D::Error> {
        let data = T::deserialize(de)?;
        if data.recognizable() {
            Ok(Self(data))
        } else {
            Err(serde::de::Error::custom("empty transaction receipt"))
        }
    }
}
