//! Wire models for MerchantOrder. Sensitive fields are redacted in Debug.

crate::model! {
    Create {
        collector: Collector,
        preference_id: String,
        application_id: String,
        site_id: String,
        payer: MerchantOrderPayerRequest,
        sponsor_id: u64,
        items: Vec<MerchantOrderItemRequest>,
        notification_url: String,
        additional_info: String,
        external_reference: String,
        marketplace: String,
        version: u64,
    }
}

crate::model! {
    object MerchantOrderResponse {
        required id: crate::Id;
        preference_id: String,
        application_id: String,
        status: String,
        site_id: String,
        payer: MerchantOrderPayer,
        collector: MerchantOrderCollector,
        sponsor_id: String,
        payments: Vec<MerchantOrderPayment>,
        paid_amount: crate::NumberAmount,
        refunded_amount: crate::NumberAmount,
        shipping_cost: crate::NumberAmount,
        date_created: String,
        #[serde(alias = "canceled")]
        cancelled: bool,
        items: Vec<MerchantOrderItem>,
        shipments: Vec<MerchantOrderShipment>,
        notification_url: String,
        additional_info: String,
        external_reference: String,
        marketplace: String,
        total_amount: crate::NumberAmount,
        order_status: String,
        last_updated: String,
        is_test: bool,
        /// Optional signal on the order itself, independent of each payment.
        #[serde(default, deserialize_with = "crate::models::present")]
        live_mode: bool,
    }
}

crate::patch! {
    Update {
        site_id: String,
        payer: MerchantOrderPayerRequest,
        sponsor_id: u64,
        items: Vec<MerchantOrderItemRequest>,
        shipments: Vec<MerchantOrderShipmentRequest>,
        notification_url: String,
        additional_info: String,
        external_reference: String,
        marketplace: String,
        preference_id: String,
        collector: Collector,
        application_id: String,
        version: u64,
    }
}

crate::model! {
    Search {
        limit: u64,
        offset: u64,
        status: String,
        preference_id: String,
        application_id: String,
        payer_id: String,
        sponsor_id: String,
        external_reference: String,
        site_id: String,
        marketplace: String,
        date_created_from: String,
        date_created_to: String,
        /// Retain the original Rust spelling while sending the documented API parameter.
        #[serde(rename = "last_updated_from", alias = "last_udpated_from")]
        last_udpated_from: String,
        /// Retain the original Rust spelling while sending the documented API parameter.
        #[serde(rename = "last_updated_to", alias = "last_udpated_to")]
        last_udpated_to: String,
        items: String,
    }
}

/// A Merchant Orders search page. Read the reported total independently of the rows.
#[derive(Default, Clone, serde::Serialize)]
pub struct MerchantOrderSearchResultsPage {
    /// `None` preserves an explicit JSON null. An empty array is `Some(vec![])`.
    /// Neither establishes that the search has zero matches across all pages.
    pub elements: Option<Vec<MerchantOrderResponse>>,
    /// The next offset, when supplied by the service.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_offset: Option<u64>,
    /// The reported match count, if present.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total: Option<u64>,
}
crate::redact!(MerchantOrderSearchResultsPage);

crate::models::object_decoder! {
    MerchantOrderSearchResultsPage {
        // Require the key even though its value can be null.
        #[serde(deserialize_with = "serde::Deserialize::deserialize")]
        elements: Option<Vec<MerchantOrderResponse>>,
        #[serde(default, deserialize_with = "crate::models::present")]
        next_offset: Option<u64>,
        #[serde(default, deserialize_with = "crate::models::present")]
        total: Option<u64>,
    }
}

crate::model! {
    Collector {
        id: u64,
    }
}

crate::model! {
    MerchantOrderPayerRequest {
        id: u64,
        nickname: String,
    }
}

crate::model! {
    MerchantOrderItemRequest {
        id: crate::Id,
        title: String,
        description: String,
        picture_url: String,
        category_id: String,
        quantity: u64,
        unit_price: crate::NumberAmount,
        currency_id: crate::Currency,
    }
}

crate::model! {
    object MerchantOrderPayer {
        id: u64,
        nickname: String,
    }
}

crate::model! {
    object MerchantOrderCollector {
        id: u64,
        nickname: String,
    }
}

crate::model! {
    object MerchantOrderPayment {
        /// Optional signal from this payment. Omission is inconclusive.
        #[serde(default, deserialize_with = "crate::models::present")]
        live_mode: bool,
        /// An explicit false conflicts with a test order.
        #[serde(default, deserialize_with = "crate::models::present")]
        is_test: bool,
        status_detail: String,
        id: u64,
        transaction_amount: crate::NumberAmount,
        total_paid_amount: crate::NumberAmount,
        shipping_cost: crate::NumberAmount,
        currency_id: crate::Currency,
        status: String,
        status_details: String,
        operation_type: String,
        date_approved: String,
        date_created: String,
        last_modified: String,
        amount_refunded: crate::NumberAmount,
    }
}

crate::model! {
    object MerchantOrderItem {
        id: crate::Id,
        title: String,
        description: String,
        #[serde(alias = "pictureUrl")]
        picture_url: String,
        #[serde(alias = "categoryId")]
        category_id: String,
        quantity: u64,
        unit_price: crate::NumberAmount,
        currency_id: crate::Currency,
    }
}

crate::model! {
    object MerchantOrderShipment {
        id: u64,
        #[serde(alias = "shipment_type")]
        shipping_type: String,
        shipping_mode: String,
        picking_type: String,
        status: String,
        shipping_sub_status: String,
        items: serde_json::Value,
        date_created: String,
        last_modified: String,
        date_first_printed: String,
        #[serde(default, deserialize_with = "crate::response_fields::integer_or_text")]
        service_id: String,
        sender_id: u64,
        receiver_id: u64,
        receiver_address: MerchantOrderReceiverAddress,
        shipping_option: MerchantOrderShippingOption,
        #[serde(alias = "substatus")]
        shipping_substatus: String,
    }
}

crate::model! {
    MerchantOrderShipmentRequest {
        id: u64,
        shipping_type: String,
        shipping_mode: String,
        picking_type: String,
        status: String,
        shipping_substatus: String,
        items: Vec<serde_json::Value>,
        date_created: String,
        last_modified: String,
        date_first_printed: String,
        service_id: String,
        sender_id: u64,
        receiver_id: u64,
        receiver_address: MerchantOrderReceiverAddressRequest,
        shipping_option: MerchantOrderShippingOptionRequest,
    }
}

crate::model! {
    object MerchantOrderReceiverAddress {
        id: u64,
        #[serde(alias = "addressLine")]
        address_line: String,
        apartment: String,
        city: MerchantOrderReceiverAddressCity,
        state: MerchantOrderReceiverAddressState,
        country: MerchantOrderReceiverAddressCountry,
        comment: String,
        contact: String,
        #[serde(default, deserialize_with = "crate::response_fields::integer_or_text")]
        zip_code: String,
        street_name: String,
        #[serde(default, deserialize_with = "crate::response_fields::integer_or_text")]
        street_number: String,
        floor: String,
        #[serde(default, deserialize_with = "crate::response_fields::integer_or_text")]
        phone: String,
        #[serde(default, deserialize_with = "crate::response_fields::coordinate")]
        latitude: String,
        #[serde(default, deserialize_with = "crate::response_fields::coordinate")]
        longitude: String,
    }
}

crate::model! {
    object MerchantOrderShippingOption {
        id: u64,
        cost: crate::NumberAmount,
        currency_id: crate::Currency,
        estimated_delivery: MerchantOrderShippingEstimateDelivery,
        list_cost: crate::NumberAmount,
        name: String,
        shipping_method_id: u64,
        speed: MerchantOrderShippingSpeed,
    }
}

crate::model! {
    MerchantOrderReceiverAddressRequest {
        id: u64,
        address_line: String,
        apartment: String,
        city: MerchantOrderReceiverAddressCityRequest,
        state: MerchantOrderReceiverAddressStateRequest,
        country: MerchantOrderReceiverAddressCountryRequest,
        comment: String,
        contact: String,
        zip_code: String,
        street_name: String,
        street_number: String,
        floor: String,
        phone: String,
        latitude: String,
        longitude: String,
    }
}

crate::model! {
    MerchantOrderShippingOptionRequest {
        id: u64,
        cost: crate::NumberAmount,
        currency_id: crate::Currency,
        estimated_delivery: MerchantOrderShippingEstimateDeliveryRequest,
        list_cost: crate::NumberAmount,
        name: String,
        shipping_method_id: u64,
        speed: MerchantOrderShippingSpeedRequest,
    }
}

crate::model! {
    object MerchantOrderReceiverAddressCity {
        #[serde(default, deserialize_with = "crate::response_fields::empty_as_none")]
        id: crate::Id,
        name: String,
    }
}

crate::model! {
    object MerchantOrderReceiverAddressState {
        id: crate::Id,
        name: String,
    }
}

crate::model! {
    object MerchantOrderReceiverAddressCountry {
        id: crate::Id,
        name: String,
    }
}

crate::model! {
    object MerchantOrderShippingEstimateDelivery {
        date: String,
        time_from: String,
        time_to: String,
    }
}

crate::model! {
    object MerchantOrderShippingSpeed {
        handling: u64,
        shipping: u64,
    }
}

crate::model! {
    MerchantOrderReceiverAddressCityRequest {
        id: crate::Id,
        name: String,
    }
}

crate::model! {
    MerchantOrderReceiverAddressStateRequest {
        id: crate::Id,
        name: String,
    }
}

crate::model! {
    MerchantOrderReceiverAddressCountryRequest {
        id: crate::Id,
        name: String,
    }
}

crate::model! {
    MerchantOrderShippingEstimateDeliveryRequest {
        date: String,
        time_from: String,
        time_to: String,
    }
}

crate::model! {
    MerchantOrderShippingSpeedRequest {
        handling: u64,
        shipping: u64,
    }
}
