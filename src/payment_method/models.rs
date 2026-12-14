//! Wire models for PaymentMethod. Sensitive fields are redacted in Debug.

use serde::{Deserialize, Deserializer, de};
use serde_json::value::RawValue;

// The Argentine reference shows single entries where other responses use lists.
// Serde's untagged buffering loses the raw JSON needed for exact institution IDs.
fn catalog_entries<'de, D, T>(d: D) -> Result<Option<Vec<T>>, D::Error>
where
    D: Deserializer<'de>,
    T: de::DeserializeOwned,
{
    let Some(raw) = Option::<Box<RawValue>>::deserialize(d)? else {
        return Ok(None);
    };
    let entries = if raw.get().starts_with('[') {
        serde_json::from_str::<Vec<&RawValue>>(raw.get()).map_err(de::Error::custom)?
    } else {
        vec![raw.as_ref()]
    };
    let mut decoded = Vec::with_capacity(entries.len());
    for entry in entries {
        // Derived structs can also decode positional arrays. A catalog entry
        // must be a JSON object or a mode string, even inside an array.
        if !entry.get().starts_with(['{', '"']) {
            return Err(de::Error::custom("invalid payment method entry"));
        }
        let item = serde_json::from_str(entry.get())
            .map_err(|_| de::Error::custom("invalid payment method entry"))?;
        decoded.push(item);
    }
    Ok(Some(decoded))
}

crate::model! {
    object PaymentMethodResponse {
        required id: crate::Id;
        name: String,
        payment_type_id: String,
        status: String,
        secure_thumbnail: String,
        thumbnail: String,
        deferred_capture: String,
        #[serde(default, deserialize_with = "catalog_entries")]
        settings: Vec<PaymentMethodSettings>,
        additional_info_needed: Vec<String>,
        min_allowed_amount: crate::NumberAmount,
        max_allowed_amount: crate::NumberAmount,
        accreditation_time: u64,
        #[serde(default, deserialize_with = "catalog_entries")]
        financial_institutions: Vec<PaymentMethodFinancialInstitutions>,
        #[serde(default, deserialize_with = "catalog_entries")]
        processing_modes: Vec<String>,
    }
}

crate::model! {
    object PaymentMethodSettings {
        bin: PaymentMethodSettingsBin,
        card_number: PaymentMethodSettingsCardNumber,
        security_code: PaymentMethodSettingsSecurityCode,
    }
}

crate::model! {
    object PaymentMethodFinancialInstitutions {
        id: crate::Id,
        description: String,
    }
}

crate::model! {
    object PaymentMethodSettingsBin {
        pattern: String,
        exclusion_pattern: String,
        installments_pattern: String,
    }
}

crate::model! {
    object PaymentMethodSettingsCardNumber {
        // The Argentine schema specifies a string, but its example uses a number.
        #[serde(default, deserialize_with = "crate::response_fields::unsigned_count")]
        length: u64,
        validation: String,
    }
}

crate::model! {
    object PaymentMethodSettingsSecurityCode {
        mode: String,
        length: u64,
        card_location: String,
    }
}
