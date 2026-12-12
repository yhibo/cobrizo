//! Wire models for Chargeback. Sensitive fields are redacted in Debug.

crate::model! {
    ChargebackResponse {
        required id: crate::Id;
        resource: String, reason_code: String, reason_description: String,
        coverage_applied: bool, coverage_elegible: bool, documentation_required: bool,
        documentation_status: String, last_updated: String,
        payment_id: u64,
        status: String,
        amount: crate::NumberAmount,
        currency_id: crate::Currency,
        reason_id: String,
        reason: String,
        date_created: String,
        last_modified: String,
    }
}

crate::model! {
    Search {
        limit: u64,
        offset: u64,
        payment_id: u64,
        status: String,
    }
}

crate::model! {
    ChargebackSearchResponse {
        paging: Paging,
        results: Vec<ChargebackResponse>,
    }
}

crate::model! {
    Paging {
        total: u64,
        offset: u64,
        limit: u64,
    }
}
