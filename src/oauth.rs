//! OAuth API. See the operation matrix for product and country restrictions.
mod models;
use crate::{Client, Error};
pub use models::{Authorization, Create, OAuthResponse, Refresh};
use reqwest::Method;

/// OAuth operations sharing a connection pool.
#[derive(Debug, Clone, Copy)]
pub struct Api<'a>(&'a Client);

impl Client {
    /// Access OAuth operations.
    pub fn oauth(&self) -> Api<'_> {
        Api(self)
    }
}
impl<'a> Api<'a> {
    /// `POST /oauth/token`. Use a distinct, persisted key for this intent.
    /// # Errors
    /// Returns a local validation failure or a redacted request error.
    pub async fn create(
        &self,
        input: &Create,
        key: &crate::IdempotencyKey,
    ) -> Result<OAuthResponse, Error> {
        let mut data =
            serde_json::to_value(input).map_err(|_| Error::InvalidInput("invalid grant"))?;
        data["grant_type"] = serde_json::Value::from("authorization_code");
        self.0
            .send(
                Method::POST,
                &["oauth", "token"],
                None::<&()>,
                Some(&data),
                Some(key),
            )
            .await
    }

    /// `POST /oauth/token`. Use a distinct, persisted key for this intent.
    /// # Errors
    /// Returns a local validation failure or a redacted request error.
    pub async fn refresh(
        &self,
        input: &Refresh,
        key: &crate::IdempotencyKey,
    ) -> Result<OAuthResponse, Error> {
        let mut data =
            serde_json::to_value(input).map_err(|_| Error::InvalidInput("invalid grant"))?;
        data["grant_type"] = serde_json::Value::from("refresh_token");
        self.0
            .send(
                Method::POST,
                &["oauth", "token"],
                None::<&()>,
                Some(&data),
                Some(key),
            )
            .await
    }
}

/// URL carrying sensitive state. Redirect the user through this value without logging it.
pub struct AuthorizationUrl(String);
crate::redact!(AuthorizationUrl, GrantClient);
impl AuthorizationUrl {
    /// Borrow the complete authorization URL.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Token exchange without a pre-existing seller access token.
pub struct GrantClient(Client);
impl GrantClient {
    /// Construct an OAuth-only client for the provider API.
    /// # Errors
    /// Returns an error if transport configuration fails.
    pub fn new() -> Result<Self, Error> {
        Client::unauthenticated().map(Self)
    }
    /// Submit grants through a reusable HTTP connection pool.
    pub fn oauth(&self) -> Api<'_> {
        self.0.oauth()
    }
}
impl Authorization {
    /// Compose an authorization URL locally. Provide a unique state and an exact registered redirect.
    /// # Errors
    /// Rejects missing state or client ID, invalid redirects and incomplete PKCE settings.
    pub fn url(&self) -> Result<AuthorizationUrl, Error> {
        let invalid = Error::InvalidInput("invalid authorization request");
        let (Some(id), Some(state), Some(redirect)) =
            (&self.client_id, &self.state, &self.redirect_uri)
        else {
            return Err(invalid);
        };
        let uri = url::Url::parse(redirect).map_err(|_| invalid.clone())?;
        if id.trim().is_empty()
            || state.trim().is_empty()
            || uri.scheme() != "https"
            || !uri.username().is_empty()
            || uri.password().is_some()
            || uri.fragment().is_some()
        {
            return Err(invalid);
        }
        let mut url = url::Url::parse("https://auth.mercadopago.com/authorization")
            .map_err(|_| Error::Configuration)?;
        url.query_pairs_mut().extend_pairs([
            ("client_id", id.as_str()),
            ("state", state.as_str()),
            ("redirect_uri", redirect.as_str()),
            ("response_type", "code"),
            ("platform_id", "mp"),
        ]);
        match (&self.code_challenge, self.code_challenge_method.as_deref()) {
            (Some(challenge), Some("S256")) if !challenge.is_empty() => {
                url.query_pairs_mut()
                    .append_pair("code_challenge", challenge)
                    .append_pair("code_challenge_method", "S256");
            }
            (None, None) => {}
            _ => return Err(invalid),
        }
        Ok(AuthorizationUrl(url.into()))
    }
}
