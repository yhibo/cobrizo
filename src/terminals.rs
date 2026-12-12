//! Point terminal configuration and print actions.
//!
//! Terminal setup can change operation of a physical device. Print actions can
//! consume paper. Neither operation is part of QR Orders or a payment simulation.
//! Use an independently confirmed test context before contacting the service.

use std::collections::HashSet;

use base64::{Engine, engine::general_purpose::STANDARD};
use reqwest::Method;
use serde::{Deserialize, Serialize};

use crate::{Client, Error, Id, IdempotencyKey};

/// Terminal operations on a shared connection pool.
#[derive(Debug, Clone, Copy)]
pub struct Api<'a>(&'a Client);

impl Client {
    /// Access the current Point terminal API.
    pub fn terminals(&self) -> Api<'_> {
        Api(self)
    }
}

/// Filters for active hardware associated with the authenticated account.
#[derive(Clone, Default, Serialize)]
pub struct List {
    /// Page size, from 1 to 50.
    pub limit: Option<u8>,
    /// Number of terminals to skip.
    pub offset: Option<u64>,
    /// Store assigned to the terminal.
    pub store_id: Option<Id>,
    /// Register assigned to the terminal.
    pub pos_id: Option<Id>,
}

/// Point operating mode for setup. Returned modes remain open to new values.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Mode {
    /// Integrated service with an attendant.
    Pdv,
    /// Independent manual operation.
    Standalone,
    /// Integrated kiosk mode. This can disable manual operation and device menus.
    SelfService,
}

/// One requested configuration change within a batch.
#[derive(Clone, Serialize)]
pub struct Setup {
    /// Exact terminal identifier as returned by [Api::list].
    pub id: Id,
    /// Mode to apply.
    pub operating_mode: Mode,
}

/// One active or updated Point terminal.
#[derive(Clone, Deserialize)]
#[non_exhaustive]
pub struct Terminal {
    /// Opaque model and serial identifier.
    pub id: Id,
    /// Provider register ID, where supplied.
    pub pos_id: Option<Id>,
    /// Provider store ID, where supplied.
    pub store_id: Option<Id>,
    /// Merchant register ID, where supplied.
    pub external_pos_id: Option<String>,
    /// Current mode, including unrecognized provider values.
    pub operating_mode: String,
    /// Optional availability status.
    pub status: Option<String>,
}

/// A batch returned by a list or setup request.
#[derive(Clone, Deserialize)]
#[non_exhaustive]
pub struct Terminals {
    /// Only the terminals returned by the server are represented.
    pub terminals: Vec<Terminal>,
}

/// Pagination metadata returned by the terminal service.
#[derive(Clone, Copy, Deserialize)]
#[non_exhaustive]
pub struct Paging {
    /// Total matching terminals.
    pub total: u64,
    /// Number skipped.
    pub offset: u64,
    /// Requested page size.
    pub limit: u64,
}

/// A page of active devices.
#[derive(Clone, Deserialize)]
#[non_exhaustive]
pub struct Page {
    /// Terminals in this response.
    pub data: Terminals,
    /// Paging information when supplied.
    pub paging: Option<Paging>,
}

/// A print action targeting one specific terminal.
#[derive(Clone, Serialize)]
pub struct Print {
    #[serde(rename = "type")]
    kind: &'static str,
    external_reference: String,
    config: Config,
    content: String,
}

/// Configuration returned for a terminal action.
#[derive(Clone, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Config {
    /// Target Point terminal.
    pub point: Target,
}

/// Destination and format of a print action.
#[derive(Clone, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Target {
    /// Exact ID of the printing device.
    pub terminal_id: Id,
    /// Provider-defined format, e.g. `image` or `custom`.
    pub subtype: String,
}

/// Current snapshot of a terminal action.
#[derive(Clone, Deserialize)]
#[non_exhaustive]
pub struct Action {
    /// Use this ID for lookup and cancellation.
    pub id: Id,
    /// Processing state. Preserve future status values.
    pub status: String,
    /// Action type, where returned.
    #[serde(rename = "type")]
    pub kind: Option<String>,
    /// Integrator reference for reconciliation.
    pub external_reference: Option<String>,
    /// Terminal and format assigned by the service.
    pub config: Option<Config>,
    /// Provider creation time.
    #[serde(alias = "date_created")]
    pub created_date: Option<String>,
}

crate::redact!(
    List, Setup, Terminal, Terminals, Paging, Page, Print, Config, Target, Action
);

impl Print {
    fn new(
        terminal_id: Id,
        reference: &str,
        subtype: &str,
        content: String,
    ) -> Result<Self, Error> {
        if !(1..=64).contains(&reference.len())
            || !reference
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
        {
            return Err(Error::InvalidInput("invalid print reference"));
        }
        Ok(Self {
            kind: "print",
            external_reference: reference.into(),
            config: Config {
                point: Target {
                    terminal_id,
                    subtype: subtype.into(),
                },
            },
            content,
        })
    }

    /// Build a tagged Point receipt. The caller is responsible for layout and balanced tags.
    ///
    /// # Errors
    ///
    /// Rejects invalid references, text outside 100–4096 characters and content
    /// without any supported formatting tag.
    pub fn custom(terminal_id: Id, reference: &str, content: &str) -> Result<Self, Error> {
        const TAGS: [&str; 8] = [
            "{b}", "{w}", "{s}", "{br}", "{left}", "{center}", "{qr}", "{pdf417}",
        ];
        if !(100..=4096).contains(&content.chars().count())
            || !TAGS.iter().any(|tag| content.contains(tag))
        {
            return Err(Error::InvalidInput("invalid custom print content"));
        }
        Self::new(terminal_id, reference, "custom", content.into())
    }

    /// Encode PNG or JPEG bytes as Base64. The caller supplies a valid image.
    ///
    /// # Errors
    ///
    /// Rejects an invalid reference, unknown image header or more than 1,000,000 input
    /// bytes. This check does not decode or verify the complete image.
    pub fn image(terminal_id: Id, reference: &str, image: &[u8]) -> Result<Self, Error> {
        if image.len() > 1_000_000
            || !(image.starts_with(b"\x89PNG\r\n\x1a\n") || image.starts_with(b"\xff\xd8\xff"))
        {
            return Err(Error::InvalidInput("invalid print image format or size"));
        }
        Self::new(terminal_id, reference, "image", STANDARD.encode(image))
    }
}

impl Api<'_> {
    /// Retrieve a filtered page of terminals.
    ///
    /// # Errors
    ///
    /// Rejects invalid limits and returns redacted transport, provider or response errors.
    pub async fn list(&self, filters: &List) -> Result<Page, Error> {
        if filters.limit.is_some_and(|n| !(1..=50).contains(&n)) {
            return Err(Error::InvalidInput("invalid terminal page size"));
        }
        self.0
            .send(
                Method::GET,
                &["terminals", "v1", "list"],
                Some(filters),
                None::<&()>,
                None,
            )
            .await
    }

    /// Change device modes. Compare returned IDs and modes with every requested change.
    ///
    /// # Errors
    ///
    /// Rejects empty batches and repeated IDs. After an ambiguous failure,
    /// retrieve current modes before any further change.
    pub async fn setup(&self, changes: &[Setup]) -> Result<Terminals, Error> {
        #[derive(Serialize)]
        struct Request<'a> {
            terminals: &'a [Setup],
        }
        let mut ids = HashSet::new();
        if changes.is_empty() || changes.iter().any(|s| !ids.insert(&s.id)) {
            return Err(Error::InvalidInput("empty or duplicate terminal setup"));
        }
        self.0
            .send(
                Method::PATCH,
                &["terminals", "v1", "setup"],
                None::<&()>,
                Some(&Request { terminals: changes }),
                None,
            )
            .await
    }

    /// Submit a single print action with its own persisted key.
    ///
    /// # Errors
    ///
    /// Returns redacted transport, provider or response errors.
    pub async fn create_action(
        &self,
        action: &Print,
        key: &IdempotencyKey,
    ) -> Result<Action, Error> {
        self.0
            .send(
                Method::POST,
                &["terminals", "v1", "actions"],
                None::<&()>,
                Some(action),
                Some(key),
            )
            .await
    }

    /// Retrieve action status. A completed print says nothing about payment status.
    ///
    /// # Errors
    ///
    /// Returns redacted transport, provider or response errors.
    pub async fn get_action(&self, action: &Id) -> Result<Action, Error> {
        self.0
            .send(
                Method::GET,
                &["terminals", "v1", "actions", action.as_str()],
                None::<&()>,
                None::<&()>,
                None,
            )
            .await
    }

    /// Cancel a pending action while it is still in the `created` state.
    ///
    /// # Errors
    ///
    /// Returns redacted transport, response or provider errors, including state conflicts.
    pub async fn cancel_action(&self, action: &Id, key: &IdempotencyKey) -> Result<(), Error> {
        self.0
            .send(
                Method::POST,
                &["terminals", "v1", "actions", action.as_str(), "cancel"],
                None::<&()>,
                None::<&()>,
                Some(key),
            )
            .await
    }
}
