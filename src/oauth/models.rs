//! Wire models for OAuth. Sensitive fields are redacted in Debug.

crate::model! {
    Create {
        client_secret: String,
        client_id: String,
        code: String,
        redirect_uri: String,
        test_token: bool,
        code_verifier: String,
    }
}

crate::model! {
    OAuthResponse {
        #[serde(deserialize_with="access_token")]
        required access_token: String;
        public_key: String,
        refresh_token: String,
        live_mode: bool,
        user_id: u64,
        token_type: String,
        expires_in: u64,
        scope: String,
    }
}

crate::model! {
    Refresh {
        client_secret: String,
        client_id: String,
        refresh_token: String,
        test_token: bool,
    }
}

crate::model! {
    Authorization {
        client_id: String,
        state: String,
        redirect_uri: String,
        code_challenge: String,
        code_challenge_method: String,
    }
}

fn access_token<'de, D: serde::Deserializer<'de>>(de: D) -> Result<String, D::Error> {
    let token = <String as serde::Deserialize>::deserialize(de)?;
    if !crate::client::valid_token(&token) {
        return Err(serde::de::Error::custom("invalid OAuth access token"));
    }
    Ok(token)
}
