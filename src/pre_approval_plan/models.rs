//! Wire models for PreApprovalPlan. Sensitive fields are redacted in Debug.

crate::model! {
    Create {
        back_url: String,
        reason: String,
        status: String,
        auto_recurring: AutoRecurring,
        payment_methods_allowed: PaymentMethodsAllowed,
    }
}

crate::model! {
    PreApprovalPlanResponse {
        required id: crate::Id;
        back_url: String,
        auto_return: String,
        collector_id: u64,
        application_id: u64,
        reason: String,
        status: String,
        date_created: String,
        last_modified: String,
        init_point: String,
        auto_recurring: AutoRecurring,
        payment_methods_allowed: PaymentMethodsAllowed,
    }
}

crate::patch! {
    Update {
        back_url: String,
        reason: String,
        status: String,
        auto_recurring: AutoRecurring,
        payment_methods_allowed: PaymentMethodsAllowed,
    }
}

crate::model! {
    Search {
        limit: u64,
        offset: u64,
        status: String,
        q: String,
        sort: String,
        criteria: String,
    }
}

crate::model! {
    PreApprovalPlanSearchResponse {
        paging: PreApprovalPlanSearchPaging,
        results: Vec<PreApprovalPlanResponse>,
    }
}

crate::model! {
    AutoRecurring {
        frequency: u64,
        frequency_type: String,
        transaction_amount: crate::NumberAmount,
        currency_id: crate::Currency,
        repetitions: u64,
        billing_day: u64,
        billing_day_proportional: bool,
        free_trial: FreeTrial,
    }
}

crate::model! {
    PaymentMethodsAllowed {
        payment_types: Vec<PaymentType>,
        payment_methods: Vec<PaymentMethod>,
    }
}

crate::model! {
    PreApprovalPlanSearchPaging {
        total: u64,
        limit: u64,
        offset: u64,
    }
}

crate::model! {
    FreeTrial {
        frequency: u64,
        frequency_type: String,
        first_invoice_offset: u64,
    }
}

crate::model! {
    PaymentType {
        id: crate::Id,
    }
}

crate::model! {
    PaymentMethod {
        id: crate::Id,
    }
}
