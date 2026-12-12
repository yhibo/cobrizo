//! Wire models for PaymentRefund. Sensitive fields are redacted in Debug.

crate::model! {
    RefundResponse {
        required id: crate::Id;
        payment_id: u64,
        amount: crate::NumberAmount,
        metadata: serde_json::Value,
        source: Source,
        date_created: String,
        unique_sequence_number: String,
        refund_mode: String,
        adjustment_amount: crate::NumberAmount,
        status: String,
        reason: String,
        amount_refunded_to_payer: crate::NumberAmount,
    }
}

crate::model! {
    Create {
        required amount: crate::NumberAmount;
    }
}

crate::model! {
    Source {
        id: crate::Id,
        name: String,
        #[serde(rename = "type")]
        kind: String,
    }
}
