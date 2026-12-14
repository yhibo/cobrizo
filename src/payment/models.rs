//! Wire models for Payment. Sensitive fields are redacted in Debug.

crate::model! {
    Search {
        limit: u64,
        offset: u64,
        sort: String,
        criteria: String,
        external_reference: String,
        range: String,
        begin_date: String,
        end_date: String,
        status: String,
        payment_method_id: String,
    }
}

crate::model! {
    object PaymentSearch {
        paging: PaymentSearchPaging,
        results: Vec<PaymentSearchResult>,
    }
}

crate::model! {
    object PaymentResponse {
        required id: crate::Id;
        date_created: String,
        date_approved: String,
        date_last_updated: String,
        date_of_expiration: String,
        money_release_date: String,
        money_release_schema: String,
        money_release_status: String,
        operation_type: String,
        issuer_id: String,
        payment_method_id: String,
        payment_type_id: String,
        payment_method: PaymentMethod,
        status: String,
        status_detail: String,
        currency_id: crate::Currency,
        description: String,
        live_mode: bool,
        #[serde(default, deserialize_with = "crate::response_fields::empty_as_none")]
        sponsor_id: u64,
        authorization_code: String,
        integrator_id: String,
        taxes_amount: crate::NumberAmount,
        counter_currency: CounterCurrency,
        shipping_amount: crate::NumberAmount,
        build_version: String,
        pos_id: String,
        store_id: String,
        platform_id: String,
        corporation_id: String,
        payer: Payer,
        collector_id: u64,
        metadata: serde_json::Value,
        additional_info: AdditionalInfo,
        order: PaymentOrder,
        external_reference: String,
        transaction_amount: crate::NumberAmount,
        transaction_amount_refunded: crate::NumberAmount,
        coupon_amount: crate::NumberAmount,
        #[serde(default, deserialize_with = "crate::response_fields::empty_as_none")]
        differential_pricing_id: crate::Id,
        deduction_schema: String,
        installments: u64,
        transaction_details: TransactionDetails,
        fee_details: Vec<FeeDetails>,
        charges_details: Vec<ChargesDetails>,
        captured: bool,
        binary_mode: bool,
        call_for_authorize_id: String,
        statement_descriptor: String,
        card: Card,
        notification_url: String,
        refunds: Vec<RefundResponse>,
        processing_mode: String,
        merchant_account_id: String,
        merchant_number: String,
        point_of_interaction: PointOfInteraction,
        three_ds_info: ThreeDSInfo,
        callback_url: String,
        coupon_code: String,
        net_amount: crate::NumberAmount,
        payment_method_option_id: String,
        taxes: Vec<Tax>,
        internal_metadata: serde_json::Value,
        expanded: Expanded,
        forward_data: ForwardDataRequest,
        back_urls: BackUrls,
        amounts: AmountsResponse,
        device_identifier: String,
        device_id: String,
    }
}

crate::model! {
    strict Create {
        additional_info: CreateAdditionalInfo,
        application_fee: crate::NumberAmount,
        binary_mode: bool,
        callback_url: String,
        campaign_id: u64,
        #[serde(default, deserialize_with = "crate::models::present")]
        capture: bool,
        coupon_amount: crate::NumberAmount,
        coupon_code: String,
        date_of_expiration: String,
        description: String,
        differential_pricing_id: u64,
        external_reference: String,
        installments: u64,
        issuer_id: String,
        metadata: serde_json::Value,
        notification_url: String,
        payment_method_id: String,
        payment_method: CreatePaymentMethod,
        statement_descriptor: String,
        token: String,
        transaction_amount: crate::NumberAmount,
        three_d_secure_mode: String,
        payer: PayerRequest,
        forward_data: ForwardDataRequest,
        point_of_interaction: PointOfInteractionRequest,
        sponsor_id: u64,
        transaction_details: TransactionDetailsRequest,
        merchant_services: MerchantServicesRequest,
        order: OrderRequest,
        taxes: Vec<TaxRequest>,
        amounts: AmountsRequest,
        counter_currency: CounterCurrencyRequest,
        merchant_account_id: String,
        processing_mode: String,
        payment_method_option_id: String,
        net_amount: crate::NumberAmount,
        device_id: String,
        back_urls: Vec<String>,
    }
}

crate::patch! {
    Update {
        status: String,
        additional_info: CreateAdditionalInfo,
        application_fee: crate::NumberAmount,
        binary_mode: bool,
        callback_url: String,
        campaign_id: String,
        capture: bool,
        coupon_amount: crate::NumberAmount,
        coupon_code: String,
        date_of_expiration: String,
        description: String,
        differential_pricing_id: u64,
        external_reference: String,
        installments: u64,
        issuer_id: u64,
        metadata: serde_json::Value,
        notification_url: String,
        payment_method_id: String,
        payment_method: CreatePaymentMethod,
        statement_descriptor: String,
        token: String,
        transaction_amount: crate::NumberAmount,
        three_d_secure_mode: String,
        payer: PayerRequest,
        forward_data: ForwardDataRequest,
        point_of_interaction: PointOfInteractionRequest,
        sponsor_id: u64,
        transaction_details: TransactionDetailsRequest,
    }
}

crate::model! {
    object PaymentSearchPaging {
        total: u64,
        limit: u64,
        offset: u64,
    }
}

crate::model! {
    object PaymentSearchResult {
        id: crate::Id,
        date_created: String,
        date_approved: String,
        date_last_updated: String,
        date_of_expiration: String,
        money_release_date: String,
        operation_type: String,
        issuer_id: String,
        payment_method_id: String,
        payment_type_id: String,
        status: String,
        status_detail: String,
        currency_id: crate::Currency,
        description: String,
        live_mode: bool,
        #[serde(default, deserialize_with = "crate::response_fields::empty_as_none")]
        sponsor_id: crate::Id,
        authorization_code: String,
        money_release_schema: String,
        counter_currency: CounterCurrency,
        collector_id: crate::Id,
        payer: SearchPayer,
        metadata: serde_json::Value,
        additional_info: AdditionalInfo,
        external_reference: String,
        transaction_amount: crate::NumberAmount,
        transaction_amount_refunded: crate::NumberAmount,
        coupon_amount: crate::NumberAmount,
        #[serde(default, deserialize_with = "crate::response_fields::empty_as_none")]
        differential_pricing_id: crate::Id,
        deduction_schema: String,
        transaction_details: SearchTransactionDetails,
        captured: bool,
        binary_mode: bool,
        call_for_authorize_id: String,
        statement_descriptor: String,
        installments: u64,
        card: Card,
        notification_url: String,
        processing_mode: String,
        merchant_account_id: String,
        acquirer: String,
        merchant_number: String,
        forward_data: ForwardDataRequest,
        order: PaymentOrder,
        point_of_interaction: PointOfInteraction,
        payment_method: PaymentMethod,
        three_ds_info: ThreeDSInfo,
        back_urls: BackUrls,
        expanded: Expanded,
        fee_details: Vec<FeeDetails>,
        taxes: Vec<Tax>,
        refunds: Vec<RefundResponse>,
        amounts: AmountsResponse,
        integrator_id: String,
        platform_id: String,
        corporation_id: String,
        callback_url: String,
        coupon_code: String,
        payment_method_option_id: String,
        pos_id: String,
        store_id: String,
        money_release_status: String,
        taxes_amount: crate::NumberAmount,
        shipping_amount: crate::NumberAmount,
        net_amount: crate::NumberAmount,
        internal_metadata: serde_json::Value,
        device_identifier: String,
        device_id: String,
    }
}

crate::model! {
    PaymentMethod {
        id: crate::Id,
        #[serde(rename = "type")]
        kind: String,
        issuer_id: String,
        data: Data,
    }
}

crate::model! {
    Payer {
        #[serde(rename = "type")]
        kind: String,
        id: crate::Id,
        operator_id: serde_json::Value,
        email: String,
        identification: Identification,
        phone: Phone,
        first_name: String,
        last_name: String,
        entity_type: String,
        address: Address,
        authentication_type: String,
        is_prime_user: bool,
        is_first_purchase_online: bool,
        registration_date: String,
        last_purchase: String,
        last_purchase_date: String,
        date_created: String,
    }
}

crate::model! {
    AdditionalInfo {
        ip_address: String,
        items: Vec<Items>,
        payer: PayerAdditionalInfo,
        shipments: ShipmentsPayment,
    }
}

crate::model! {
    PaymentOrder {
        id: crate::Id,
        #[serde(rename = "type")]
        kind: String,
    }
}

crate::model! {
    TransactionDetails {
        payment_method_reference_id: String,
        acquirer_reference: String,
        net_received_amount: crate::NumberAmount,
        total_paid_amount: crate::NumberAmount,
        overpaid_amount: crate::NumberAmount,
        external_resource_url: String,
        installment_amount: crate::NumberAmount,
        financial_institution: String,
        payable_deferral_period: serde_json::Value,
        transaction_id: String,
        barcode: Barcode,
        digitable_line: String,
        verification_code: String,
        bank_transfer_id: crate::Id,
    }
}

crate::model! {
    FeeDetails {
        #[serde(rename = "type")]
        kind: String,
        amount: crate::NumberAmount,
        fee_payer: String,
    }
}

crate::model! {
    ChargesDetails {
        id: crate::Id,
        name: String,
        #[serde(rename = "type")]
        kind: String,
        accounts: Accounts,
        client_id: u64,
        date_created: String,
        last_updated: String,
        amounts: Amounts,
        metadata: serde_json::Value,
        reserve_id: serde_json::Value,
        refund_charges: Vec<serde_json::Value>,
    }
}

crate::model! {
    Card {
        id: crate::Id,
        first_six_digits: String,
        last_four_digits: String,
        bin: String,
        #[serde(default, deserialize_with = "masked_expiration")]
        expiration_month: u64,
        #[serde(default, deserialize_with = "masked_expiration")]
        expiration_year: u64,
        date_created: String,
        date_last_updated: String,
        cardholder: Cardholder,
    }
}

crate::model! {
    RefundResponse {
        id: crate::Id,
        payment_id: u64,
        amount: crate::NumberAmount,
        metadata: serde_json::Value,
        source: Source,
        date_created: String,
        unique_sequence_number: String,
        refund_mode: String,
        adjustment_amount: crate::NumberAmount,
        status: String,
        reason: String,
        amount_refunded_to_payer: crate::NumberAmount,
    }
}

crate::model! {
    PointOfInteraction {
        #[serde(rename = "type")]
        kind: String,
        sub_type: String,
        linked_to: String,
        application_data: ApplicationData,
        transaction_data: TransactionData,
        business_info: BusinessInfo,
    }
}

crate::model! {
    ThreeDSInfo {
        external_resource_url: String,
        creq: String,
    }
}

crate::model! {
    Tax {
        #[serde(rename = "type")]
        kind: String,
        value: crate::NumberAmount,
    }
}

crate::model! {
    object Expanded {
        gateway: Gateway,
    }
}

crate::model! {
    CreateAdditionalInfo {
        ip_address: String,
        items: Vec<Items>,
        payer: Payer,
        shipments: Shipments,
        barcode: BarcodeRequest,
    }
}

crate::model! {
    CreatePaymentMethod {
        data: PaymentMethodData,
        #[serde(rename = "type")]
        kind: String,
    }
}

crate::model! {
    PayerRequest {
        #[serde(rename = "type")]
        kind: String,
        id: crate::Id,
        email: String,
        identification: Identification,
        phone: Phone,
        first_name: String,
        last_name: String,
        entity_type: String,
        address: AddressRequest,
        authentication_type: String,
        is_prime_user: bool,
        is_first_purchase_online: bool,
        registration_date: String,
        last_purchase: String,
    }
}

crate::model! {
    ForwardDataRequest {
        sub_merchant: SubMerchant,
        network_transaction_data: NetworkTransactionData,
    }
}

crate::model! {
    PointOfInteractionRequest {
        #[serde(alias = "linkedTo")]
        linked_to: String,
        #[serde(rename = "type")]
        kind: String,
        sub_type: String,
        transaction_data: TransactionDataRequest,
    }
}

crate::model! {
    TransactionDetailsRequest {
        financial_institution: String,
    }
}

crate::model! {
    SearchPayer {
        id: crate::Id,
        email: String,
        identification: ClientsIdentification,
        #[serde(rename = "type")]
        kind: String,
        first_name: String,
        last_name: String,
        entity_type: String,
        authentication_type: String,
        is_prime_user: bool,
        is_first_purchase_online: bool,
        registration_date: String,
        last_purchase_date: String,
        date_created: String,
        phone: Phone,
        address: Address,
    }
}

crate::model! {
    SearchTransactionDetails {
        net_received_amount: crate::NumberAmount,
        total_paid_amount: crate::NumberAmount,
        overpaid_amount: crate::NumberAmount,
        external_resource_url: String,
        installment_amount: crate::NumberAmount,
        financial_institution: String,
        payment_method_reference_id: String,
        payable_deferral_period: String,
        acquirer_reference: String,
        transaction_id: String,
        barcode: Barcode,
        digitable_line: String,
        verification_code: String,
        bank_transfer_id: crate::Id,
    }
}

crate::model! {
    Data {
        routing_data: MerchantAccount,
        rules: Rules,
        reference_id: String,
        external_reference_id: String,
        external_resource_url: String,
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
        extension: String,
    }
}

crate::model! {
    Address {
        zip_code: String,
        street_name: String,
        street_number: String,
    }
}

crate::model! {
    Items {
        id: crate::Id,
        title: String,
        description: String,
        picture_url: String,
        category_id: String,
        #[serde(default, deserialize_with = "integer_or_text")]
        quantity: u64,
        currency_id: crate::Currency,
        unit_price: crate::NumberAmount,
        warranty: crate::Warranty,
        #[serde(rename = "type")]
        kind: String,
        category_descriptor: CategoryDescriptor,
        event_date: String,
        currency_identifier: String,
    }
}

crate::model! {
    PayerAdditionalInfo {
        first_name: String,
        last_name: String,
        phone: Phone,
        address: Address,
        registration_date: String,
        authentication_type: String,
        is_prime_user: bool,
        is_first_purchase_online: bool,
        last_purchase: String,
        identification: Identification,
    }
}

crate::model! {
    ShipmentsPayment {
        receiver_address: ShipmentsReceiverAddress,
    }
}

crate::model! {
    Barcode {
        content: String,
    }
}

crate::model! {
    Accounts {
        from: String,
        to: String,
    }
}

crate::model! {
    Amounts {
        original: crate::NumberAmount,
        refunded: crate::NumberAmount,
    }
}

crate::model! {
    Cardholder {
        name: String,
        identification: Identification,
    }
}

crate::model! {
    Source {
        id: crate::Id,
        name: String,
        #[serde(rename = "type")]
        kind: String,
    }
}

crate::model! {
    ApplicationData {
        version: String,
        name: String,
    }
}

crate::model! {
    TransactionData {
        qr_code: String,
        qr_code_base64: String,
        transaction_id: String,
        bank_transfer_id: u64,
        financial_institution: u64,
        bank_info: BankInfo,
        ticket_url: String,
        network_transaction_id: String,
        network_data: NetworkData,
        subscription_id: String,
        subscription_sequence: SubscriptionSequenceResponse,
        invoice_period: InvoicePeriodResponse,
        billing_date: String,
        first_transaction: bool,
        storage: String,
        transaction_initiator: String,
        reference: TransactionDataReference,
        payment_reference: PaymentReferenceRequest,
        first_time_use: bool,
    }
}

crate::model! {
    BusinessInfo {
        unit: String,
        sub_unit: String,
    }
}

crate::model! {
    object Gateway {
        reference: GatewayReference,
    }
}

crate::model! {
    Shipments {
        mode: String,
        local_pickup: bool,
        dimensions: String,
        default_shipping_method: u64,
        free_methods: Vec<FreeMethods>,
        cost: crate::NumberAmount,
        free_shipping: bool,
        receiver_address: ReceiverAddress,
        express_shipment: bool,
    }
}

crate::model! {
    PaymentMethodData {
        authentication: PaymentMethodDataAuthentication,
        rules: Rules,
    }
}

crate::model! {
    AddressRequest {
        zip_code: String,
        street_name: String,
        street_number: String,
        neighborhood: String,
        city: String,
        federal_unit: String,
    }
}

crate::model! {
    SubMerchant {
        sub_merchant_id: String,
        mcc: String,
        country: String,
        address_door_number: u64,
        zip: String,
        document_number: String,
        city: String,
        address_street: String,
        business_name: String,
        region_code_iso: String,
        region_code: String,
        document_type: String,
        phone: String,
        url: String,
        legal_name: String,
    }
}

crate::model! {
    NetworkTransactionData {
        network_transaction_id: String,
    }
}

crate::model! {
    TransactionDataRequest {
        first_time_use: bool,
        first_transaction: bool,
        subscription_sequence: SubscriptionSequenceRequest,
        subscription_id: String,
        invoice_period: InvoicePeriodRequest,
        payment_reference: PaymentReferenceRequest,
        reference: ReferenceRequest,
        billing_date: String,
        network_transaction_id: String,
        network_data: NetworkDataRequest,
        transaction_initiator: String,
        storage: String,
    }
}

crate::model! {
    ClientsIdentification {
        #[serde(rename = "type")]
        kind: String,
        number: String,
        identification: u64,
    }
}

crate::model! {
    MerchantAccount {
        merchant_account_id: String,
    }
}

crate::model! {
    Rules {
        discounts: Vec<Discount>,
        fine: Fee,
        interest: Fee,
    }
}

crate::model! {
    CategoryDescriptor {
        passenger: Passenger,
        route: Route,
        event_date: String,
        #[serde(rename = "type")]
        kind: String,
    }
}

crate::model! {
    ShipmentsReceiverAddress {
        zip_code: String,
        street_name: String,
        street_number: String,
        floor: String,
        apartment: String,
        city_name: String,
        state_name: String,
        address: Address,
        country_name: String,
        local_pic_url: String,
        express_shipment_id: String,
    }
}

crate::model! {
    BankInfo {
        payer: PayerBankInfo,
        collector: CollectorBankInfo,
        is_same_bank_account_owner: bool,
    }
}

crate::model! {
    object NetworkData {
        transaction_id: String,
        transaction_link_id: String,
    }
}

crate::model! {
    SubscriptionSequenceResponse {
        number: u64,
        total: u64,
    }
}

crate::model! {
    InvoicePeriodResponse {
        period: u64,
        #[serde(rename = "type")]
        kind: String,
    }
}

crate::model! {
    TransactionDataReference {
        id: crate::Id,
    }
}

crate::model! {
    object GatewayReference {
        /// Network ID for a subsequent charge in the same approved payment chain.
        /// Send as `point_of_interaction.transaction_data.network_data.transaction_id`.
        network_transaction_id: String,
        /// Optional Mastercard link ID. Send as `transaction_link_id` in that same request node.
        network_transaction_link_id: String,
        /// Compatibility with nested SDK representations. Kept separate from the flat fields.
        network_data: NetworkData,
    }
}

crate::model! {
    FreeMethods {
        id: u64,
    }
}

crate::model! {
    ReceiverAddress {
        zip_code: String,
        street_name: String,
        street_number: String,
        floor: String,
        apartment: String,
        city_name: String,
        state_name: String,
        country_name: String,
        local_pickup: bool,
        express_shipment: bool,
    }
}

crate::model! {
    PaymentMethodDataAuthentication {
        acs_trans_id: String,
        authentication_status: String,
        cryptogram: String,
        ds_trans_id: String,
        eci: String,
        three_ds_server_trans_id: String,
        three_ds_version: String,
        #[serde(rename = "type")]
        kind: String,
    }
}

crate::model! {
    SubscriptionSequenceRequest {
        number: u64,
        total: u64,
    }
}

crate::model! {
    InvoicePeriodRequest {
        period: u64,
        #[serde(rename = "type")]
        kind: String,
    }
}

crate::model! {
    PaymentReferenceRequest {
        id: crate::Id,
    }
}

crate::model! {
    ReferenceRequest {
        id: crate::Id,
    }
}

crate::model! {
    NetworkDataRequest {
        transaction_id: String,
        transaction_link_id: String,
    }
}

crate::model! {
    Discount {
        #[serde(rename = "type")]
        kind: String,
        value: crate::NumberAmount,
        limit_date: String,
    }
}

crate::model! {
    Fee {
        #[serde(rename = "type")]
        kind: String,
        value: crate::NumberAmount,
    }
}

crate::model! {
    Passenger {
        first_name: String,
        last_name: String,
        identification: ClientsIdentification,
        identification_type: String,
        identification_number: String,
    }
}

crate::model! {
    Route {
        departure: String,
        destination: String,
        departure_date_time: String,
        arrival_date_time: String,
        origin_id: String,
        destination_id: String,
        company: String,
        departure_data_time: String,
    }
}

crate::model! {
    PayerBankInfo {
        email: String,
        account_id: u64,
        long_name: String,
    }
}

crate::model! {
    CollectorBankInfo {
        account_id: u64,
        long_name: String,
    }
}

crate::model! {
    AmountsRequest {
        collector: UserAmountsRequest,
        payer: UserAmountsRequest,
    }
}

crate::model! {
    AmountsResponse {
        collector: CollectorAmountResponse,
        payer: PayerAmountResponse,
    }
}

crate::model! {
    BackUrls {
        success: String,
        pending: String,
        failure: String,
    }
}

crate::model! {
    BarcodeRequest {
        #[serde(rename = "type")]
        kind: String,
        content: String,
        width: crate::NumberAmount,
        height: crate::NumberAmount,
    }
}

crate::model! {
    CollectorAmountResponse {
        currency_id: crate::Currency,
        transaction: crate::NumberAmount,
        net_received: crate::NumberAmount,
    }
}

crate::model! {
    Conversion {
        currency_id: crate::Currency,
        rate: crate::NumberAmount,
        amount: crate::NumberAmount,
        amount_refunded: crate::NumberAmount,
    }
}

crate::model! {
    CounterCurrencyRequest {
        currency_id: crate::Currency,
    }
}

crate::model! {
    MerchantServicesRequest {
        fraud_scoring: bool,
        fraud_manual_review: bool,
    }
}

crate::model! {
    OrderRequest {
        #[serde(rename = "type")]
        kind: String,
        id: u64,
    }
}

crate::model! {
    PayerAmountResponse {
        currency_id: crate::Currency,
        transaction: crate::NumberAmount,
        total_paid: crate::NumberAmount,
    }
}

crate::model! {
    TaxRequest {
        #[serde(rename = "type")]
        kind: String,
        value: crate::NumberAmount,
        percentage: bool,
    }
}

crate::model! {
    UserAmountsRequest {
        currency_id: crate::Currency,
        transaction: crate::NumberAmount,
    }
}

/// Conversion details, or the currency code used by older responses.
#[derive(Clone, serde::Serialize)]
#[serde(untagged)]
pub enum CounterCurrency {
    /// Conversion amounts and exchange rate reported by the payment.
    Details(Conversion),
    /// A standalone code when there are no conversion details.
    Code(String),
}
crate::redact!(CounterCurrency);

impl<'de> serde::Deserialize<'de> for CounterCurrency {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        // Preserve the decimal lexemes before choosing the response shape.
        let token = Box::<serde_json::value::RawValue>::deserialize(d)?;
        let raw = token.get();
        if raw.starts_with('"') {
            serde_json::from_str(raw).map(Self::Code)
        } else {
            serde_json::from_str(raw).map(Self::Details)
        }
        .map_err(|_| serde::de::Error::custom("invalid counter currency"))
    }
}

fn masked_expiration<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<u64>, D::Error> {
    use serde::Deserialize;
    // The processor can deliberately mask the date. Do not expose those
    // strings as dates or fail an otherwise successful payment.
    let token = Option::<Box<serde_json::value::RawValue>>::deserialize(d)?;
    Ok(token.and_then(|raw| raw.get().parse().ok()))
}

fn integer_or_text<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<u64>, D::Error> {
    use serde::Deserialize;
    Option::<crate::Id>::deserialize(d)?
        .map(|value| {
            value
                .as_str()
                .parse()
                .map_err(|_| serde::de::Error::custom("invalid item quantity"))
        })
        .transpose()
}
