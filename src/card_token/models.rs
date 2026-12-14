//! Wire models for CardToken. Sensitive fields are redacted in Debug.

crate::model! {
    Create {
        card_id: String,
        card_number: String,
        customer_id: String,
        expiration_month: String,
        expiration_year: String,
        security_code: String,
        cardholder: CustomerCardCardholder,
        site_id: String,
    }
}

crate::model! {
    object CardTokenResponse {
        required id: crate::Id;
        card_id: String,
        first_six_digits: String,
        expiration_month: u64,
        expiration_year: u64,
        last_four_digits: String,
        cardholder: CustomerCardCardholder,
        status: String,
        date_created: String,
        date_last_updated: String,
        date_due: String,
        luhn_validation: bool,
        live_mode: bool,
        require_esc: bool,
        card_number_length: u64,
        security_code_length: u64,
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
