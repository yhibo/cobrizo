use std::time::Duration;

use reqwest::Method;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use super::{Qr, external_id};
use crate::{Amount, Currency, Error, Id, IdempotencyKey};

/// Presentation of an order to the buyer.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    /// Use the reusable code returned by register creation.
    Static,
    /// Generate a unique code from [Order::qr_data].
    Dynamic,
    /// Accept either code for the same single payment.
    Hybrid,
}

/// One product or service in a QR order.
#[derive(Clone, Serialize, Deserialize)]
pub struct Item {
    /// Product description, up to 150 characters.
    pub title: String,
    /// Exact nonnegative unit price in the seller's currency.
    pub unit_price: Amount,
    /// Number of units purchased.
    pub quantity: u32,
    /// Short measurement name, up to 10 characters.
    pub unit_measure: String,
    /// Optional catalog code, up to 30 characters.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub external_code: Option<String>,
    /// Up to ten category IDs. Incompatible with explicit discounts.
    #[serde(
        skip_serializing_if = "Vec::is_empty",
        serialize_with = "categories",
        default,
        deserialize_with = "category_ids"
    )]
    pub external_categories: Vec<Id>,
}

fn categories<S: Serializer>(ids: &[Id], serializer: S) -> Result<S::Ok, S::Error> {
    #[derive(Serialize)]
    struct Category<'a> {
        id: &'a Id,
    }
    serializer.collect_seq(ids.iter().map(|id| Category { id }))
}

fn category_ids<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<Id>, D::Error> {
    #[derive(Deserialize)]
    struct Category {
        id: Id,
    }
    let entries = Vec::<Category>::deserialize(d)?;
    Ok(entries.into_iter().map(|c| c.id).collect())
}

impl Item {
    /// Set the required line fields. [CreateOrder::new] checks them together.
    pub fn new(
        title: impl Into<String>,
        unit_price: Amount,
        quantity: u32,
        unit_measure: impl Into<String>,
    ) -> Self {
        Self {
            title: title.into(),
            unit_price,
            quantity,
            unit_measure: unit_measure.into(),
            external_code: None,
            external_categories: Vec::new(),
        }
    }

    fn subtotal(&self) -> Result<u128, Error> {
        if self.title.trim().is_empty()
            || self.title.chars().count() > 150
            || self.unit_measure.trim().is_empty()
            || self.unit_measure.chars().count() > 10
            || self
                .external_code
                .as_ref()
                .is_some_and(|s| s.chars().count() > 30)
            || self.external_categories.len() > 10
            || self.quantity == 0
        {
            return Err(Error::InvalidInput("invalid QR item"));
        }
        cents(&self.unit_price)?
            .checked_mul(u128::from(self.quantity))
            .ok_or(Error::InvalidInput("QR subtotal overflow"))
    }
}

// Argentina's QR API accepts whole values or exactly two fractional digits.
// Amount has already checked sign, digits and leading zeroes.
fn cents(value: &Amount) -> Result<u128, Error> {
    let (whole, fractional) = value
        .as_str()
        .split_once('.')
        .unwrap_or((value.as_str(), "00"));
    if fractional.len() != 2 {
        return Err(Error::InvalidInput(
            "QR amount must have zero or two decimal places",
        ));
    }
    whole
        .parse::<u128>()
        .ok()
        .and_then(|n| n.checked_mul(100))
        .and_then(|n| n.checked_add(fractional.parse().ok()?))
        .ok_or(Error::InvalidInput("QR amount overflow"))
}

/// Wallet funding source eligible for a discount.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DiscountMethod {
    /// Funds held in the Mercado Pago account.
    AccountMoney,
    /// Registered credit card.
    CreditCard,
    /// Registered debit card.
    DebitCard,
    /// Registered prepaid card.
    PrepaidCard,
}

/// Replacement price when paying with one specific wallet method.
#[derive(Clone, Serialize)]
pub struct Discount {
    /// Eligible funding source.
    #[serde(rename = "type")]
    pub method: DiscountMethod,
    /// New price for the entire order.
    pub new_total_amount: Amount,
}

/// Provider-issued IDs for a partner integration.
#[derive(Clone, Serialize)]
pub struct Integration {
    /// Assigned marketplace platform.
    pub platform_id: Id,
    /// Developer identifier beginning with `dev_`.
    pub integrator_id: Id,
    /// Account behind the integration.
    pub sponsor: Sponsor,
}

/// Integrator account reference.
#[derive(Clone, Serialize, Deserialize)]
pub struct Sponsor {
    /// Integrator user ID.
    pub id: Id,
}

/// Single-payment QR request with an exact computed total.
///
/// The item list and total stay together throughout the request's lifetime.
/// Set any options before persisting the intent and its idempotency key.
#[derive(Clone, Serialize)]
pub struct CreateOrder {
    #[serde(rename = "type")]
    kind: &'static str,
    external_reference: String,
    config: Config,
    items: Vec<Item>,
    total_amount: Amount,
    transactions: PaymentRequest,
    /// Optional nonpersonal order description, up to 150 characters.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// Whole seconds from 30 seconds through 3,600 hours, default 15 minutes.
    #[serde(skip_serializing_if = "Option::is_none", serialize_with = "duration")]
    pub expiration_time: Option<Duration>,
    /// Fee for OAuth marketplace integrations only.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub marketplace_fee: Option<Amount>,
    /// Provider-assigned partner details.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub integration_data: Option<Integration>,
    /// At most one replacement price per wallet method.
    #[serde(skip_serializing_if = "Vec::is_empty", serialize_with = "discounts")]
    pub discounts: Vec<Discount>,
}

#[derive(Clone, Serialize)]
struct Config {
    qr: QrRequest,
}
#[derive(Clone, Serialize)]
struct QrRequest {
    external_pos_id: String,
    mode: Mode,
}
#[derive(Clone, Serialize)]
struct PaymentRequest {
    payments: [Charge; 1],
}
#[derive(Clone, Serialize)]
struct Charge {
    amount: Amount,
}

fn duration<S: Serializer>(time: &Option<Duration>, s: S) -> Result<S::Ok, S::Error> {
    match time {
        Some(d) if valid_duration(*d) => s.collect_str(&format_args!("PT{}S", d.as_secs())),
        _ => Err(serde::ser::Error::custom("invalid QR expiration")),
    }
}

fn valid_duration(d: Duration) -> bool {
    d.subsec_nanos() == 0 && (30..=3_600 * 3_600).contains(&d.as_secs())
}

fn discounts<S: Serializer>(methods: &[Discount], s: S) -> Result<S::Ok, S::Error> {
    #[derive(Serialize)]
    struct Discounts<'a> {
        payment_methods: &'a [Discount],
    }
    Discounts {
        payment_methods: methods,
    }
    .serialize(s)
}

impl CreateOrder {
    /// Build one ARS payment from one to ten items, using checked cent arithmetic.
    ///
    /// # Errors
    ///
    /// Rejects invalid external identifiers, malformed items, zero totals,
    /// unsupported monetary scales and overflow.
    pub fn new(
        external_reference: impl Into<String>,
        external_pos_id: impl Into<String>,
        mode: Mode,
        items: Vec<Item>,
    ) -> Result<Self, Error> {
        let external_reference = external_reference.into();
        let external_pos_id = external_pos_id.into();
        if !(1..=64).contains(&external_reference.len())
            || !external_reference
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
        {
            return Err(Error::InvalidInput("invalid QR external reference"));
        }
        if !external_id(&external_pos_id, 40) {
            return Err(Error::InvalidInput("invalid QR register external ID"));
        }
        if !(1..=10).contains(&items.len()) {
            return Err(Error::InvalidInput("expected one to ten QR items"));
        }
        let total = items.iter().try_fold(0_u128, |total, item| {
            total
                .checked_add(item.subtotal()?)
                .ok_or(Error::InvalidInput("QR total overflow"))
        })?;
        if total == 0 {
            return Err(Error::InvalidInput("zero QR order total"));
        }
        let total_amount: Amount = format!("{}.{:02}", total / 100, total % 100).parse()?;
        let payments = [Charge {
            amount: total_amount.clone(),
        }];
        Ok(Self {
            kind: "qr",
            external_reference,
            config: Config {
                qr: QrRequest {
                    external_pos_id,
                    mode,
                },
            },
            items,
            total_amount,
            transactions: PaymentRequest { payments },
            description: None,
            expiration_time: None,
            marketplace_fee: None,
            integration_data: None,
            discounts: Vec::new(),
        })
    }

    /// The undiscounted total also sent as the only payment amount.
    pub fn total_amount(&self) -> &Amount {
        &self.total_amount
    }

    /// Validate mutable fields before persisting a request for later submission.
    ///
    /// # Errors
    ///
    /// Returns an input error for invalid options or incompatible discounts.
    pub fn validate(&self) -> Result<(), Error> {
        if self
            .description
            .as_ref()
            .is_some_and(|s| s.chars().count() > 150)
            || self.expiration_time.is_some_and(|d| !valid_duration(d))
            || self
                .integration_data
                .as_ref()
                .is_some_and(|i| !i.integrator_id.as_str().starts_with("dev_"))
        {
            return Err(Error::InvalidInput("invalid QR order options"));
        }
        let total = cents(&self.total_amount)?;
        if let Some(fee) = &self.marketplace_fee
            && cents(fee)? > total
        {
            return Err(Error::InvalidInput("excessive QR marketplace fee"));
        }
        if self.discounts.len() > 4
            || !self.discounts.is_empty()
                && self.items.iter().any(|i| !i.external_categories.is_empty())
        {
            return Err(Error::InvalidInput("incompatible QR discounts"));
        }
        for (i, discount) in self.discounts.iter().enumerate() {
            if !(1..total).contains(&cents(&discount.new_total_amount)?)
                || self.discounts[..i]
                    .iter()
                    .any(|d| d.method == discount.method)
            {
                return Err(Error::InvalidInput("invalid QR discount"));
            }
        }
        Ok(())
    }
}

/// Explicit refund intent. An empty list cannot accidentally turn into a full refund.
#[derive(Clone)]
pub enum Refund {
    /// Refund the full remaining balance, with no request body.
    Full,
    /// Refund part of the original payment.
    Partial {
        /// Payment transaction identifier returned by the order.
        payment_id: Id,
        /// Positive exact refund amount, within the remaining balance.
        amount: Amount,
    },
}

receipt! {
    /// Order snapshot. Status values are retained verbatim for future compatibility.
    #[derive(Clone)]
    #[non_exhaustive]
    pub struct Order {
        /// Provider order ID.
        pub id: Id,
        /// Optional environment signal. Absence cannot establish test mode.
        #[serde(default, deserialize_with = "crate::models::present")]
        pub live_mode: Option<bool>,
        /// Order state. A processed order can also be partially refunded.
        pub status: String,
        /// Finer state, including `partially_refunded`.
        pub status_detail: Option<String>,
        /// Product discriminator when included.
        #[serde(rename = "type")]
        pub kind: Option<String>,
        /// Integrator-assigned order identifier.
        pub external_reference: Option<String>,
        /// Account that collects this payment.
        pub user_id: Option<Id>,
        /// Expected seller country, such as `ARG`.
        pub country_code: Option<String>,
        /// Expected order currency, such as `ARS`.
        pub currency: Option<Currency>,
        /// Product description when present.
        pub description: Option<String>,
        /// Processing strategy set by the provider.
        pub processing_mode: Option<String>,
        /// Partner identifiers including the originating application.
        pub integration_data: Option<OrderIntegration>,
        /// Marketplace fee returned for an OAuth integration.
        pub marketplace_fee: Option<Amount>,
        /// Line items where included.
        #[serde(default)]
        pub items: Vec<Item>,
        /// Prices offered for specific payment methods.
        pub discounts: Option<OrderDiscounts>,
        /// Original order amount.
        pub total_amount: Option<Amount>,
        /// Total paid, when supplied by retrieval.
        pub total_paid_amount: Option<Amount>,
        /// Server creation timestamp.
        pub created_date: Option<String>,
        /// Last state change timestamp.
        pub last_updated_date: Option<String>,
        /// Time until expiry as an ISO 8601 duration.
        pub expiration_time: Option<String>,
        /// Register assignment.
        pub config: Option<OrderConfig>,
        /// Payment and refund records provided in this response.
        #[serde(default)]
        pub transactions: Transactions,
        /// Dynamic code data for dynamic and hybrid orders.
        pub type_response: Option<QrPayload>,
    }
}

impl Order {
    /// Returns true if the order or any of its payments explicitly reports live mode.
    ///
    /// A false result includes responses without environment flags. It cannot
    /// confirm test mode. Verify the application, credentials and seller separately.
    #[must_use]
    pub fn reports_live_mode(&self) -> bool {
        self.live_mode == Some(true)
            || self
                .transactions
                .payments
                .iter()
                .any(|p| p.live_mode == Some(true))
    }

    /// Borrow the exact payload to encode into a QR image. Never log this data.
    pub fn qr_data(&self) -> Option<&str> {
        self.type_response.as_ref()?.qr_data.as_deref()
    }
}

receipt! {
    /// Provider and partner identifiers returned by the order.
    #[derive(Clone)]
    #[non_exhaustive]
    pub struct OrderIntegration {
        /// Application responsible for this order.
        pub application_id: Option<Id>,
        /// Platform that originated the request.
        pub platform_id: Option<Id>,
        /// Developer account.
        pub integrator_id: Option<Id>,
        /// Integrator user.
        pub sponsor: Option<Sponsor>,
    }
}

receipt! {
    /// Discounts offered to the buyer.
    #[derive(Clone)]
    #[non_exhaustive]
    pub struct OrderDiscounts {
        /// Prices by eligible method, including future provider method names.
        pub payment_methods: Vec<MethodPrice>,
    }
}

receipt! {
    /// Order price for one eligible payment source.
    #[derive(Clone)]
    #[non_exhaustive]
    pub struct MethodPrice {
        /// Funding method.
        #[serde(rename = "type")]
        pub kind: String,
        /// Total after discount.
        pub new_total_amount: Amount,
    }
}

receipt! {
    /// Register configuration returned with an order.
    #[derive(Clone)]
    #[non_exhaustive]
    pub struct OrderConfig {
        /// QR-specific register details.
        pub qr: OrderQr,
    }
}

receipt! {
    /// Register and mode associated with this order.
    #[derive(Clone)]
    #[non_exhaustive]
    pub struct OrderQr {
        /// Integrator-assigned register ID.
        pub external_pos_id: String,
        /// Provider's mode name.
        pub mode: Option<String>,
    }
}

receipt! {
    /// Sensitive dynamic code returned for one order.
    #[derive(Clone)]
    #[non_exhaustive]
    pub struct QrPayload {
        /// Encoded contents of the generated QR.
        pub qr_data: Option<String>,
    }
}

receipt! {
    /// Transactions present in this response. Refund responses can omit payments.
    #[derive(Clone, Default)]
    #[non_exhaustive]
    pub struct Transactions {
        /// Payment snapshots, if included.
        #[serde(default)]
        pub payments: Vec<Payment>,
        /// Refund snapshots, if included.
        #[serde(default)]
        pub refunds: Vec<RefundRecord>,
    }
}

receipt! {
    /// A QR payment transaction.
    #[derive(Clone)]
    #[non_exhaustive]
    pub struct Payment {
        /// Use this ID for a partial refund.
        pub id: Id,
        /// Check every reported mode, even if the order itself has no mode.
        #[serde(default, deserialize_with = "crate::models::present")]
        pub live_mode: Option<bool>,
        /// Payment state can differ from the order state.
        pub status: String,
        /// More precise processing reason.
        pub status_detail: Option<String>,
        /// Original amount.
        pub amount: Amount,
        /// Applied payment amount when provided.
        pub paid_amount: Option<Amount>,
        /// Amount the provider has already refunded.
        pub refunded_amount: Option<Amount>,
        /// Actual method chosen by the payer.
        pub payment_method: Option<PaymentMethod>,
        /// Applied discounts. The provider may return one object or a list.
        #[serde(default, deserialize_with = "applied_discounts")]
        pub discounts: Vec<AppliedDiscount>,
        /// Provider cross-reference where supplied.
        pub reference_id: Option<Id>,
    }
}

receipt! {
    /// Payment method details from authenticated retrieval.
    #[derive(Clone)]
    #[non_exhaustive]
    pub struct PaymentMethod {
        /// Funding method family.
        #[serde(rename = "type")]
        pub kind: Option<String>,
        /// Number of installments.
        pub installments: Option<u32>,
        /// Method or brand identifier.
        pub id: Option<Id>,
    }
}

receipt! {
    /// Discount applied to a particular transaction.
    #[derive(Clone)]
    #[non_exhaustive]
    pub struct AppliedDiscount {
        /// Associated method name.
        #[serde(rename = "type")]
        pub kind: String,
    }
}

fn applied_discounts<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<AppliedDiscount>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Applied {
        Single(AppliedDiscount),
        Multiple(Vec<AppliedDiscount>),
    }
    Ok(match Option::<Applied>::deserialize(d)? {
        Some(Applied::Single(entry)) => vec![entry],
        Some(Applied::Multiple(entries)) => entries,
        None => Vec::new(),
    })
}

receipt! {
    /// One refund, including its own independent status.
    #[derive(Clone)]
    #[non_exhaustive]
    pub struct RefundRecord {
        /// Refund ID.
        pub id: Id,
        /// Payment transaction being refunded.
        pub transaction_id: Id,
        /// Amount represented by this record.
        pub amount: Amount,
        /// Refund state. Reconcile pending results before further action.
        pub status: String,
        /// Optional refund cross-reference.
        pub reference_id: Option<Id>,
    }
}

crate::redact!(
    OrderIntegration,
    OrderDiscounts,
    MethodPrice,
    PaymentMethod,
    AppliedDiscount,
    Item,
    Discount,
    Integration,
    Sponsor,
    CreateOrder,
    Refund,
    Order,
    OrderConfig,
    OrderQr,
    QrPayload,
    Transactions,
    Payment,
    RefundRecord,
);

impl Qr<'_> {
    /// Create a QR order with the caller's persisted key.
    ///
    /// # Errors
    ///
    /// Returns validation, transport, provider or response errors.
    pub async fn create(&self, draft: &CreateOrder, key: &IdempotencyKey) -> Result<Order, Error> {
        draft.validate()?;
        self.0
            .send(
                Method::POST,
                &["v1", "orders"],
                None::<&()>,
                Some(draft),
                Some(key),
            )
            .await
    }

    /// Retrieve a recent order using the client's authenticated account.
    ///
    /// # Errors
    ///
    /// Returns transport, provider or response errors.
    pub async fn get(&self, order_id: &Id) -> Result<Order, Error> {
        self.0
            .send(
                Method::GET,
                &["v1", "orders", order_id.as_str()],
                None::<&()>,
                None::<&()>,
                None,
            )
            .await
    }

    /// Request cancellation while the order is still in `created` state.
    ///
    /// # Errors
    ///
    /// Returns transport, response or provider errors, including status conflicts.
    pub async fn cancel(&self, order_id: &Id, key: &IdempotencyKey) -> Result<Order, Error> {
        self.0
            .send(
                Method::POST,
                &["v1", "orders", order_id.as_str(), "cancel"],
                None::<&()>,
                None::<&()>,
                Some(key),
            )
            .await
    }

    /// Request a full or partial refund of a processed order.
    ///
    /// A successful response may still contain a refund in `processing`.
    /// Persist its ID and use [`Self::get`] on the original order to check the
    /// [`RefundRecord`] status, payment link and amount before settling it.
    /// An order marked `refunded` alone does not confirm the individual refund.
    ///
    /// # Errors
    ///
    /// Rejects invalid partial amounts and returns transport, provider or response errors.
    pub async fn refund(
        &self,
        order_id: &Id,
        refund: &Refund,
        key: &IdempotencyKey,
    ) -> Result<Order, Error> {
        #[derive(Serialize)]
        struct Entry<'a> {
            id: &'a Id,
            amount: &'a Amount,
        }
        #[derive(Serialize)]
        struct Request<'a> {
            transactions: [Entry<'a>; 1],
        }
        let body = match refund {
            Refund::Full => None,
            Refund::Partial { payment_id, amount } => {
                if cents(amount)? == 0 {
                    return Err(Error::InvalidInput("zero QR refund"));
                }
                Some(Request {
                    transactions: [Entry {
                        id: payment_id,
                        amount,
                    }],
                })
            }
        };
        self.0
            .send(
                Method::POST,
                &["v1", "orders", order_id.as_str(), "refund"],
                None::<&()>,
                body.as_ref(),
                Some(key),
            )
            .await
    }
}
