//! Wire models for PaymentMethod. Sensitive fields are redacted in Debug.

crate::model! {
    PaymentMethodResponse {
        required id: crate::Id;
        name: String,
        payment_type_id: String,
        status: String,
        secure_thumbnail: String,
        thumbnail: String,
        deferred_capture: String,
        settings: Vec<PaymentMethodSettings>,
        additional_info_needed: Vec<String>,
        min_allowed_amount: crate::NumberAmount,
        max_allowed_amount: crate::NumberAmount,
        accreditation_time: u64,
        financial_institutions: Vec<PaymentMethodFinancialInstitutions>,
        processing_modes: Vec<String>,
    }
}

crate::model! {
    PaymentMethodSettings {
        bin: PaymentMethodSettingsBin,
        card_number: PaymentMethodSettingsCardNumber,
        security_code: PaymentMethodSettingsSecurityCode,
    }
}

crate::model! {
    PaymentMethodFinancialInstitutions {
        id: crate::Id,
        description: String,
    }
}

crate::model! {
    PaymentMethodSettingsBin {
        pattern: String,
        exclusion_pattern: String,
        installments_pattern: String,
    }
}

crate::model! {
    PaymentMethodSettingsCardNumber {
        length: u64,
        validation: String,
    }
}

crate::model! {
    PaymentMethodSettingsSecurityCode {
        mode: String,
        length: u64,
        card_location: String,
    }
}
