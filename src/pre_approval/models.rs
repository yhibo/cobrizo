//! Wire models for PreApproval. Sensitive fields are redacted in Debug.

crate::model! {
    Create {
        auto_recurring: AutoRecurringRequest,
        back_url: String,
        card_token_id: String,
        external_reference: String,
        payer_email: String,
        preapproval_plan_id: String,
        reason: String,
        status: String,
        collector_id: String,
    }
}

crate::model! {
    PreApprovalResponse {
        required id: crate::Id;
        preapproval_plan_id: String,
        payer_id: u64,
        payer_email: String,
        collector_id: u64,
        application_id: u64,
        status: String,
        reason: String,
        #[serde(default, deserialize_with = "crate::response_fields::integer_or_text")]
        external_reference: String,
        date_created: String,
        last_modified: String,
        init_point: String,
        auto_recurring: AutoRecurringResponse,
        summarized: SummarizedResponse,
        payment_method_id: String,
        first_invoice_offset: u64,
        back_url: String,
        next_payment_date: String,
        sandbox_init_point: String,
        payer_first_name: String,
        payer_last_name: String,
        card_id: crate::Id,
        version: u64,
    }
}

crate::model! {
    Search {
        limit: u64,
        offset: u64,
        q: String,
        payer_id: u64,
        payer_email: String,
        preapproval_plan_id: String,
        transaction_amount: crate::Amount,
        semaphore: String,
        status: String,
        sort: String,
    }
}

crate::model! {
    PreApprovalSearchResponse {
        paging: Paging,
        results: Vec<PreApprovalResults>,
    }
}

crate::patch! {
    Update {
        auto_recurring: UpdateAutoRecurringRequest,
        back_url: String,
        card_token_id: String,
        external_reference: String,
        payer_email: String,
        reason: String,
        status: String,
    }
}

crate::model! {
    PreApprovalUpdateResponse {
        required id: crate::Id;
        version: u64,
        application_id: u64,
        collector_id: u64,
        preapproval_plan_id: String,
        reason: String,
        #[serde(default, deserialize_with = "crate::response_fields::integer_or_text")]
        external_reference: String,
        back_url: String,
        init_point: String,
        auto_recurring: AutoRecurringWithFreeTrial,
        first_invoice_offset: u64,
        payer_id: u64,
        payer_first_name: String,
        payer_last_name: String,
        card_id: crate::Id,
        payment_method_id: String,
        next_payment_date: String,
        date_created: String,
        last_modified: String,
        summarized: SummarizedResponse,
        status: String,
        payer_email: String,
        sandbox_init_point: String,
    }
}

crate::model! {
    AutoRecurringRequest {
        frequency: u64,
        frequency_type: String,
        start_date: String,
        end_date: String,
        transaction_amount: crate::NumberAmount,
        currency_id: crate::Currency,
        free_trial: FreeTrial,
    }
}

crate::model! {
    AutoRecurringResponse {
        frequency: u64,
        frequency_type: String,
        transaction_amount: crate::NumberAmount,
        currency_id: crate::Currency,
        free_trial: FreeTrial,
        start_date: String,
        end_date: String,
    }
}

crate::model! {
    SummarizedResponse {
        charged_amount: crate::NumberAmount,
        charged_quantity: u64,
        last_charged_amount: crate::NumberAmount,
        last_charged_date: String,
        pending_charge_amount: crate::NumberAmount,
        pending_charge_quantity: u64,
        quotas: u64,
        semaphore: String,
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
    PreApprovalResults {
        id: crate::Id,
        version: u64,
        application_id: u64,
        collector_id: u64,
        preapproval_plan_id: String,
        reason: String,
        #[serde(default, deserialize_with = "crate::response_fields::integer_or_text")]
        external_reference: String,
        back_url: String,
        init_point: String,
        auto_recurring: AutoRecurringWithFreeTrial,
        first_invoice_offset: u64,
        payer_id: u64,
        payer_first_name: String,
        payer_last_name: String,
        card_id: crate::Id,
        payment_method_id: String,
        next_payment_date: String,
        date_created: String,
        last_modified: String,
        summarized: SummarizedResponse,
        status: String,
        payer_email: String,
        sandbox_init_point: String,
    }
}

crate::model! {
    UpdateAutoRecurringRequest {
        transaction_amount: crate::NumberAmount,
        currency_id: crate::Currency,
        start_date: String,
        end_date: String,
    }
}

crate::model! {
    AutoRecurringWithFreeTrial {
        frequency: u64,
        frequency_type: String,
        start_date: String,
        end_date: String,
        transaction_amount: crate::NumberAmount,
        currency_id: crate::Currency,
        free_trial: FreeTrial,
    }
}

crate::model! {
    FreeTrial {
        frequency: u64,
        frequency_type: String,
        first_invoice_offset: u64,
    }
}
