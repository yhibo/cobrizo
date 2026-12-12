use std::collections::BTreeMap;

use reqwest::Method;
use serde::{
    Deserialize, Deserializer, Serialize,
    de::{MapAccess, SeqAccess, Visitor, value::MapAccessDeserializer},
};

use super::{Paging, Qr, external_id};
use crate::{Error, Id};

/// Store-local day in the business schedule.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Weekday {
    /// Monday.
    Monday,
    /// Tuesday.
    Tuesday,
    /// Wednesday.
    Wednesday,
    /// Thursday.
    Thursday,
    /// Friday.
    Friday,
    /// Saturday.
    Saturday,
    /// Sunday.
    Sunday,
}

/// One store opening interval in 24-hour local time.
#[derive(Clone, Serialize, Deserialize)]
pub struct Hours {
    /// Opening time formatted as `HH:MM`.
    pub open: String,
    /// Closing time formatted as `HH:MM`.
    pub close: String,
}

/// At most four intervals on any given day.
pub type BusinessHours = BTreeMap<Weekday, Vec<Hours>>;

/// Physical address required by the QR setup guide.
///
/// Use accurate coordinates for the intended store. Never substitute test data
/// for a real fiscal address.
#[derive(Clone, Serialize)]
pub struct Location {
    /// Street number, preserving leading zeroes.
    pub street_number: String,
    /// Street name.
    pub street_name: String,
    /// City or locality.
    pub city_name: String,
    /// Province or state.
    pub state_name: String,
    /// Geographic latitude in degrees.
    pub latitude: f64,
    /// Geographic longitude in degrees.
    pub longitude: f64,
    /// Optional nearby landmark.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reference: Option<String>,
}

impl Location {
    fn validate(&self) -> Result<(), Error> {
        if !(-90.0..=90.0).contains(&self.latitude)
            || !(-180.0..=180.0).contains(&self.longitude)
            || self.city_name.trim().is_empty()
            || self.state_name.trim().is_empty()
        {
            return Err(Error::InvalidInput("invalid store location"));
        }
        Ok(())
    }
}

/// Details of a new store, including an integrator-assigned external ID.
#[derive(Clone, Serialize)]
pub struct StoreRequest {
    /// Public store name.
    pub name: String,
    /// Unique alphanumeric identifier of up to 60 characters.
    pub external_id: String,
    /// Physical address of this branch.
    pub location: Location,
    /// Optional weekly schedule. An empty map is omitted.
    #[serde(skip_serializing_if = "BusinessHours::is_empty")]
    pub business_hours: BusinessHours,
}

/// Store details to replace. Leave unchanged fields unset.
#[derive(Clone, Default, Serialize)]
pub struct StoreUpdate {
    /// Replacement public name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Replacement unique integrator ID.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub external_id: Option<String>,
    /// Replacement physical address.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub location: Option<Location>,
    /// Replacement weekly schedule.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub business_hours: Option<BusinessHours>,
}

fn valid_time(time: &str) -> bool {
    matches!(
        time.as_bytes(),
        [b'0'..=b'1', b'0'..=b'9', b':', b'0'..=b'5', b'0'..=b'9']
            | [b'2', b'0'..=b'3', b':', b'0'..=b'5', b'0'..=b'9']
    )
}

fn validate_store(
    name: Option<&str>,
    external: Option<&str>,
    location: Option<&Location>,
    schedule: Option<&BusinessHours>,
) -> Result<(), Error> {
    if name.is_none() && external.is_none() && location.is_none() && schedule.is_none() {
        return Err(Error::InvalidInput("empty store update"));
    }
    if name.is_some_and(|s| s.trim().is_empty()) || external.is_some_and(|s| !external_id(s, 60)) {
        return Err(Error::InvalidInput("invalid store name or external ID"));
    }
    if let Some(address) = location {
        address.validate()?;
    }
    if let Some(days) = schedule {
        for hours in days.values() {
            if hours.len() > 4
                || hours
                    .iter()
                    .any(|h| !valid_time(&h.open) || !valid_time(&h.close))
            {
                return Err(Error::InvalidInput("invalid store hours"));
            }
        }
    }
    Ok(())
}

/// Store as returned by Mercado Pago.
#[derive(Clone, Deserialize)]
#[non_exhaustive]
pub struct Store {
    /// Provider ID for register assignment and store management.
    pub id: Id,
    /// Public name, if included.
    pub name: Option<String>,
    /// Integrator ID.
    pub external_id: Option<String>,
    /// Creation timestamp returned by creation and some updates.
    pub date_created: Option<String>,
    /// Alternate timestamp returned by searches, reads and some updates.
    pub date_creation: Option<String>,
    /// Operating times by weekday.
    pub business_hours: Option<BusinessHours>,
    /// Location as formatted by the provider.
    pub location: Option<StoreLocation>,
}

impl Store {
    /// Prefer `date_created` when both timestamp fields are returned.
    pub fn created_at(&self) -> Option<&str> {
        self.date_created
            .as_deref()
            .or(self.date_creation.as_deref())
    }
}

/// Server-formatted address accompanying a store.
#[derive(Clone, Deserialize)]
#[non_exhaustive]
pub struct StoreLocation {
    /// Single-line postal address.
    pub address_line: Option<String>,
    /// Nearby landmark.
    pub reference: Option<String>,
    /// Geographic latitude.
    pub latitude: Option<f64>,
    /// Geographic longitude.
    pub longitude: Option<f64>,
}

/// One store result page.
#[derive(Clone, Deserialize)]
#[non_exhaustive]
pub struct Stores {
    /// Metadata supplied for this search.
    pub paging: Paging,
    /// Stores matching the query.
    pub results: Vec<Store>,
}

// The reference example wraps one page in an array. OpenAPI specifies the object.
// Decode directly from the stream so decimal coordinates retain their number
// representation even with serde_json's arbitrary_precision feature enabled.
struct Page(Stores);

impl<'de> Deserialize<'de> for Page {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct PageVisitor;
        impl<'de> Visitor<'de> for PageVisitor {
            type Value = Page;
            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("one store result page")
            }

            fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<Page, A::Error> {
                Stores::deserialize(MapAccessDeserializer::new(map)).map(Page)
            }

            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Page, A::Error> {
                let page = seq
                    .next_element()?
                    .ok_or_else(|| serde::de::Error::invalid_length(0, &self))?;
                if seq.next_element::<serde::de::IgnoredAny>()?.is_some() {
                    return Err(serde::de::Error::invalid_length(2, &self));
                }
                Ok(Page(page))
            }
        }
        deserializer.deserialize_any(PageVisitor)
    }
}

/// Receipt returned by a successful store deletion.
#[derive(Clone, Deserialize)]
#[non_exhaustive]
pub struct DeletedStore {
    /// Deleted store ID.
    pub store: Id,
    /// User responsible for deletion.
    pub user: Id,
}

crate::redact!(
    Hours,
    Location,
    StoreRequest,
    StoreUpdate,
    Store,
    StoreLocation,
    Stores,
    DeletedStore
);

impl Qr<'_> {
    /// Register a physical store for one seller. No idempotency header is documented.
    ///
    /// # Errors
    ///
    /// Returns validation, transport, provider or response errors.
    pub async fn create_store(&self, user: &Id, request: &StoreRequest) -> Result<Store, Error> {
        validate_store(
            Some(&request.name),
            Some(&request.external_id),
            Some(&request.location),
            Some(&request.business_hours),
        )?;
        self.0
            .send(
                Method::POST,
                &["users", user.as_str(), "stores"],
                None::<&()>,
                Some(request),
                None,
            )
            .await
    }

    /// Retrieve a store using its provider-assigned identifier.
    ///
    /// # Errors
    ///
    /// Returns transport, provider or response errors.
    pub async fn get_store(&self, store: &Id) -> Result<Store, Error> {
        self.0
            .send(
                Method::GET,
                &["stores", store.as_str()],
                None::<&()>,
                None::<&()>,
                None,
            )
            .await
    }

    /// Search one seller's stores, optionally by integrator ID.
    ///
    /// # Errors
    ///
    /// Returns transport, provider or response errors.
    pub async fn search_stores(
        &self,
        user: &Id,
        external_id: Option<&str>,
    ) -> Result<Stores, Error> {
        let query = external_id.map(|s| [("external_id", s)]);
        let Page(stores) = self
            .0
            .send(
                Method::GET,
                &["users", user.as_str(), "stores", "search"],
                query.as_ref(),
                None::<&()>,
                None,
            )
            .await?;
        Ok(stores)
    }

    /// Update a store owned by the given seller.
    ///
    /// # Errors
    ///
    /// Returns validation, transport, provider or response errors.
    pub async fn update_store(
        &self,
        user: &Id,
        store: &Id,
        update: &StoreUpdate,
    ) -> Result<Store, Error> {
        validate_store(
            update.name.as_deref(),
            update.external_id.as_deref(),
            update.location.as_ref(),
            update.business_hours.as_ref(),
        )?;
        self.0
            .send(
                Method::PUT,
                &["users", user.as_str(), "stores", store.as_str()],
                None::<&()>,
                Some(update),
                None,
            )
            .await
    }

    /// Delete a store by its provider ID and owning user ID.
    ///
    /// # Errors
    ///
    /// Returns transport, provider or response errors.
    pub async fn delete_store(&self, user: &Id, store: &Id) -> Result<DeletedStore, Error> {
        self.0
            .send(
                Method::DELETE,
                &["users", user.as_str(), "stores", store.as_str()],
                None::<&()>,
                None::<&()>,
                None,
            )
            .await
    }
}
