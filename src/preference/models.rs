//! Wire models for Preference. Sensitive fields are redacted in Debug.

crate::model! {
    PreferenceResponse {
        required id: crate::Id;
        total_amount: crate::NumberAmount,
        additional_info: String,
        auto_return: String,
        back_urls: BackUrls,
        binary_mode: bool,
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
        sandbox_init_point: String,
        site_id: String,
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
    PreferenceSearchResponse {
        elements: Vec<Elements>,
        next_offset: u64,
        total: u64,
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

crate::model! {
    Items {
        id: crate::Id,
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

crate::model! {
    Payer {
        name: String,
        surname: String,
        email: String,
        phone: Phone,
        identification: Identification,
        address: Address,
        date_created: String,
        authentication_type: String,
        is_prime_user: bool,
        is_first_purchase_online: bool,
        registration_date: String,
        last_purchase: String,
        last_purchase_date: String,
    }
}

crate::model! {
    PaymentMethods {
        default_card_id: String,
        default_payment_method_id: String,
        excluded_payment_methods: Vec<ExcludedPaymentMethods>,
        excluded_payment_types: Vec<ExcludedPaymentTypes>,
        installments: u64,
        default_installments: u64,
    }
}

crate::model! {
    RedirectUrls {
        success: String,
        failure: String,
        pending: String,
    }
}

crate::model! {
    Shipments {
        mode: String,
        local_pickup: bool,
        dimensions: String,
        default_shipping_method: crate::Id,
        free_methods: Vec<FreeMethods>,
        cost: crate::NumberAmount,
        free_shipping: bool,
        receiver_address: ReceiverAddress,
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
    Elements {
        id: crate::Id,
        client_id: String,
        collector_id: u64,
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

crate::model! {
    Phone {
        area_code: String,
        number: String,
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

crate::model! {
    Address {
        zip_code: String,
        street_name: String,
        street_number: String,
    }
}

crate::model! {
    ExcludedPaymentMethods {
        id: crate::Id,
    }
}

crate::model! {
    ExcludedPaymentTypes {
        id: crate::Id,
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
