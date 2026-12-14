use crate::{Error, Failure, IdempotencyKey, ReadRetry};
use reqwest::{
    Method, Url,
    header::{AUTHORIZATION, CONTENT_TYPE, HeaderMap, HeaderValue},
};
use serde::{Serialize, de::DeserializeOwned};
use std::sync::Arc;
use std::{net::SocketAddr, time::Duration};

const API: &str = "https://api.mercadopago.com";
const BODY_LIMIT: usize = 8 * 1024 * 1024;
const DEFAULT_TIMEOUT: Duration = Duration::from_secs(10);

/// Safe subset of response metadata, including for 204 replies.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct ResponseInfo {
    /// HTTP response status.
    pub status: u16,
    /// Provider UUID, if present and well formed.
    pub request_id: Option<String>,
    /// Rate-limit hint in whole seconds.
    pub retry_after: Option<Duration>,
}
type Observer = Arc<dyn Fn(&ResponseInfo) + Send + Sync>;

/// Overrides applied to a new view of a shared connection pool.
#[derive(Default, Clone)]
pub struct Options {
    /// Timeout for the entire attempt, including response bytes (up to five minutes).
    pub timeout: Option<Duration>,
    /// Integration platform identifier.
    pub platform_id: Option<String>,
    /// Marketplace integrator identifier.
    pub integrator_id: Option<String>,
    /// Corporation identifier.
    pub corporation_id: Option<String>,
    /// Device session identifier.
    pub meli_session_id: Option<String>,
    /// Response nodes requested through `X-Expand-Response-Nodes`.
    /// For [recurring charges](https://www.mercadopago.com.ar/developers/es/docs/automatic-payments/recurring-charges),
    /// use `gateway.reference` to request the card network identifiers.
    pub expand_response_nodes: Option<String>,
    /// Validation mode for card operations.
    pub card_validation: Option<String>,
    /// Request a test token where supported. This cannot switch an account to sandbox.
    pub test_token: Option<bool>,
    /// Apply a bounded read retry policy to this view.
    pub read_retry: Option<ReadRetry>,
    /// Observe status and sanitized metadata once per HTTP response, before decoding.
    pub on_response: Option<Observer>,
}

/// A pooled client. Clones share connections and own their request settings.
#[derive(Clone)]
pub struct Client {
    http: reqwest::Client,
    base: Url,
    headers: HeaderMap,
    timeout: Duration,
    read_retry: ReadRetry,
    on_response: Option<Observer>,
}
crate::redact!(Client, Options);

pub(crate) fn valid_token(value: &str) -> bool {
    !value.is_empty() && value.bytes().all(|b| b.is_ascii_graphic())
}

fn sensitive(value: &str) -> Result<HeaderValue, Error> {
    let mut h = HeaderValue::from_str(value).map_err(|_| Error::InvalidInput("invalid header"))?;
    h.set_sensitive(true);
    Ok(h)
}
impl Client {
    /// Connect to the shared Mercado Pago API. The credential controls the environment.
    /// # Errors
    /// Rejects malformed credentials and transport initialization failures.
    pub fn new(access_token: &str) -> Result<Self, Error> {
        if !valid_token(access_token) {
            return Err(Error::InvalidInput("invalid access token"));
        }
        Self::build(API, Some(access_token))
    }

    /// Connect exclusively to a local fixture server with a fixed synthetic credential.
    /// # Errors
    /// Rejects non-loopback addresses or transport initialization failures.
    pub fn loopback(addr: SocketAddr) -> Result<Self, Error> {
        if !addr.ip().is_loopback() {
            return Err(Error::InvalidInput("expected a loopback address"));
        }
        Self::build(&format!("http://{addr}"), Some("fixture"))
    }

    pub(crate) fn unauthenticated() -> Result<Self, Error> {
        Self::build(API, None)
    }

    pub(crate) fn allow_terminal_cancel(&self) -> Self {
        let mut client = self.clone();
        client.headers.insert(
            "x-allow-cancelable-status",
            HeaderValue::from_static("at_terminal"),
        );
        client
    }

    pub(crate) fn for_chargeback_seller(&self, seller_id: std::num::NonZeroU64) -> Self {
        let mut client = self.clone();
        let mut header = HeaderValue::from(seller_id.get());
        header.set_sensitive(true);
        client.headers.insert("x-caller-id", header);
        client
    }

    fn build(base: &str, access_token: Option<&str>) -> Result<Self, Error> {
        let provider = rustls::crypto::aws_lc_rs::default_provider();
        let roots =
            rustls::RootCertStore::from_iter(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
        let tls = rustls::ClientConfig::builder_with_provider(provider.into())
            .with_safe_default_protocol_versions()
            .map_err(|_| Error::Configuration)?
            .with_root_certificates(roots)
            .with_no_client_auth();
        let http = reqwest::Client::builder()
            .tls_backend_preconfigured(tls)
            .redirect(reqwest::redirect::Policy::none())
            .retry(reqwest::retry::never())
            .no_proxy()
            .connect_timeout(Duration::from_secs(10))
            .user_agent(concat!("cobrizo/", env!("CARGO_PKG_VERSION")))
            .build()
            .map_err(|_| Error::Configuration)?;
        let mut headers = HeaderMap::new();
        if let Some(token) = access_token {
            headers.insert(AUTHORIZATION, sensitive(&format!("Bearer {token}"))?);
        }
        headers.insert("accept", HeaderValue::from_static("application/json"));
        headers.insert(
            CONTENT_TYPE,
            HeaderValue::from_static("application/json; charset=UTF-8"),
        );
        Ok(Self {
            http,
            base: Url::parse(base).map_err(|_| Error::Configuration)?,
            headers,
            timeout: DEFAULT_TIMEOUT,
            read_retry: ReadRetry::default(),
            on_response: None,
        })
    }

    /// Create an isolated client view without mutating the parent.
    /// # Errors
    /// Rejects invalid header values and deadlines outside the supported range.
    pub fn with_options(&self, options: Options) -> Result<Self, Error> {
        let mut view = self.clone();
        if let Some(policy) = options.read_retry {
            policy.validate()?;
            view.read_retry = policy;
        }
        if options.on_response.is_some() {
            view.on_response = options.on_response;
        }
        if let Some(timeout) = options.timeout {
            if timeout.is_zero() || timeout > Duration::from_secs(300) {
                return Err(Error::InvalidInput("invalid timeout"));
            }
            view.timeout = timeout;
        }
        for (name, value) in [
            ("x-platform-id", options.platform_id),
            ("x-integrator-id", options.integrator_id),
            ("x-corporation-id", options.corporation_id),
            ("x-meli-session-id", options.meli_session_id),
            ("x-expand-response-nodes", options.expand_response_nodes),
            ("x-card-validation", options.card_validation),
        ] {
            if let Some(v) = value {
                view.headers.insert(name, sensitive(&v)?);
            }
        }
        if let Some(test) = options.test_token {
            if test {
                view.headers
                    .insert("x-test-token", HeaderValue::from_static("true"));
            } else {
                view.headers.remove("x-test-token");
            }
        }
        Ok(view)
    }

    pub(crate) async fn send<T: DeserializeOwned>(
        &self,
        method: Method,
        path: &[&str],
        query: Option<&impl Serialize>,
        body: Option<&impl Serialize>,
        key: Option<&IdempotencyKey>,
    ) -> Result<T, Error> {
        let mut url = self.base.clone();
        url.path_segments_mut()
            .map_err(|_| Error::Configuration)?
            .extend(path);
        let write = method != Method::GET;
        let mut request = self
            .http
            .request(method, url)
            .headers(self.headers.clone())
            .timeout(self.timeout);
        if let Some(q) = query {
            request = request.query(q);
        }
        if let Some(k) = key {
            request = request.header("x-idempotency-key", sensitive(k.as_str())?);
        }
        if let Some(b) = body {
            let bytes =
                serde_json::to_vec(b).map_err(|_| Error::InvalidInput("cannot encode request"))?;
            request = request.body(bytes);
        }
        let mut request = request
            .build()
            .map_err(|_| Error::InvalidInput("cannot build request"))?;
        if path == ["oauth", "token"] {
            request.headers_mut().remove(AUTHORIZATION);
        }
        if request.url().query() == Some("") {
            request.url_mut().set_query(None);
        }
        let point_event = matches!(path, ["v1", "orders", _, "events"]);
        if write || self.read_retry.max_retries == 0 {
            return self.execute(request, write, point_event).await;
        }
        let mut attempt = 0;
        loop {
            let read = request.try_clone().ok_or(Error::Configuration)?;
            match self.execute(read, false, false).await {
                Ok(response) => return Ok(response),
                Err(error) => {
                    let Some(delay) = self.read_retry.delay(attempt, &error) else {
                        return Err(error);
                    };
                    tokio::time::sleep(delay).await;
                    attempt += 1;
                }
            }
        }
    }

    async fn execute<T: DeserializeOwned>(
        &self,
        request: reqwest::Request,
        write: bool,
        point_event: bool,
    ) -> Result<T, Error> {
        let mut response = self
            .http
            .execute(request)
            .await
            .map_err(|e| Error::Request {
                kind: if e.is_timeout() {
                    Failure::Timeout
                } else {
                    Failure::Connection
                },
                status: None,
                request_id: None,
                retry_after: None,
                invalid_retry_after: false,
                indeterminate: write,
            })?;
        let status = response.status().as_u16();
        let headers = response.headers();
        let request_id = headers
            .get("x-request-id")
            .and_then(|v| v.to_str().ok())
            .filter(|s| valid_request_id(s))
            .map(str::to_owned);
        // Never replace a duplicate, invalid or HTTP-date Retry-After with a shorter local delay.
        let mut delays = headers.get_all("retry-after").iter();
        let delay = delays
            .next()
            .filter(|_| matches!(status, 408 | 429 | 500..=599));
        let retry_after = delay
            .filter(|_| delays.next().is_none())
            .and_then(|v| v.to_str().ok())
            .filter(|s| s.bytes().all(|b| b.is_ascii_digit()))
            .and_then(|s| s.parse().ok())
            .map(Duration::from_secs);
        let invalid_retry_after = delay.is_some() && retry_after.is_none();
        if let Some(observer) = &self.on_response {
            observer(&ResponseInfo {
                status,
                request_id: request_id.clone(),
                retry_after,
            });
        }
        let fail = |kind| Error::Request {
            kind,
            status: Some(status),
            request_id: request_id.clone(),
            retry_after,
            invalid_retry_after,
            // A 402 can report a failed transaction on an already created order.
            indeterminate: write
                && (!matches!(status, 400..=499)
                    || matches!(status, 402 | 408 | 409 | 423 | 424 | 425)),
        };
        if !response.status().is_success() {
            return Err(fail(Failure::from_status(status)));
        }
        if point_event && status != 204 {
            return Err(fail(Failure::Decode));
        }
        let mut data = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(|e| {
            fail(if e.is_timeout() {
                Failure::Timeout
            } else {
                Failure::Connection
            })
        })? {
            if chunk.len() > BODY_LIMIT - data.len() {
                return Err(fail(Failure::TooLarge));
            }
            data.extend_from_slice(&chunk);
        }
        let bytes = if data.is_empty() {
            b"null".as_slice()
        } else {
            data.as_slice()
        };
        serde_json::from_slice(bytes).map_err(|_| fail(Failure::Decode))
    }
}
fn valid_request_id(s: &str) -> bool {
    s.len() == 36
        && s.bytes().enumerate().all(|(i, b)| {
            if matches!(i, 8 | 13 | 18 | 23) {
                b == b'-'
            } else {
                b.is_ascii_hexdigit()
            }
        })
}
