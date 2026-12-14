//! Wire models for Preference. Sensitive fields are redacted in Debug.

use crate::response_fields::{empty_as_none, integer_or_text, object, objects, shared_model};

crate::model! {
    object PreferenceResponse {
        required id: crate::Id;
        /// Environment signal when supplied. Absence cannot confirm test mode.
        #[serde(default, deserialize_with = "crate::models::present")]
        live_mode: bool,
        total_amount: crate::NumberAmount,
        additional_info: String,
        auto_return: String,
        back_urls: BackUrls,
        binary_mode: bool,
        #[serde(default, deserialize_with = "integer_or_text")]
        client_id: String,
        collector_id: u64,
        coupon_code: String,
        coupon_labels: Vec<String>,
        date_created: String,
        date_of_expiration: String,
        differential_pricing: DifferentialPricing,
        expiration_date_from: String,
        expiration_date_to: String,
        expires: bool,
        external_reference: String,
        init_point: String,
        internal_metadata: serde_json::Value,
        #[serde(default, deserialize_with = "objects")]
        items: Vec<Items>,
        marketplace: String,
        marketplace_fee: crate::NumberAmount,
        metadata: serde_json::Value,
        notification_url: String,
        operation_type: String,
        #[serde(default, deserialize_with = "object")]
        payer: Payer,
        #[serde(default, deserialize_with = "object")]
        payment_methods: PaymentMethods,
        #[serde(default, deserialize_with = "empty_as_none")]
        processing_modes: Vec<String>,
        purpose: String,
        redirect_urls: RedirectUrls,
        sandbox_init_point: String,
        site_id: String,
        #[serde(default, deserialize_with = "object")]
        shipments: Shipments,
        statement_descriptor: String,
        tracks: Vec<Track>,
        taxes: Vec<Tax>,
        last_updated: String,
        amounts: Amounts,
        counter_currency: CounterCurrency,
    }
}

crate::model! {
    Create {
        additional_info: String,
        auto_return: String,
        back_urls: BackUrls,
        binary_mode: bool,
        coupon_code: String,
        coupon_labels: Vec<String>,
        date_of_expiration: String,
        differential_pricing: DifferentialPricing,
        expiration_date_from: String,
        expiration_date_to: String,
        expires: bool,
        external_reference: String,
        items: Vec<Items>,
        marketplace: String,
        marketplace_fee: crate::NumberAmount,
        metadata: serde_json::Value,
        notification_url: String,
        operation_type: String,
        payer: Payer,
        payment_methods: PaymentMethods,
        processing_modes: Vec<String>,
        purpose: String,
        redirect_urls: RedirectUrls,
        shipments: Shipments,
        statement_descriptor: String,
        taxes: Vec<Tax>,
        tracks: Vec<Track>,
        amounts: Amounts,
        counter_currency: CounterCurrency,
        device_id: String,
    }
}

crate::patch! {
    Update {
        additional_info: String,
        auto_return: String,
        back_urls: BackUrls,
        binary_mode: bool,
        coupon_code: String,
        coupon_labels: Vec<String>,
        date_of_expiration: String,
        differential_pricing: DifferentialPricing,
        expiration_date_from: String,
        expiration_date_to: String,
        expires: bool,
        external_reference: String,
        items: Vec<Items>,
        marketplace: String,
        marketplace_fee: crate::NumberAmount,
        metadata: serde_json::Value,
        notification_url: String,
        operation_type: String,
        payer: Payer,
        payment_methods: PaymentMethods,
        processing_modes: Vec<String>,
        purpose: String,
        redirect_urls: RedirectUrls,
        shipments: Shipments,
        statement_descriptor: String,
        taxes: Vec<Tax>,
        tracks: Vec<Track>,
        amounts: Amounts,
        counter_currency: CounterCurrency,
        device_id: String,
    }
}

crate::model! {
    Search {
        limit: u64,
        offset: u64,
        sponsor_id: String,
        external_reference: String,
        site_id: String,
        marketplace: String,
    }
}

crate::model! {
    object PreferenceSearchResponse {
        elements: Vec<Elements>,
        next_offset: u64,
        #[serde(default, deserialize_with = "crate::models::present")]
        total: u64,
        /// Nested pagination in the Argentine OpenAPI schema. The flat total is kept separately.
        #[serde(default, deserialize_with = "crate::models::present")]
        paging: Paging,
    }
}

crate::model! {
    object Paging {
        #[serde(default, deserialize_with = "crate::models::present")]
        total: u64,
        #[serde(default, deserialize_with = "crate::models::present")]
        limit: u64,
        #[serde(default, deserialize_with = "crate::models::present")]
        offset: u64,
    }
}

impl PreferenceSearchResponse {
    /// Select the sole row when the reported counts establish a single match.
    ///
    /// A flat total or a nested paging total is required. If both occur, both
    /// must be one. A paging object must report its own total and, if supplied,
    /// zero offset and a positive limit. `next_offset` is not a result count.
    /// This covers only the search window. Check the preference ID, seller,
    /// application, site, reference and environment separately.
    #[must_use]
    pub fn single_result(&self) -> Option<&Elements> {
        let [hit] = self.elements.as_deref()? else {
            return None;
        };
        match &self.paging {
            None => (self.total == Some(1)).then_some(hit),
            Some(paging) => (self.total.is_none_or(|n| n == 1)
                && paging.total == Some(1)
                && paging.offset.unwrap_or_default() == 0
                && paging.limit != Some(0))
            .then_some(hit),
        }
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
    DifferentialPricing {
        id: u64,
    }
}

shared_model! {
    Items {
        id: crate::Id => "empty_as_none",
        title: String,
        description: String,
        picture_url: String,
        category_id: String,
        quantity: u64,
        currency_id: crate::Currency,
        unit_price: crate::NumberAmount,
        warranty: crate::Warranty,
        #[serde(rename = "type")]
        kind: String,
        category_descriptor: CategoryDescriptor,
        event_date: String,
    }
}

shared_model! {
    Payer {
        name: String,
        surname: String,
        email: String,
        phone: Phone => "object",
        identification: Identification,
        address: Address => "object",
        date_created: String,
        authentication_type: String,
        is_prime_user: bool,
        is_first_purchase_online: bool,
        registration_date: String,
        last_purchase: String,
        last_purchase_date: String,
    }
}

shared_model! {
    PaymentMethods {
        default_card_id: String,
        default_payment_method_id: String,
        excluded_payment_methods: Vec<ExcludedPaymentMethods> => "objects",
        excluded_payment_types: Vec<ExcludedPaymentTypes> => "objects",
        installments: u64 => "empty_as_none",
        default_installments: u64 => "empty_as_none",
    }
}

crate::model! {
    RedirectUrls {
        success: String,
        failure: String,
        pending: String,
    }
}

shared_model! {
    Shipments {
        mode: String,
        local_pickup: bool,
        dimensions: String,
        default_shipping_method: crate::Id,
        free_methods: Vec<FreeMethods>,
        cost: crate::NumberAmount,
        free_shipping: bool,
        receiver_address: ReceiverAddress => "object",
        express_shipment: bool,
    }
}

crate::model! {
    Track {
        #[serde(rename = "type")]
        kind: String,
        values: TrackValues,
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
    object Elements {
        id: crate::Id,
        #[serde(default, deserialize_with = "integer_or_text")]
        client_id: String,
        collector_id: u64,
        #[serde(default, deserialize_with = "empty_as_none")]
        concept_id: u64,
        corporation_id: String,
        date_created: String,
        expiration_date_from: String,
        expiration_date_to: String,
        expires: bool,
        external_reference: String,
        integrator_id: String,
        items: Vec<String>,
        last_updated: String,
        live_mode: bool,
        marketplace: String,
        operation_type: String,
        payer_email: String,
        payer_id: crate::Id,
        platform_id: String,
        #[serde(default, deserialize_with = "empty_as_none")]
        processing_modes: Vec<String>,
        product_id: String,
        purpose: String,
        site_id: String,
        sponsor_id: u64,
        shipping_mode: String,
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

shared_model! {
    Phone {
        area_code: String,
        number: String => "integer_or_text",
    }
}

crate::model! {
    Identification {
        #[serde(rename = "type")]
        kind: String,
        number: String,
        identification: u64,
    }
}

shared_model! {
    Address {
        zip_code: String,
        street_name: String,
        street_number: String => "integer_or_text",
    }
}

shared_model! {
    ExcludedPaymentMethods {
        id: crate::Id => "empty_as_none",
    }
}

shared_model! {
    ExcludedPaymentTypes {
        id: crate::Id => "empty_as_none",
    }
}

crate::model! {
    FreeMethods {
        id: u64,
    }
}

shared_model! {
    ReceiverAddress {
        zip_code: String,
        street_name: String,
        street_number: String => "integer_or_text",
        floor: String,
        apartment: String,
        city_name: String,
        state_name: String,
        country_name: String,
        local_pickup: bool,
        express_shipment: bool,
        address: AddressResponse,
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
    Passenger {
        first_name: String,
        last_name: String,
        identification: Identification,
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
    }
}

crate::model! {
    AddressResponse {
        zip_code: String,
        street_name: String,
        street_number: String,
    }
}

crate::model! {
    Amounts {
        collector: UserAmounts,
        payer: UserAmounts,
    }
}

crate::model! {
    CounterCurrency {
        currency_id: crate::Currency,
    }
}

crate::model! {
    UserAmounts {
        currency_id: crate::Currency,
        transaction: crate::NumberAmount,
    }
}
