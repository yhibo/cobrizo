//! Wire models for Invoice. Sensitive fields are redacted in Debug.

crate::model! {
    InvoiceResponse {
        required id: crate::Id;
        currency_id: crate::Currency,
        date_created: String,
        debit_date: String,
        #[serde(default, deserialize_with = "crate::response_fields::integer_or_text")]
        external_reference: String,
        last_modified: String,
        payer_id: u64,
        payment: InvoicePayment,
        preapproval_id: String,
        reason: String,
        retry_attempt: u64,
        status: String,
        summarized: String,
        transaction_amount: crate::NumberAmount,
        #[serde(rename = "type")]
        kind: String,
        next_retry_date: String,
        payment_method_id: String,
    }
}

crate::model! {
    Search {
        limit: u64,
        offset: u64,
        id: u64,
        preapproval_id: String,
        payment_id: u64,
        payer_id: u64,
    }
}

crate::model! {
    InvoiceSearchResponse {
        paging: Paging,
        results: Vec<InvoiceResponse>,
    }
}

crate::model! {
    InvoicePayment {
        id: crate::Id,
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
