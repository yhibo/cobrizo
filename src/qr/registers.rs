use reqwest::Method;
use serde::{Deserialize, Serialize, Serializer};

use super::{Paging, Qr, external_id};
use crate::{Error, Id, IdempotencyKey};

/// A store assignment or filter. Send only one identifier to avoid conflicting IDs.
#[derive(Clone, Serialize)]
pub enum StoreRef {
    /// Store ID assigned by the service.
    #[serde(rename = "store_id")]
    Id(Id),
    /// Store ID assigned by the integrator.
    #[serde(rename = "external_store_id")]
    External(String),
}

impl StoreRef {
    fn validate(&self) -> Result<(), Error> {
        let valid = match self {
            Self::Id(id) => {
                id.as_str().len() <= 20 && id.as_str().bytes().all(|b| b.is_ascii_digit())
            }
            Self::External(id) => external_id(id, 60),
        };
        if !valid {
            return Err(Error::InvalidInput("invalid store ID"));
        }
        Ok(())
    }
}

/// Register operation mode, distinct from the presentation mode of an order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum OperatingMode {
    /// Attended and integrated with the merchant's system.
    Pdv,
    /// Fixed QR code without order integration.
    Standalone,
    /// Provider-enabled unattended integration requiring an HTTPS callback.
    Unattended,
    /// Restricted Argentine fuel station flow requiring an HTTPS callback.
    SelfService,
}

/// New or replacement register settings.
#[derive(Clone, Serialize)]
pub struct RegisterSetup {
    /// Mode used when the code is scanned.
    pub operating_mode: OperatingMode,
    /// Local category code where applicable.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub category: Option<u32>,
    /// HTTPS integrator callback for provider-enabled unattended modes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
}

impl RegisterSetup {
    /// Start with a mode. Supply category and URL if the mode requires them.
    pub fn new(operating_mode: OperatingMode) -> Self {
        Self {
            operating_mode,
            category: None,
            url: None,
        }
    }

    fn validate(&self) -> Result<(), Error> {
        let requires_url = matches!(
            self.operating_mode,
            OperatingMode::Unattended | OperatingMode::SelfService
        );
        if requires_url != self.url.is_some()
            || self.url.as_ref().is_some_and(|url| {
                url.len() > 200
                    || !url.starts_with("https://")
                    || url::Url::parse(url).map_or(true, |parsed| {
                        parsed.host_str().is_none()
                            || !parsed.username().is_empty()
                            || parsed.password().is_some()
                    })
            })
        {
            return Err(Error::InvalidInput("invalid register callback URL"));
        }
        if (self.operating_mode == OperatingMode::Standalone && self.category.is_some())
            || (self.operating_mode == OperatingMode::SelfService && self.category != Some(473000))
        {
            return Err(Error::InvalidInput("invalid register category"));
        }
        Ok(())
    }
}

fn config<S: Serializer>(setup: &RegisterSetup, s: S) -> Result<S::Ok, S::Error> {
    #[derive(Serialize)]
    struct Config<'a> {
        qr: &'a RegisterSetup,
    }
    Config { qr: setup }.serialize(s)
}

fn optional_config<S: Serializer>(setup: &Option<RegisterSetup>, s: S) -> Result<S::Ok, S::Error> {
    match setup {
        Some(setup) => config(setup, s),
        None => s.serialize_none(),
    }
}

/// Register creation request for POS v2.
#[derive(Clone, Serialize)]
pub struct RegisterRequest {
    /// Owning store.
    #[serde(flatten)]
    pub store: StoreRef,
    /// Required by QR order creation. Unique within the seller's registers.
    pub external_id: String,
    /// Optional public name. The service defaults it to the external ID.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Operating mode, category and conditional callback.
    #[serde(serialize_with = "config")]
    pub config: RegisterSetup,
}

impl RegisterRequest {
    /// Associate a register with a store. Select [OperatingMode::Pdv] for attended QR orders.
    pub fn new(store: StoreRef, external_id: impl Into<String>, mode: OperatingMode) -> Self {
        Self {
            store,
            external_id: external_id.into(),
            name: None,
            config: RegisterSetup::new(mode),
        }
    }
}

/// POS v2 patch. Unset optional fields are omitted.
#[derive(Clone, Serialize)]
pub struct RegisterUpdate {
    /// Store assignment after the patch.
    #[serde(flatten)]
    pub store: StoreRef,
    /// New public name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// New integrator ID.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub external_id: Option<String>,
    /// Replacement QR settings.
    #[serde(
        skip_serializing_if = "Option::is_none",
        serialize_with = "optional_config"
    )]
    pub config: Option<RegisterSetup>,
}

impl RegisterUpdate {
    /// Supply the store that will own the updated register.
    pub fn new(store: StoreRef) -> Self {
        Self {
            store,
            name: None,
            external_id: None,
            config: None,
        }
    }
}

/// POS v2 search filters. An empty search uses server pagination defaults.
#[derive(Clone, Default, Serialize)]
pub struct RegisterSearch {
    /// Integrator-assigned register ID.
    pub external_id: Option<String>,
    /// Filter by exactly one store reference.
    #[serde(flatten)]
    pub store: Option<StoreRef>,
    /// Filter by local category.
    pub category: Option<u32>,
    /// Number of rows to skip.
    pub offset: Option<u64>,
    /// Page size between one and thirty.
    pub limit: Option<u8>,
}

fn validate_key(key: &IdempotencyKey) -> Result<(), Error> {
    if key.as_str().len() > 64 {
        return Err(Error::InvalidInput("POS v2 key exceeds 64 characters"));
    }
    Ok(())
}

fn validate_register(
    store: &StoreRef,
    name: Option<&str>,
    external: Option<&str>,
    setup: Option<&RegisterSetup>,
    key: &IdempotencyKey,
) -> Result<(), Error> {
    validate_key(key)?;
    store.validate()?;
    if name.is_some_and(|s| {
        s.is_empty()
            || s.trim() != s
            || s.chars().count() > 45
            || !s
                .chars()
                .all(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_'))
    }) {
        return Err(Error::InvalidInput("invalid register name"));
    }
    if external.is_some_and(|s| !external_id(s, 40)) {
        return Err(Error::InvalidInput("invalid register external ID"));
    }
    if let Some(setup) = setup {
        setup.validate()?;
    }
    Ok(())
}

receipt! {
    /// One register, identified by its provider ID.
    #[derive(Clone)]
    #[non_exhaustive]
    pub struct Register {
        /// Use this provider ID for reads, updates and deletion.
        pub id: Id,
        /// Display name.
        pub name: Option<String>,
        /// Availability, retaining future states.
        pub status: Option<String>,
        /// Owning user.
        pub user_id: Option<Id>,
        /// Store ID from the server.
        pub store_id: Option<Id>,
        /// Integrator-assigned store ID.
        pub external_store_id: Option<String>,
        /// Use this identifier to assign a QR order.
        pub external_id: Option<String>,
        /// Creation time.
        pub date_created: Option<String>,
        /// Last change time.
        pub date_last_updated: Option<String>,
        /// Server-reported QR configuration.
        pub config: Option<RegisterConfig>,
        /// Reusable code for static and hybrid orders.
        pub qr_response: Option<StaticQr>,
    }
}

/// Settings returned by POS v2.
#[derive(Clone, Deserialize)]
#[non_exhaustive]
pub struct RegisterConfig {
    /// QR settings.
    pub qr: RegisterQr,
}

/// Server-reported register configuration.
#[derive(Clone, Deserialize)]
#[non_exhaustive]
pub struct RegisterQr {
    /// Provider mode, preserving unrecognized names.
    pub operating_mode: Option<String>,
    /// Local category code.
    pub category: Option<u32>,
    /// Integrator callback for applicable modes.
    pub url: Option<String>,
}

receipt! {
    /// Reusable code attached to a register. Never log its payload or asset URLs.
    #[derive(Clone)]
    #[non_exhaustive]
    pub struct StaticQr {
        /// Provider code identifier.
        pub uuid: Option<String>,
        /// Image URL.
        pub image: Option<String>,
        /// Printable document URL.
        pub template_document: Option<String>,
        /// Printable image URL.
        pub template_image: Option<String>,
        /// Exact raw payload for encoding.
        pub qr_code: Option<String>,
    }
}

/// One POS v2 result page.
#[derive(Clone, Deserialize)]
#[non_exhaustive]
pub struct Registers {
    /// Search metadata.
    pub paging: Paging,
    /// Registers matching the query.
    pub data: Vec<Register>,
}

crate::redact!(
    StoreRef,
    RegisterSetup,
    RegisterRequest,
    RegisterUpdate,
    RegisterSearch,
    Register,
    RegisterConfig,
    RegisterQr,
    StaticQr,
    Registers
);

impl Qr<'_> {
    /// Create a register under one existing store.
    ///
    /// # Errors
    ///
    /// Returns validation, transport, provider or response errors.
    pub async fn create_register(
        &self,
        request: &RegisterRequest,
        key: &IdempotencyKey,
    ) -> Result<Register, Error> {
        validate_register(
            &request.store,
            request.name.as_deref(),
            Some(&request.external_id),
            Some(&request.config),
            key,
        )?;
        self.0
            .send(
                Method::POST,
                &["v2", "pos"],
                None::<&()>,
                Some(request),
                Some(key),
            )
            .await
    }

    /// Read a register using its provider ID.
    ///
    /// # Errors
    ///
    /// Returns transport, provider or response errors.
    pub async fn get_register(&self, register: &Id) -> Result<Register, Error> {
        self.0
            .send(
                Method::GET,
                &["v2", "pos", register.as_str()],
                None::<&()>,
                None::<&()>,
                None,
            )
            .await
    }

    /// Retrieve a page of registers belonging to the authenticated seller.
    ///
    /// # Errors
    ///
    /// Returns validation, transport, provider or response errors.
    pub async fn search_registers(&self, search: &RegisterSearch) -> Result<Registers, Error> {
        if search.limit.is_some_and(|n| !(1..=30).contains(&n)) {
            return Err(Error::InvalidInput("invalid register search limit"));
        }
        if let Some(store) = &search.store {
            store.validate()?;
        }
        self.0
            .send(Method::GET, &["v2", "pos"], Some(search), None::<&()>, None)
            .await
    }

    /// Apply a POS v2 patch without overwriting omitted fields.
    ///
    /// # Errors
    ///
    /// Returns validation, transport, provider or response errors.
    pub async fn update_register(
        &self,
        register: &Id,
        update: &RegisterUpdate,
        key: &IdempotencyKey,
    ) -> Result<Register, Error> {
        validate_register(
            &update.store,
            update.name.as_deref(),
            update.external_id.as_deref(),
            update.config.as_ref(),
            key,
        )?;
        self.0
            .send(
                Method::PATCH,
                &["v2", "pos", register.as_str()],
                None::<&()>,
                Some(update),
                Some(key),
            )
            .await
    }

    /// Delete a register with a dedicated key. Replays may return 200 instead of 204.
    ///
    /// # Errors
    ///
    /// Returns validation, transport, provider or response errors.
    pub async fn delete_register(&self, register: &Id, key: &IdempotencyKey) -> Result<(), Error> {
        validate_key(key)?;
        self.0
            .send(
                Method::DELETE,
                &["v2", "pos", register.as_str()],
                None::<&()>,
                None::<&()>,
                Some(key),
            )
            .await
    }
}
