//! Narrow response adapters for documented provider placeholders.
//! Inspect the raw JSON so numeric identifiers never pass through a float.

use serde::{Deserialize, Deserializer, de};
use serde_json::value::RawValue;

/// Only an exact empty string means unavailable. For any other token, keep
/// the original field type's validation, including the restrictions on IDs.
pub(crate) fn empty_as_none<'de, D, T>(d: D) -> Result<Option<T>, D::Error>
where
    D: Deserializer<'de>,
    T: de::DeserializeOwned,
{
    let Some(raw) = Option::<Box<RawValue>>::deserialize(d)? else {
        return Ok(None);
    };
    if raw.get() == r#""""# {
        return Ok(None);
    }
    serde_json::from_str(raw.get())
        .map(Some)
        .map_err(|_| de::Error::custom("invalid optional response field"))
}

/// Contact fields and client IDs can arrive as strings or unsigned integers.
pub(crate) fn integer_or_text<'de, D: Deserializer<'de>>(d: D) -> Result<Option<String>, D::Error> {
    text_or_number(d, |s| s.bytes().all(|b| b.is_ascii_digit()))
}

/// Counts documented as both JSON integers and quoted decimal digits.
pub(crate) fn unsigned_count<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> Result<Option<u64>, D::Error> {
    let Some(count) = integer_or_text(d)? else {
        return Ok(None);
    };
    if !count.bytes().all(|b| b.is_ascii_digit()) {
        return Err(serde::de::Error::custom("invalid unsigned count"));
    }
    count.parse().map(Some).map_err(serde::de::Error::custom)
}

/// Shipment coordinates may also be negative or fractional.
pub(crate) fn coordinate<'de, D: Deserializer<'de>>(d: D) -> Result<Option<String>, D::Error> {
    text_or_number(d, |s| {
        s.starts_with(|c: char| c == '-' || c.is_ascii_digit())
    })
}

fn text_or_number<'de, D: Deserializer<'de>>(
    d: D,
    numeric: impl FnOnce(&str) -> bool,
) -> Result<Option<String>, D::Error> {
    let Some(raw) = Option::<Box<RawValue>>::deserialize(d)? else {
        return Ok(None);
    };
    let value = raw.get();
    if value.starts_with('"') {
        serde_json::from_str(value)
            .map(Some)
            .map_err(|_| de::Error::custom("invalid response string"))
    } else if numeric(value) {
        Ok(Some(value.to_owned()))
    } else {
        Err(de::Error::custom("unexpected response field type"))
    }
}

// Create and Update reuse nested response types. Generate a private decoder
// from the same field list so the provider's response placeholders never
// change the accepted inputs of the public request types.
pub(crate) struct Response<T>(pub(crate) T);

macro_rules! shared_model {
    ($name:ident { $($(#[$attr:meta])* $field:ident: $ty:ty $(=> $read:literal)?,)* }) => {
        crate::model! { $name { $($(#[$attr])* $field: $ty,)* } }

        impl<'de> serde::Deserialize<'de> for $crate::response_fields::Response<$name> {
            fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
                #[derive(serde::Deserialize)]
                struct Wire {
                    $(
                        $(#[$attr])*
                        #[serde(default $(, deserialize_with = $read)?)]
                        $field: Option<$ty>,
                    )*
                }
                // Serde also accepts positional arrays for derived structs.
                // A nested child must be an object, even inside an array.
                let raw: Box<serde_json::value::RawValue> = serde::Deserialize::deserialize(d)?;
                if !raw.get().starts_with('{') {
                    return Err(serde::de::Error::custom("expected a response object"));
                }
                let wire: Wire = serde_json::from_str(raw.get())
                    .map_err(|_| serde::de::Error::custom("invalid response object"))?;
                Ok(Self($name { $($field: wire.$field,)* }))
            }
        }
    };
}

pub(crate) use shared_model;

pub(crate) fn object<'de, D, T>(d: D) -> Result<Option<T>, D::Error>
where
    D: Deserializer<'de>,
    Response<T>: Deserialize<'de>,
{
    Ok(Option::<Response<T>>::deserialize(d)?.map(|value| value.0))
}

pub(crate) fn objects<'de, D, T>(d: D) -> Result<Option<Vec<T>>, D::Error>
where
    D: Deserializer<'de>,
    Response<T>: Deserialize<'de>,
{
    Ok(Option::<Vec<Response<T>>>::deserialize(d)?
        .map(|values| values.into_iter().map(|value| value.0).collect()))
}
