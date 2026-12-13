use crate::Error;
use serde::{Deserialize, Deserializer, Serialize, Serializer, de};
use std::{fmt, str::FromStr};

macro_rules! text_type {
    ($(#[$attr:meta])* $name:ident, $check:expr) => {
        $(#[$attr])*
        #[derive(Clone, PartialEq, Eq, Hash, Serialize)]
        #[serde(transparent)]
        pub struct $name(String);
        impl FromStr for $name {
            type Err = Error;
            fn from_str(s:&str)->Result<Self,Error> {
                if ($check)(s) { Ok(Self(s.into())) }
                else { Err(Error::InvalidInput(stringify!($name))) }
            }
        }
        impl $name {
            /// Borrow the original wire representation. Treat it as sensitive.
            pub fn as_str(&self)->&str { &self.0 }
        }
    };
}
fn decimal(s: &str) -> bool {
    let (whole, frac) = s.split_once('.').map_or((s, None), |(a, b)| (a, Some(b)));
    let digits = |v: &str| !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit());
    s.len() <= 128
        && digits(whole)
        && (whole.len() == 1 || !whole.starts_with('0'))
        && frac.is_none_or(digits)
}
text_type!(
    /// Exact, unsigned decimal string for Orders. Scale is preserved, including in equality.
    Amount,
    decimal
);
text_type!(
    /// One nonempty URL segment. Delimiters are encoded when building requests.
    Id,
    |s: &str| !s.trim().is_empty() && !matches!(s, "." | "..") && !s.chars().any(char::is_control)
);
text_type!(
    /// Caller-owned write key. Keep this stable across attempts of the same intent.
    IdempotencyKey,
    |s: &str| (1..=128).contains(&s.len())
        && !matches!(s, "." | "..")
        && s.bytes().all(|b| b.is_ascii_graphic())
);
text_type!(
    /// Three uppercase ASCII letters. Eligibility and scale depend on the product and site.
    Currency,
    |s: &str| s.len() == 3 && s.bytes().all(|b| b.is_ascii_uppercase())
);
crate::redact!(Amount, NumberAmount, Id, IdempotencyKey, Currency);

fn text_or_number<'de, T: FromStr<Err = Error>, D: Deserializer<'de>>(
    d: D,
    integer: bool,
) -> Result<T, D::Error> {
    // Inspect the JSON token before decoding. An object with a serde_json
    // implementation-detail key must never impersonate a scalar.
    let token = Box::<serde_json::value::RawValue>::deserialize(d)?;
    let raw = token.get();
    if raw.starts_with('"') {
        let value =
            serde_json::from_str::<String>(raw).map_err(|_| de::Error::custom("invalid text"))?;
        return value.parse().map_err(de::Error::custom);
    }
    if !raw.starts_with(|c: char| c.is_ascii_digit())
        || (integer && !raw.bytes().all(|b| b.is_ascii_digit()))
    {
        return Err(de::Error::custom("expected text or a nonnegative number"));
    }
    raw.parse().map_err(de::Error::custom)
}
impl Amount {
    /// Convert a validated amount to an integer at the caller's currency scale.
    ///
    /// Returns `None` on overflow or if the wire value has more decimal places
    /// than allowed, even trailing zeroes. Does not round or infer a currency.
    ///
    /// ```
    /// use cobrizo::Amount;
    /// let ars: Amount = "1250.5".parse()?;
    /// assert_eq!(ars.to_minor_units(2), Some(125_050));
    /// assert_eq!(ars.to_minor_units(0), None);
    /// # Ok::<(), cobrizo::Error>(())
    /// ```
    pub fn to_minor_units(&self, scale: u8) -> Option<u64> {
        let (units, fraction) = self.as_str().split_once('.').unwrap_or((self.as_str(), ""));
        let padding = usize::from(scale).checked_sub(fraction.len())?;
        units
            .bytes()
            .chain(fraction.bytes())
            .chain(std::iter::repeat_n(b'0', padding))
            .try_fold(0_u64, |value, digit| {
                value.checked_mul(10)?.checked_add(u64::from(digit - b'0'))
            })
    }
}

impl<'de> Deserialize<'de> for Amount {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        text_or_number(d, false)
    }
}
impl<'de> Deserialize<'de> for Id {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        text_or_number(d, true)
    }
}
impl<'de> Deserialize<'de> for Currency {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        String::deserialize(d)?.parse().map_err(de::Error::custom)
    }
}
/// Exact JSON number for numeric APIs such as Payments. Never passes through a float.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct NumberAmount(Amount);
impl NumberAmount {
    /// Convert to minor units with the same checks as [`Amount::to_minor_units`].
    pub fn to_minor_units(&self, scale: u8) -> Option<u64> {
        self.0.to_minor_units(scale)
    }

    /// Borrow the exact decimal digits.
    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }
}
impl From<Amount> for NumberAmount {
    fn from(a: Amount) -> Self {
        Self(a)
    }
}
impl FromStr for NumberAmount {
    type Err = Error;
    fn from_str(s: &str) -> Result<Self, Error> {
        s.parse().map(Self)
    }
}
impl Serialize for NumberAmount {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        self.as_str()
            .parse::<serde_json::Number>()
            .map_err(serde::ser::Error::custom)?
            .serialize(s)
    }
}
impl<'de> Deserialize<'de> for NumberAmount {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        text_or_number(d, false)
    }
}

/// Update field. Use with `#[serde(skip_serializing_if = "Field::is_omitted")]`.
#[derive(Clone, Default, PartialEq, Eq)]
pub enum Field<T> {
    /// Leave the server value intact.
    #[default]
    Omitted,
    /// Explicitly clear a nullable field.
    Null,
    /// Supply a replacement.
    Value(T),
}
impl<T> Field<T> {
    /// Whether the containing object should skip this key.
    pub fn is_omitted(&self) -> bool {
        matches!(self, Self::Omitted)
    }
}
impl<T> fmt::Debug for Field<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Field([redacted])")
    }
}
impl<T: Serialize> Serialize for Field<T> {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Value(v) => v.serialize(s),
            Self::Null => s.serialize_none(),
            Self::Omitted => Err(serde::ser::Error::custom(
                "omit unset fields on the containing object",
            )),
        }
    }
}
impl<'de, T: Deserialize<'de>> Deserialize<'de> for Field<T> {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Ok(Option::deserialize(d)?.map_or(Self::Null, Self::Value))
    }
}
