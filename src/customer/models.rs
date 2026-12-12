//! Wire models for Customer. Sensitive fields are redacted in Debug.

crate::model! {
    Create {
        email: String,
        first_name: String,
        last_name: String,
        phone: Phone,
        identification: Identification,
        default_address: String,
        address: CustomerAddressRequest,
        default_card: String,
        date_registered: String,
        description: String,
    }
}

crate::model! {
    CustomerResponse {
        required id: crate::Id;
        email: String,
        first_name: String,
        last_name: String,
        phone: Phone,
        identification: Identification,
        default_address: String,
        address: CustomerDefaultAddress,
        date_registered: String,
        description: String,
        date_created: String,
        date_last_updated: String,
        metadata: serde_json::Value,
        default_card: String,
        cards: Vec<CustomerCardResponse>,
        addresses: Vec<CustomerDefaultAddress>,
        live_mode: bool,
        status: String,
        user_id: u64,
        merchant_id: u64,
        client_id: u64,
    }
}

crate::patch! {
    Update {
        email: String,
        first_name: String,
        last_name: String,
        phone: Phone,
        identification: Identification,
        default_address: String,
        address: CustomerAddressRequest,
        default_card: String,
        date_registered: String,
        description: String,
    }
}

crate::model! {
    Search {
        limit: u64,
        offset: u64,
        email: String,
    }
}

crate::model! {
    CustomerSearchResultsPage {
        results: Vec<CustomerResponse>,
        paging: Paging,
    }
}

crate::model! {
    CreateCard {
        token: String,
        issuer: IssuerRequest,
        payment_method_id: String,
    }
}

crate::model! {
    CustomerCardResponse {
        required id: crate::Id;
        customer_id: String,
        expiration_month: u64,
        expiration_year: u64,
        first_six_digits: String,
        last_four_digits: String,
        payment_method: CustomerCardPaymentMethod,
        security_code: CustomerCardSecurityCode,
        issuer: CustomerCardIssuer,
        cardholder: CustomerCardCardholder,
        date_created: String,
        date_last_updated: String,
        user_id: String,
        live_mode: bool,
        additional_info: AdditionalInfoResponse,
        card_number_id: String,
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
    CustomerAddressRequest {
        id: crate::Id,
        zip_code: String,
        street_name: String,
        street_number: u64,
        city: CustomerAddressCity,
    }
}

crate::model! {
    CustomerDefaultAddress {
        id: crate::Id,
        zip_code: String,
        street_name: String,
        street_number: crate::Id,
        city: Location,
        state: Location,
        country: Location,
        neighborhood: CustomerAddressCity,
        date_created: String,
    }
}

crate::model! {
    Paging {
        total: u64,
        offset: u64,
        limit: u64,
    }
}

crate::model! {
    CustomerCardPaymentMethod {
        id: crate::Id,
        name: String,
        payment_type_id: String,
        thumbnail: String,
        secure_thumbnail: String,
    }
}

crate::model! {
    CustomerCardSecurityCode {
        length: u64,
        card_location: String,
    }
}

crate::model! {
    CustomerCardIssuer {
        id: u64,
        name: String,
    }
}

crate::model! {
    CustomerCardCardholder {
        name: String,
        identification: Identification,
    }
}

crate::model! {
    CustomerAddressCity {
        name: String,
    }
}

crate::model! {
    AdditionalInfoResponse {
        request_public: String,
        api_client_application: String,
        api_client_scope: String,
    }
}

crate::model! {
    IssuerRequest {
        id: String,
        name: String,
    }
}

crate::model! {
    Location {
        id: String,
        name: String,
    }
}
