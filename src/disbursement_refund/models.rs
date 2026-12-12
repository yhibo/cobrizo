//! Wire models for DisbursementRefund. Sensitive fields are redacted in Debug.

crate::model! {
    DisbursementRefundListAllResponse {
        refunds: Vec<DisbursementRefundResponse>,
    }
}

crate::model! {
    CreateAll {
        required amount: crate::NumberAmount;
    }
}

crate::model! {
    DisbursementRefundResponse {
        required id: crate::Id;
        advanced_payment_id: u64,
        disbursement_id: u64,
        amount: crate::NumberAmount,
        status: String,
        date_created: String,
    }
}

crate::model! {
    Create {
        required amount: crate::NumberAmount;
    }
}
