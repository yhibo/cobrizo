//! Wire models for DisbursementRefund. Sensitive fields are redacted in Debug.

/// Disbursement refunds, accepted either as a Go array or a Node wrapper.
#[derive(Clone, serde::Serialize)]
pub struct DisbursementRefundListAllResponse {
    /// Individual refunds in server order.
    pub refunds: Option<Vec<DisbursementRefundResponse>>,
}
crate::redact!(DisbursementRefundListAllResponse);

impl<'de> serde::Deserialize<'de> for DisbursementRefundListAllResponse {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(serde::Deserialize)]
        struct Wrapped {
            refunds: Vec<DisbursementRefundResponse>,
        }
        let raw = Box::<serde_json::value::RawValue>::deserialize(deserializer)?;
        let refunds = if raw.get().starts_with('[') {
            serde_json::from_str(raw.get())
        } else {
            serde_json::from_str::<Wrapped>(raw.get()).map(|v| v.refunds)
        }
        .map_err(serde::de::Error::custom)?;
        Ok(Self {
            refunds: Some(refunds),
        })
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
