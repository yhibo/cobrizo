//! Wire models for IdentificationType. Sensitive fields are redacted in Debug.

crate::model! {
    IdentificationTypeResponse {
        required id: crate::Id;
        name: String,
        #[serde(rename = "type")]
        kind: String,
        min_length: u64,
        max_length: u64,
    }
}
