//! Simulate OAuth with S256 PKCE, including callback validation and grant rotation.
//! The authorization URL stays in memory. Both token requests go to loopback.
#[path = "support/server.rs"]
pub mod server;

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use cobrizo::oauth::{Authorization, Create, OAuthResponse, Refresh};
use serde_json::json;
use server::Step;
use sha2::{Digest, Sha256};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

// Keep these together in short-lived server-side storage bound to one browser session.
// Consuming the pending request prevents reuse within this example.
struct Pending {
    request: Authorization,
    verifier: String,
}

impl Pending {
    fn new() -> Self {
        let verifier = URL_SAFE_NO_PAD.encode(rand::random::<[u8; 32]>());
        let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
        let state = URL_SAFE_NO_PAD.encode(rand::random::<[u8; 32]>());
        Self {
            request: Authorization {
                client_id: Some("107".into()),
                state: Some(state),
                redirect_uri: Some("https://example.invalid/callback".into()),
                code_challenge: Some(challenge),
                code_challenge_method: Some("S256".into()),
            },
            verifier,
        }
    }

    fn accept(self, returned_state: &str, code: &str) -> Result<Create> {
        if self.request.state.as_deref() != Some(returned_state) || code.is_empty() {
            return Err("invalid OAuth callback".into());
        }
        Ok(Create {
            client_id: self.request.client_id,
            client_secret: Some("fixture-only".into()),
            code: Some(code.into()),
            redirect_uri: self.request.redirect_uri,
            code_verifier: Some(self.verifier),
            test_token: Some(true),
        })
    }
}

// The local provider echoes the state. Never log this URL, grants or responses.
fn simulate_callback(pending: &Pending) -> Result<String> {
    let url = pending.request.url()?;
    let parsed = url::Url::parse(url.as_str())?;
    let params = parsed
        .query_pairs()
        .collect::<std::collections::BTreeMap<_, _>>();
    if parsed.origin().ascii_serialization() != "https://auth.mercadopago.com"
        || parsed.path() != "/authorization"
        || params.get("code_challenge_method").map(|s| s.as_ref()) != Some("S256")
        || params.get("code_challenge").map(|s| s.as_ref())
            != pending.request.code_challenge.as_deref()
        || params.contains_key("code_verifier")
    {
        return Err("invalid authorization URL".into());
    }
    Ok(params
        .get("state")
        .ok_or("missing callback state")?
        .to_string())
}

fn check_grant(grant: &OAuthResponse) -> Result<()> {
    if grant.live_mode != Some(false)
        || grant.user_id != Some(42)
        || grant.refresh_token.as_deref().is_none_or(str::is_empty)
    {
        return Err("missing refresh token or unexpected seller or environment".into());
    }
    Ok(())
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    let pending = Pending::new();
    let state = simulate_callback(&pending)?;
    // Persist a unique key per intent. These fixed keys belong to the fixture.
    let exchange_key = "local-exchange".parse()?;
    let rotation_key = "local-rotation".parse()?;
    let (client, server) = server::simulate(vec![
        Step::json("POST", "/oauth/token", Some(&exchange_key),
            json!({
                "grant_type":"authorization_code", "client_id":"107", "client_secret":"fixture-only",
                "code":"fixture-code", "redirect_uri":"https://example.invalid/callback",
                "code_verifier":pending.verifier, "test_token":true
            }),
            json!({
                "access_token":"fixture-a", "refresh_token":"fixture-first",
                "user_id":42, "live_mode":false
            }),
        ).without_bearer(),
        Step::json("POST", "/oauth/token", Some(&rotation_key),
            json!({
                "grant_type":"refresh_token", "client_id":"107", "client_secret":"fixture-only",
                "refresh_token":"fixture-first", "test_token":true
            }),
            json!({
                "access_token":"fixture-b", "refresh_token":"fixture-next",
                "user_id":42, "live_mode":false
            }),
        ).without_bearer(),
    ]).await?;

    // GrantClient::new()?.oauth() exposes this same interface without a seller token.
    let grants = client.oauth();
    let exchange = pending.accept(&state, "fixture-code")?;
    let first = grants.create(&exchange, &exchange_key).await?;
    check_grant(&first)?;
    let refresh = Refresh {
        client_id: exchange.client_id,
        client_secret: exchange.client_secret,
        refresh_token: first.refresh_token,
        test_token: Some(true),
    };
    let next = grants.refresh(&refresh, &rotation_key).await?;
    server.await??;
    check_grant(&next)?;
    if next.access_token == first.access_token || next.refresh_token == refresh.refresh_token {
        return Err("fixture did not rotate the token pair".into());
    }
    // A server would atomically replace both tokens in its protected store here.
    println!("Verified the local PKCE callback, test grant and token rotation.");
    Ok(())
}

#[test]
fn wrong_state_never_produces_a_grant_request() {
    assert!(
        Pending::new()
            .accept("another-session", "fixture-code")
            .is_err()
    );
}

#[test]
fn an_unspecified_environment_blocks_rotation() -> Result<()> {
    let unknown: OAuthResponse = serde_json::from_value(json!({
        "user_id":42, "access_token":"fixture-a", "refresh_token":"fixture-first"
    }))?;
    assert!(check_grant(&unknown).is_err());
    Ok(())
}
