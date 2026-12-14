//! Wire models for CustomerCard. Sensitive fields are redacted in Debug.

use crate::response_fields::{integer_or_text, object, shared_model};

crate::model! {
    Create {
        token: String,
        issuer: IssuerRequest,
        payment_method_id: String,
    }
}

crate::model! {
    object CustomerCardResponse {
        required id: crate::Id;
        customer_id: String,
        expiration_month: u64,
        expiration_year: u64,
        #[serde(default, deserialize_with = "crate::response_fields::integer_or_text")]
        first_six_digits: String,
        #[serde(default, deserialize_with = "crate::response_fields::integer_or_text")]
        last_four_digits: String,
        payment_method: CustomerCardPaymentMethod,
        security_code: CustomerCardSecurityCode,
        issuer: CustomerCardIssuer,
        #[serde(default, deserialize_with = "object")]
        cardholder: CustomerCardCardholder,
        date_created: String,
        date_last_updated: String,
        #[serde(default, deserialize_with = "crate::response_fields::integer_or_text")]
        user_id: String,
        live_mode: bool,
        additional_info: AdditionalInfoResponse,
        card_number_id: String,
    }
}

crate::patch! {
    Update {
        expiration_month: u64,
        expiration_year: u64,
        cardholder: CustomerCardCardholder,
        token: String,
        issuer: IssuerRequest,
        payment_method_id: String,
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

shared_model! {
    CustomerCardCardholder {
        name: String,
        identification: Identification => "object",
    }
}

shared_model! {
    Identification {
        #[serde(rename = "type")]
        kind: String,
        number: String => "integer_or_text",
        identification: u64,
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
