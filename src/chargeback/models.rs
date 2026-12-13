//! Wire models for Chargeback. Sensitive fields are redacted in Debug.

crate::model! {
    ChargebackResponse {
        required id: crate::Id;
        resource: String, reason_code: String, reason_description: String,
        coverage_applied: bool,
        /// Legacy spelling. Also receives `coverage_eligible`.
        #[serde(alias = "coverage_eligible")]
        coverage_elegible: bool,
        documentation_required: bool,
        documentation_status: String,
        documentation: Vec<Documentation>,
        date_documentation_deadline: String,
        #[serde(alias = "date_last_updated")]
        last_updated: String,
        live_mode: bool,
        /// Associated numeric payment IDs, including grouped purchases.
        /// Object placeholders such as `[{}]` in the search example fail decoding.
        payments: Vec<u64>,
        /// Singular ID supplied by the legacy API.
        payment_id: u64,
        status: String,
        amount: crate::NumberAmount,
        #[serde(alias = "currency")]
        currency_id: crate::Currency,
        reason_id: String,
        reason: String,
        date_created: String,
        last_modified: String,
    }
}

impl ChargebackResponse {
    /// Coverage eligibility under either wire spelling. Coverage applied is a separate flag.
    pub fn coverage_eligible(&self) -> Option<bool> {
        self.coverage_elegible
    }
}

crate::model! {
    Documentation {
        #[serde(rename = "type")]
        kind: String,
        /// Treat file links as private, untrusted metadata. Never forward credentials to them.
        url: String,
        description: String,
        uuid: String,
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
