//! Wire models for CustomerCard. Sensitive fields are redacted in Debug.

crate::model! {
    Create {
        token: String,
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
    }
}

crate::patch! {
    Update {
        expiration_month: u64,
        expiration_year: u64,
        cardholder: CustomerCardCardholder,
        token: String,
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
    Identification {
        #[serde(rename = "type")]
        kind: String,
        number: String,
        identification: u64,
    }
}
