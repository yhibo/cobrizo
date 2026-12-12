//! Wire models for AdvancedPayment. Sensitive fields are redacted in Debug.

crate::model! {
    strict Create {
        application_id: String,
        payments: Vec<AdvancedPaymentPaymentRequest>,
        disbursements: Vec<AdvancedPaymentDisbursementRequest>,
        payer: AdvancedPaymentPayerRequest,
        external_reference: String,
        description: String,
        binary_mode: bool,
        #[serde(default, deserialize_with = "crate::models::present")]
        capture: bool,
        additional_info: serde_json::Value,
        metadata: serde_json::Value,
    }
}

crate::model! {
    AdvancedPaymentResponse {
        required id: crate::Id;
        application_id: String,
        external_reference: String,
        description: String,
        status: String,
        capture: bool,
        binary_mode: bool,
        date_created: String,
        date_last_updated: String,
        disbursements: Vec<AdvancedPaymentDisbursement>,
        payer: PayerResponse,
    }
}

crate::model! {
    Search {
        limit: u64,
        offset: u64,
        status: String,
        external_reference: String,
    }
}

crate::model! {
    AdvancedPaymentSearchResponse {
        paging: Paging,
        results: Vec<AdvancedPaymentResponse>,
    }
}

crate::patch! {
    Update {
        status: String,
        capture: bool,
        description: String,
        external_reference: String,
        transaction_amount: crate::NumberAmount,
        metadata: serde_json::Value,
    }
}

crate::model! {
    AdvancedPaymentPaymentRequest {
        payment_method_id: String,
        payment_type_id: String,
        token: String,
        date_of_expiration: String,
        transaction_amount: crate::NumberAmount,
        installments: u64,
        processing_mode: String,
        description: String,
        external_reference: String,
        statement_descriptor: String,
    }
}

crate::model! {
    AdvancedPaymentDisbursementRequest {
        collector_id: u64,
        amount: crate::NumberAmount,
        external_reference: String,
        application_fee: crate::NumberAmount,
        money_release_date: String,
    }
}

crate::model! {
    AdvancedPaymentPayerRequest {
        id: crate::Id,
        #[serde(rename = "type")]
        kind: String,
        email: String,
        first_name: String,
        last_name: String,
        identification: AdvancedPaymentPayerRequestIdentification,
        address: AdvancedPaymentPayerRequestAddress,
    }
}

crate::model! {
    AdvancedPaymentDisbursement {
        id: u64,
        collector_id: u64,
        amount: crate::NumberAmount,
        external_reference: String,
        application_fee: crate::NumberAmount,
        money_release_date: String,
        status: String,
        status_detail: String,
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
    AdvancedPaymentPayerRequestIdentification {
        #[serde(rename = "type")]
        kind: String,
        number: String,
    }
}

crate::model! {
    AdvancedPaymentPayerRequestAddress {
        zip_code: String,
        street_name: String,
        street_number: u64,
    }
}

crate::model! {
    PayerResponse {
        email: String,
        id: String,
        #[serde(rename = "type")]
        kind: String,
    }
}
