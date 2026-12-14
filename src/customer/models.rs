//! Wire models for Customer. Sensitive fields are redacted in Debug.

use crate::response_fields::{integer_or_text, object, shared_model};

crate::model! {
    Create {
        email: String,
        first_name: String,
        last_name: String,
        phone: Phone,
        identification: Identification,
        default_address: String,
        address: CustomerAddressRequest,
        default_card: String,
        date_registered: String,
        description: String,
    }
}

crate::model! {
    object CustomerResponse {
        required id: crate::Id;
        email: String,
        first_name: String,
        last_name: String,
        #[serde(default, deserialize_with = "object")]
        phone: Phone,
        #[serde(default, deserialize_with = "object")]
        identification: Identification,
        default_address: String,
        address: CustomerDefaultAddress,
        date_registered: String,
        description: String,
        date_created: String,
        date_last_updated: String,
        metadata: serde_json::Value,
        #[serde(default, deserialize_with = "crate::response_fields::integer_or_text")]
        default_card: String,
        #[serde(default, deserialize_with = "embedded_cards")]
        cards: Vec<CustomerCardResponse>,
        addresses: Vec<CustomerDefaultAddress>,
        live_mode: bool,
        status: String,
        user_id: u64,
        merchant_id: u64,
        client_id: u64,
    }
}

// Customer create and search examples use [{}] when card details are unavailable.
// Keep [] distinct. An actual card receipt, even in a mixed list, still needs an ID.
fn embedded_cards<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> Result<Option<Vec<CustomerCardResponse>>, D::Error> {
    use serde::Deserialize;

    let Some(raw) = Option::<Box<serde_json::value::RawValue>>::deserialize(d)? else {
        return Ok(None);
    };
    if raw
        .get()
        .bytes()
        .filter(|b| !b.is_ascii_whitespace())
        .eq("[{}]".bytes())
    {
        return Ok(None);
    }
    serde_json::from_str(raw.get())
        .map(Some)
        .map_err(|_| serde::de::Error::custom("invalid customer cards"))
}

crate::patch! {
    Update {
        email: String,
        first_name: String,
        last_name: String,
        phone: Phone,
        identification: Identification,
        default_address: String,
        address: CustomerAddressRequest,
        default_card: String,
        date_registered: String,
        description: String,
    }
}

crate::model! {
    Search {
        limit: u64,
        offset: u64,
        email: String,
    }
}

crate::model! {
    object CustomerSearchResultsPage {
        results: Vec<CustomerResponse>,
        paging: Paging,
    }
}

crate::model! {
    CreateCard {
        token: String,
        issuer: IssuerRequest,
        payment_method_id: String,
    }
}

crate::model! {
    object CustomerCardResponse {
        required id: crate::Id;
        customer_id: String,
        expiration_month: u64,
        expiration_year: u64,
        #[serde(default, deserialize_with = "crate::response_fields::integer_or_text")]
        first_six_digits: String,
        #[serde(default, deserialize_with = "crate::response_fields::integer_or_text")]
        last_four_digits: String,
        payment_method: CustomerCardPaymentMethod,
        security_code: CustomerCardSecurityCode,
        issuer: CustomerCardIssuer,
        #[serde(default, deserialize_with = "object")]
        cardholder: CustomerCardCardholder,
        date_created: String,
        date_last_updated: String,
        #[serde(default, deserialize_with = "crate::response_fields::integer_or_text")]
        user_id: String,
        live_mode: bool,
        additional_info: AdditionalInfoResponse,
        card_number_id: String,
    }
}

shared_model! {
    Phone {
        area_code: String => "integer_or_text",
        number: String => "integer_or_text",
    }
}

shared_model! {
    Identification {
        #[serde(rename = "type")]
        kind: String,
        number: String => "integer_or_text",
        identification: u64,
    }
}

crate::model! {
    CustomerAddressRequest {
        id: crate::Id,
        zip_code: String,
        street_name: String,
        street_number: u64,
        city: CustomerAddressCity,
    }
}

crate::model! {
    object CustomerDefaultAddress {
        #[serde(default, deserialize_with = "crate::response_fields::empty_as_none")]
        id: crate::Id,
        zip_code: String,
        street_name: String,
        street_number: crate::Id,
        city: Location,
        state: Location,
        country: Location,
        neighborhood: CustomerAddressCity,
        date_created: String,
    }
}

crate::model! {
    object Paging {
        total: u64,
        offset: u64,
        limit: u64,
    }
}

crate::model! {
    CustomerCardPaymentMethod {
        id: crate::Id,
        name: String,
        payment_type_id: String,
        thumbnail: String,
        secure_thumbnail: String,
    }
}

crate::model! {
    CustomerCardSecurityCode {
        length: u64,
        card_location: String,
    }
}

crate::model! {
    CustomerCardIssuer {
        id: u64,
        name: String,
    }
}

shared_model! {
    CustomerCardCardholder {
        name: String,
        identification: Identification => "object",
    }
}

crate::model! {
    CustomerAddressCity {
        name: String,
    }
}

crate::model! {
    AdditionalInfoResponse {
        request_public: String,
        api_client_application: String,
        api_client_scope: String,
    }
}

crate::model! {
    IssuerRequest {
        id: String,
        name: String,
    }
}

crate::model! {
    Location {
        id: String,
        name: String,
    }
}
