use std::{fmt, time::Duration};

/// Stable failure categories. Response bodies and transport errors may contain secrets.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Failure {
    /// The API rejected the request syntax.
    BadRequest,
    /// Credentials are missing or invalid.
    Authentication,
    /// The payment failed.
    Payment,
    /// The caller lacks permission.
    Forbidden,
    /// No resource was found.
    NotFound,
    /// Conflict, including reuse of an idempotency key.
    Conflict,
    /// HTTP 422. The API could not process the request and may have recorded an attempt.
    Validation,
    /// Another operation holds the resource.
    Locked,
    /// A dependency failed.
    Dependency,
    /// Rate limit reached.
    RateLimited,
    /// HTTP 5xx.
    Server,
    /// Other non-success status, including redirects.
    UnexpectedStatus,
    /// Network or TLS failure.
    Connection,
    /// Deadline expired.
    Timeout,
    /// Invalid response or unexpected response shape.
    Decode,
    /// Response exceeded the byte limit.
    TooLarge,
}

impl Failure {
    /// Map an unsuccessful HTTP status to its SDK category.
    pub fn from_status(status: u16) -> Self {
        match status {
            400 => Self::BadRequest,
            401 => Self::Authentication,
            402 => Self::Payment,
            403 => Self::Forbidden,
            404 => Self::NotFound,
            409 => Self::Conflict,
            422 => Self::Validation,
            423 => Self::Locked,
            424 => Self::Dependency,
            429 => Self::RateLimited,
            500..=599 => Self::Server,
            _ => Self::UnexpectedStatus,
        }
    }
}

/// Redacted SDK failure. Never infer the fate of an earlier attempt from a rejection.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// Locally rejected input, before dispatch.
    InvalidInput(&'static str),
    /// Unable to initialize the HTTP transport.
    Configuration,
    /// Failure during dispatch or response handling.
    Request {
        /// Failure class independent of human-readable server messages.
        kind: Failure,
        /// HTTP status, if received.
        status: Option<u16>,
        /// Canonical UUID response identifier, if available.
        request_id: Option<String>,
        /// Server delay for a throttled request, in whole seconds.
        retry_after: Option<Duration>,
        /// Retry-After was present but not a single supported numeric delay.
        invalid_retry_after: bool,
        /// A write may have been applied. Reconcile before acting.
        indeterminate: bool,
    },
}
impl Error {
    /// Whether a dispatched write might have taken effect.
    ///
    /// An HTTP 402 response can accompany a new order with a failed payment.
    /// An HTTP 422 response can leave a failed refund on an existing order.
    /// Reconcile by ID or by the original external reference before another write.
    /// A `false` result cannot rule out effects from an earlier attempt on the same intent.
    pub fn is_indeterminate(&self) -> bool {
        matches!(
            self,
            Self::Request {
                indeterminate: true,
                ..
            }
        )
    }
}
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidInput(reason) => write!(f, "invalid input ({reason})"),
            Self::Configuration => f.write_str("unable to configure HTTP client"),
            Self::Request {
                kind,
                status,
                indeterminate,
                ..
            } => {
                write!(f, "request failed ({kind:?})")?;
                if let Some(status) = status {
                    write!(f, " HTTP {status}")?;
                }
                if *indeterminate {
                    f.write_str(" with indeterminate outcome")?;
                }
                Ok(())
            }
        }
    }
}
impl std::error::Error for Error {}
