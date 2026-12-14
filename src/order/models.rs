//! Wire models for Order. Sensitive fields are redacted in Debug.

crate::model! {
    strict Create {
        #[serde(rename = "type")]
        kind: String,
        external_reference: String,
        transactions: TransactionsRequest,
        payer: PayerRequest,
        total_amount: crate::Amount,
        #[serde(default, deserialize_with = "crate::models::present")]
        capture_mode: String,
        #[serde(default, deserialize_with = "crate::models::present")]
        processing_mode: String,
        description: String,
        marketplace: String,
        marketplace_fee: crate::Amount,
        items: Vec<Item>,
        config: CreateOrderConfig,
        checkout_available_at: String,
        expiration_time: String,
        currency: crate::Currency,
        additional_info: AdditionalInfo,
        shipment: ShipmentRequest,
        integration_data: IntegrationDataRequest,
        splits: Vec<OrderSplitRequest>,
        taxes: Vec<OrderTaxRequest>,
        discounts: OrderDiscountsRequest,
    }
}

crate::model! {
    object OrderResponse {
        required id: crate::Id;
        /// A defensive signal when supplied. Absence gives no environment guarantee.
        #[serde(default, deserialize_with = "crate::models::present")]
        live_mode: bool,
        #[serde(rename = "type")]
        kind: String,
        external_reference: String,
        country_code: String,
        status: String,
        status_detail: String,
        user_id: crate::Id,
        client_token: String,
        capture_mode: String,
        integration_data: IntegrationDataResponse,
        payer: PayerResponse,
        transactions: TransactionsResponse,
        total_amount: crate::Amount,
        total_paid_amount: crate::Amount,
        processing_mode: String,
        description: String,
        marketplace: String,
        marketplace_fee: crate::Amount,
        items: Vec<Item>,
        config: Config,
        checkout_available_at: String,
        checkout_url: String,
        created_date: String,
        last_updated_date: String,
        expiration_time: String,
        currency: crate::Currency,
        taxes: Vec<TaxResponse>,
        discounts: DiscountsResponse,
        type_response: TypeResponse,
        shipment: OrderShipmentResponse,
        splits: Vec<OrderSplitResponse>,
    }
}

crate::model! {
    Events {
        required status: String;
        status_detail: String,
        payment_method_id: String,
        payment_method_type: String,
        installments: u64,
    }
}

crate::model! {
    object Refund {
        transactions: Vec<TransactionRefundRequest>,
        splits: Vec<SplitRefund>,
    }
}

crate::model! {
    Search {
        begin_date: String,
        end_date: String,
        external_reference: String,
        #[serde(rename = "type")]
        kind: String,
        status: String,
        status_detail: String,
        payment_method_id: String,
        payment_method_type: String,
        page: u64,
        page_size: u64,
        offset: u64,
        limit: u64,
        sort_by: String,
        sort_order: String,
    }
}

crate::model! {
    object OrderSearchResponse {
        data: Vec<OrderResponse>,
        paging: PagingResponse,
    }
}

crate::model! {
    CreateTransaction {
        cash_outs: Vec<CashOutRequest>,
        payments: Vec<UpdateTransaction>,
    }
}

/// Full Go response, retaining the compatibility name for the transaction endpoint.
pub type TransactionsApiResponse = TransactionsResponse;

crate::model! {
    UpdateTransaction {
        expiration_time: String,
        date_of_expiration: String,
        automatic_payments: AutomaticPayments,
        stored_credential: StoredCredential,
        subscription_data: SubscriptionData,
        amount: crate::Amount,
        payment_method: PaymentMethodRequest,
    }
}

/// Full Go response, retaining the compatibility name for the transaction endpoint.
pub type PaymentApiResponse = PaymentResponse;

crate::model! {
    TransactionsRequest {
        payments: Vec<PaymentRequest>,
        cash_outs: Vec<CashOutRequest>,
    }
}

crate::model! {
    PayerRequest {
        customer_id: String,
        email: String,
        first_name: String,
        last_name: String,
        entity_type: String,
        identification: Identification,
        phone: Phone,
        address: Address,
    }
}

crate::model! {
    object Item {
        id: crate::Id,
        currency_id: crate::Currency,
        title: String,
        unit_price: crate::Amount,
        quantity: u64,
        external_code: String,
        category_id: String,
        #[serde(rename = "type")]
        kind: String,
        description: String,
        picture_url: String,
        warranty: crate::Warranty,
        event_date: String,
        unit_measure: String,
        external_categories: Vec<ExternalCategoryResponse>,
    }
}

crate::model! {
    CreateOrderConfig {
        notification_url: String,
        statement_descriptor: String,
        default_payment_due_date: String,
        location: CreateOrderConfigLocation,
        point: CreateOrderConfigPoint,
        qr: QrConfigRequest,
        split_rules: SplitRules,
        online: OnlineConfigRequest,
        payment_method: PaymentMethodConfigRequest,
    }
}

crate::model! {
    ShipmentRequest {
        mode: String,
        local_pickup: bool,
        cost: crate::Amount,
        free_shipping: bool,
        free_methods: Vec<ShippingFreeMethod>,
        address: ShipmentAddressRequest,
        receiver_address: ShipmentAddressRequest,
        width: serde_json::Number,
        height: serde_json::Number,
        express_shipment: bool,
        pick_up_on_seller: bool,
    }
}

crate::model! {
    IntegrationDataRequest {
        integrator_id: String,
        platform_id: String,
        corporation_id: String,
        sponsor: SponsorRequest,
    }
}

crate::model! {
    OrderSplitRequest {
        receiver_id: String,
        receiver_type: String,
        amount: crate::Amount,
        description: String,
    }
}

crate::model! {
    OrderTaxRequest {
        payer_condition: String,
        #[serde(rename = "type")]
        kind: String,
        value: crate::Amount,
    }
}

crate::model! {
    OrderDiscountsRequest {
        payment_methods: Vec<OrderDiscountsRequestPaymentMethods>,
    }
}

crate::model! {
    object IntegrationDataResponse {
        corporation_id: String,
        application_id: crate::Id,
        integrator_id: String,
        platform_id: String,
        sponsor: SponsorResponse,
    }
}

crate::model! {
    PayerResponse {
        customer_id: String,
        entity_type: String,
        email: String,
        first_name: String,
        last_name: String,
        phone: Phone,
        identification: Identification,
        address: Address,
    }
}

crate::model! {
    object TransactionsResponse {
        payments: Vec<PaymentResponse>,
        cash_outs: Vec<CashOutResponse>,
        refunds: Vec<RefundResponse>,
        chargebacks: Vec<ChargebackResponse>,
    }
}

crate::model! {
    object Config {
        statement_descriptor: String,
        default_payment_due_date: String,
        location: CreateOrderConfigLocation,
        payment_method: PaymentMethodConfig,
        online: OnlineConfig,
        point: PointConfigResponse,
        qr: QrConfigResponse,
        split_rules: SplitRules,
    }
}

crate::model! {
    TaxResponse {
        payer_condition: String,
        #[serde(rename = "type")]
        kind: String,
        value: crate::Amount,
    }
}

crate::model! {
    object DiscountsResponse {
        payment_methods: Vec<DiscountPaymentMethodResponse>,
    }
}

crate::model! {
    object TypeResponse {
        qr_data: String,
    }
}

crate::model! {
    object OrderShipmentResponse {
        mode: String,
        local_pickup: bool,
        cost: crate::Amount,
        free_shipping: bool,
        free_methods: Vec<OrderShipmentResponseFreeMethods>,
        address: OrderShipmentAddressResponse,
        receiver_address: OrderShipmentAddressResponse,
        width: serde_json::Number,
        height: serde_json::Number,
        express_shipment: bool,
        pick_up_on_seller: bool,
    }
}

crate::model! {
    OrderSplitResponse {
        receiver_id: String,
        receiver_type: String,
        amount: crate::Amount,
        description: String,
    }
}

crate::model! {
    object TransactionRefundRequest {
        id: crate::Id,
        amount: crate::Amount,
    }
}

crate::model! {
    object PagingResponse {
        total: String,
        total_pages: String,
        offset: String,
        limit: String,
    }
}

crate::model! {
    object PaymentResponse {
        id: crate::Id,
        /// Check every reported mode, even if the order itself has no mode.
        #[serde(default, deserialize_with = "crate::models::present")]
        live_mode: bool,
        reference_id: String,
        status: String,
        status_detail: String,
        attempt_number: u64,
        attempts: Vec<Attempt>,
        amount: crate::Amount,
        paid_amount: crate::Amount,
        confirmed_amount: crate::Amount,
        authorization_code: String,
        installment_amount: crate::Amount,
        tip_amount: crate::Amount,
        taxes_amount: crate::Amount,
        card: PaymentCardResponse,
        refunded_amount: crate::Amount,
        provider: String,
        payment_method: PaymentMethodResponse,
        automatic_payments: AutomaticPayments,
        stored_credential: StoredCredential,
        subscription_data: SubscriptionData,
        date_of_expiration: String,
        expiration_time: String,
        #[serde(default, deserialize_with = "discounts")]
        discounts: Vec<DiscountResponse>,
    }
}

crate::model! {
    PaymentMethodRequest {
        id: crate::Id,
        #[serde(rename = "type")]
        kind: String,
        token: String,
        installments: u64,
        statement_descriptor: String,
        financial_institution: String,
    }
}

crate::model! {
    object PaymentMethodResponse {
        id: crate::Id,
        card_id: String,
        #[serde(rename = "type")]
        kind: String,
        token: String,
        #[serde(default, deserialize_with = "selected_installments")]
        installments: u64,
        statement_descriptor: String,
        ticket_url: String,
        barcode_content: String,
        reference: String,
        reference_id: String,
        verification_code: String,
        financial_institution: String,
        installment_amount: crate::Amount,
        qr_code: String,
        qr_code_base64: String,
        digitable_line: String,
        e2e_id: String,
        redirect_url: String,
        transaction_security: TransactionSecurityResponse,
    }
}

// The Point GET schema specifies an integer, but its response example quotes the count.
// https://www.mercadopago.com.ar/developers/es/reference/in-person-payments/point/orders/get-order/get
fn selected_installments<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<u64>, D::Error> {
    let Some(count) = crate::response_fields::integer_or_text(d)? else {
        return Ok(None);
    };
    if !count.bytes().all(|b| b.is_ascii_digit()) {
        return Err(serde::de::Error::custom("invalid installment count"));
    }
    count.parse().map(Some).map_err(serde::de::Error::custom)
}

crate::model! {
    PaymentRequest {
        amount: crate::Amount,
        payment_method: CreatePaymentMethodRequest,
        automatic_payments: AutomaticPayments,
        stored_credential: StoredCredential,
        subscription_data: SubscriptionData,
        expiration_time: String,
        date_of_expiration: String,
    }
}

crate::model! {
    CashOutRequest {
        amount: crate::Amount,
        additional_info: CashOutAdditionalInfo,
    }
}

crate::model! {
    Identification {
        #[serde(rename = "type")]
        kind: String,
        number: String,
    }
}

crate::model! {
    Phone {
        area_code: String,
        number: String,
    }
}

crate::model! {
    Address {
        street_name: String,
        street_number: String,
        zip_code: String,
        neighborhood: String,
        state: String,
        city: String,
        complement: String,
        country: String,
    }
}

crate::model! {
    ExternalCategoryResponse {
        id: crate::Id,
    }
}

crate::model! {
    CreateOrderConfigLocation {
        state_id: String,
    }
}

crate::model! {
    CreateOrderConfigPoint {
        terminal_id: String,
        screen_time: String,
        print_on_terminal: String,
        ticket_number: String,
    }
}

crate::model! {
    QrConfigRequest {
        external_pos_id: String,
        mode: String,
    }
}

crate::model! {
    SplitRules {
        amount_type: String,
    }
}

crate::model! {
    OnlineConfigRequest {
        auto_return_url: String,
        differential_pricing: DifferentialPricingRequest,
        callback_url: String,
        available_from: String,
        allowed_user_type: String,
        success_url: String,
        failure_url: String,
        pending_url: String,
        auto_return: String,
        tracks: Vec<Track>,
        retries: RetriesConfig,
        transaction_security: TransactionSecurity,
    }
}

crate::model! {
    PaymentMethodConfigRequest {
        default_id: String,
        default_type: String,
        default_installments: u64,
        installments_cost: String,
        max_installments: u64,
        not_allowed_ids: Vec<String>,
        not_allowed_types: Vec<String>,
        installments: InstallmentsConfig,
    }
}

crate::model! {
    ShippingFreeMethod {
        id: u64,
    }
}

crate::model! {
    ShipmentAddressRequest {
        zip_code: String,
        street_name: String,
        street_number: String,
        floor: String,
        apartment: String,
        neighborhood: String,
        city: String,
        city_name: String,
        state: String,
        state_name: String,
        complement: String,
        country: String,
    }
}

crate::model! {
    SponsorRequest {
        id: crate::Id,
    }
}

crate::model! {
    OrderDiscountsRequestPaymentMethods {
        #[serde(rename = "type")]
        kind: String,
        new_total_amount: crate::Amount,
    }
}

crate::model! {
    SponsorResponse {
        id: crate::Id,
    }
}

crate::model! {
    object CashOutResponse {
        reference_id: String,
        id: crate::Id,
        amount: crate::Amount,
        status: String,
        status_detail: String,
        additional_info: CashOutAdditionalInfo,
    }
}

crate::model! {
    object RefundResponse {
        id: crate::Id,
        transaction_id: String,
        reference_id: String,
        amount: crate::Amount,
        status: String,
        items: Vec<RefundItem>,
        e2e_id: String,
    }
}

crate::model! {
    object ChargebackResponse {
        id: crate::Id,
        transaction_id: String,
        case_id: String,
        status: String,
        references: Vec<String>,
    }
}

crate::model! {
    PaymentMethodConfig {
        not_allowed_ids: Vec<String>,
        not_allowed_types: Vec<String>,
        default_id: String,
        max_installments: u64,
        default_installments: u64,
        default_type: String,
        installments_cost: String,
        installments: InstallmentsResponse,
        min_installments: u64,
    }
}

crate::model! {
    OnlineConfig {
        callback_url: String,
        success_url: String,
        pending_url: String,
        failure_url: String,
        auto_return_url: String,
        auto_return: String,
        available_from: String,
        allowed_user_type: String,
        retries: RetriesConfig,
        tracks: Vec<Track>,
        differential_pricing: DifferentialPricing,
        transaction_security: TransactionSecurity,
    }
}

crate::model! {
    PointConfigResponse {
        ticket_number: String,
        terminal_id: String,
        print_on_terminal: String,
        screen_time: String,
    }
}

crate::model! {
    object QrConfigResponse {
        external_pos_id: String,
        mode: String,
    }
}

crate::model! {
    object DiscountPaymentMethodResponse {
        #[serde(rename = "type")]
        kind: String,
        new_total_amount: crate::Amount,
    }
}

crate::model! {
    OrderShipmentResponseFreeMethods {
        id: u64,
    }
}

crate::model! {
    OrderShipmentAddressResponse {
        street_name: String,
        street_number: String,
        zip_code: String,
        neighborhood: String,
        state: String,
        city: String,
        complement: String,
        country: String,
        floor: String,
        apartment: String,
        city_name: String,
        state_name: String,
    }
}

crate::model! {
    Attempt {
        id: crate::Id,
        status: String,
        status_detail: String,
        payment_method: PaymentMethodResponse,
    }
}

crate::model! {
    PaymentCardResponse {
        id: crate::Id,
        first_digits: String,
        last_digits: String,
        first_six_digits: String,
        last_four_digits: String,
        expiration_month: u64,
        expiration_year: u64,
        cardholder: PaymentCardResponseCardholder,
    }
}

crate::model! {
    AutomaticPayments {
        payment_profile_id: String,
        retries: u64,
        schedule_date: String,
        due_date: String,
        subscription: AutomaticPaymentsSubscription,
    }
}

crate::model! {
    StoredCredential {
        payment_initiator: String,
        reason: String,
        store_payment_method: bool,
        first_payment: bool,
        previous_transaction_reference: String,
    }
}

crate::model! {
    SubscriptionData {
        subscription_sequence: SubscriptionSequence,
        invoice_id: String,
        invoice_period: InvoicePeriod,
        billing_date: String,
    }
}

crate::model! {
    object DiscountResponse {
        #[serde(rename = "type")]
        kind: String,
    }
}

crate::model! {
    TransactionSecurityResponse {
        id: crate::Id,
        validation: String,
        liability_shift: String,
        url: String,
        #[serde(rename = "type")]
        kind: String,
        status: String,
    }
}

crate::model! {
    CreatePaymentMethodRequest {
        id: crate::Id,
        #[serde(rename = "type")]
        kind: String,
        token: String,
        installments: u64,
        statement_descriptor: String,
        transaction_security: TransactionSecurity,
        financial_institution: String,
    }
}

crate::model! {
    CashOutAdditionalInfo {
        source: String,
        agency_type: String,
        bank_service_code: String,
        external_cashier_id: serde_json::Number,
        fixed_amount: bool,
    }
}

crate::model! {
    Track {
        #[serde(rename = "type")]
        kind: String,
        values: std::collections::BTreeMap<String, String>,
    }
}

crate::model! {
    RetriesConfig {
        allowed: bool,
    }
}

crate::model! {
    TransactionSecurity {
        validation: String,
        liability_shift: String,
    }
}

crate::model! {
    InstallmentsConfig {
        available: InstallmentsAvailableResponse,
        interest_free: InstallmentsInterestFreeConfig,
    }
}

crate::model! {
    InstallmentsResponse {
        interest_free: InstallmentsInterestFreeResponse,
        available: InstallmentsAvailableResponse,
    }
}

crate::model! {
    DifferentialPricing {
        id: crate::Id,
    }
}

crate::model! {
    PaymentCardResponseCardholder {
        name: String,
        identification: Identification,
    }
}

crate::model! {
    AutomaticPaymentsSubscription {
        id: crate::Id,
        sequence: SubscriptionSequence,
        invoice: AutomaticPaymentsInvoice,
    }
}

crate::model! {
    SubscriptionSequence {
        number: u64,
        total: u64,
    }
}

crate::model! {
    InvoicePeriod {
        #[serde(rename = "type")]
        kind: String,
        period: u64,
    }
}

crate::model! {
    TrackValues {
        conversion_id: String,
        conversion_label: String,
        pixel_id: String,
    }
}

crate::model! {
    InstallmentsInterestFreeConfig {
        #[serde(rename = "type")]
        kind: String,
        values: Vec<u64>,
    }
}

crate::model! {
    InstallmentsInterestFreeResponse {
        #[serde(rename = "type")]
        kind: String,
        values: Vec<u64>,
    }
}

crate::model! {
    InstallmentsAvailableResponse {
        #[serde(rename = "type")]
        kind: String,
    }
}

crate::model! {
    AutomaticPaymentsInvoice {
        id: crate::Id,
        billing_date: String,
        period: AutomaticPaymentsPeriod,
    }
}

crate::model! {
    AutomaticPaymentsPeriod {
        interval: u64,
        #[serde(rename = "type")]
        kind: String,
    }
}

/// Split recipient for an order refund. Exactly one recipient kind is allowed.
#[derive(serde::Serialize, Clone)]
#[serde(untagged)]
pub enum SplitRefund {
    /// Recipient identified by receiver ID.
    Receiver {
        /// Receiver identifier.
        receiver_id: String,
        /// Required for a partial split refund.
        #[serde(skip_serializing_if = "Option::is_none")]
        amount: Option<crate::Amount>,
    },
    /// Recipient identified by user ID.
    User {
        /// User identifier.
        user_id: u64,
        /// Required for a partial split refund.
        #[serde(skip_serializing_if = "Option::is_none")]
        amount: Option<crate::Amount>,
    },
}
crate::redact!(SplitRefund);

impl<'de> serde::Deserialize<'de> for SplitRefund {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Target {
            receiver_id: Option<String>,
            user_id: Option<u64>,
            amount: Option<crate::Amount>,
        }
        crate::models::object_decoder! {
            #[serde(deny_unknown_fields)]
            Target {
                receiver_id: Option<String>,
                user_id: Option<u64>,
                amount: Option<crate::Amount>,
            }
        }
        let Target {
            receiver_id,
            user_id,
            amount,
        } = Target::deserialize(d)?;
        match (receiver_id, user_id) {
            (Some(receiver_id), None) => Ok(Self::Receiver {
                receiver_id,
                amount,
            }),
            (None, Some(user_id)) => Ok(Self::User { user_id, amount }),
            _ => Err(serde::de::Error::custom("expected exactly one recipient")),
        }
    }
}

fn discounts<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> Result<Option<Vec<DiscountResponse>>, D::Error> {
    use serde::Deserialize;
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Applied {
        One(DiscountResponse),
        Many(Vec<DiscountResponse>),
    }
    Ok(Option::<Applied>::deserialize(d)?.map(|v| match v {
        Applied::One(x) => vec![x],
        Applied::Many(xs) => xs,
    }))
}

crate::model! {
    AdditionalInfo {
        payer: AdditionalPayer,
        sub_merchant: SubMerchant,
        #[serde(rename = "payer.authentication_type")]
        payer_authentication_type: String,
        #[serde(rename = "payer.registration_date")]
        payer_registration_date: String,
        #[serde(rename = "payer.is_prime_user")]
        payer_is_prime_user: bool,
        #[serde(rename = "payer.is_first_purchase_online")]
        payer_is_first_purchase_online: bool,
        #[serde(rename = "payer.last_purchase")]
        payer_last_purchase: String,
        #[serde(rename = "payer.ip_address")]
        payer_ip_address: String,
        #[serde(rename = "shipment.express")]
        shipment_express: bool,
        #[serde(rename = "shipment.local_pickup")]
        shipment_local_pickup: bool,
        #[serde(rename = "platform.shipment.delivery_promise")]
        platform_shipment_delivery_promise: String,
        #[serde(rename = "platform.shipment.drop_shipping")]
        platform_shipment_drop_shipping: String,
        #[serde(rename = "platform.shipment.safety")]
        platform_shipment_safety: String,
        #[serde(rename = "platform.shipment.tracking.code")]
        platform_shipment_tracking_code: String,
        #[serde(rename = "platform.shipment.tracking.status")]
        platform_shipment_tracking_status: String,
        #[serde(rename = "platform.shipment.withdrawn")]
        platform_shipment_withdrawn: bool,
        #[serde(rename = "platform.seller.id")]
        platform_seller_id: String,
        #[serde(rename = "platform.seller.name")]
        platform_seller_name: String,
        #[serde(rename = "platform.seller.email")]
        platform_seller_email: String,
        #[serde(rename = "platform.seller.status")]
        platform_seller_status: String,
        #[serde(rename = "platform.seller.referral_url")]
        platform_seller_referral_url: String,
        #[serde(rename = "platform.seller.registration_date")]
        platform_seller_registration_date: String,
        #[serde(rename = "platform.seller.hired_plan")]
        platform_seller_hired_plan: String,
        #[serde(rename = "platform.seller.business_type")]
        platform_seller_business_type: String,
        #[serde(rename = "platform.seller.address.zip_code")]
        platform_seller_address_zip_code: String,
        #[serde(rename = "platform.seller.address.street_name")]
        platform_seller_address_street_name: String,
        #[serde(rename = "platform.seller.address.street_number")]
        platform_seller_address_street_number: String,
        #[serde(rename = "platform.seller.address.city")]
        platform_seller_address_city: String,
        #[serde(rename = "platform.seller.address.state")]
        platform_seller_address_state: String,
        #[serde(rename = "platform.seller.address.complement")]
        platform_seller_address_complement: String,
        #[serde(rename = "platform.seller.address.country")]
        platform_seller_address_country: String,
        #[serde(rename = "platform.seller.identification.type")]
        platform_seller_identification_type: String,
        #[serde(rename = "platform.seller.identification.number")]
        platform_seller_identification_number: String,
        #[serde(rename = "platform.seller.phone.area_code")]
        platform_seller_phone_area_code: String,
        #[serde(rename = "platform.seller.phone.number")]
        platform_seller_phone_number: String,
        #[serde(rename = "platform.authentication")]
        platform_authentication: String,
        #[serde(rename = "travel.passengers")]
        travel_passengers: Vec<TravelPassenger>,
        #[serde(rename = "travel.routes")]
        travel_routes: Vec<TravelRoute>,
    }
}

crate::model! {
    AdditionalPayer {
        authentication_type: String,
        ip_address: String,
    }
}

crate::model! {
    SubMerchant {
        id: String,
        mcc: String,
        country: String,
        address_door_number: i64,
        zip: String,
        document_number: String,
        city: String,
        address_street: String,
        legal_name: String,
        region_code_iso: String,
        region_code: String,
        document_type: String,
        phone: String,
        url: String,
    }
}

crate::model! {
    TravelRoute {
        departure: String,
        destination: String,
        departure_date_time: String,
        arrival_date_time: String,
        company: String,
        item_references: Vec<String>,
    }
}

crate::model! {
    TravelPassenger {
        first_name: String,
        last_name: String,
        identification: Identification,
        identification_type: String,
        identification_number: String,
        item_references: Vec<String>,
    }
}

crate::model! {
    DifferentialPricingRequest {
        id: i64,
    }
}

crate::model! {
    object RefundItem {
        id: crate::Id,
        e2e_id: String,
        amount: crate::Amount,
    }
}
