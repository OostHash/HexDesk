//! The warframe.market login state.

/// A token bundle, never the credentials that produced it. The app keeps it
/// in memory and in the OS keyring.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Session {
    pub access_token: String,
    pub refresh_token: String,
    pub client_id: String,
    pub device_id: String,
    pub username: String,
    /// "online", "ingame", "invisible" or "offline".
    pub status: String,
    /// The v1 JWT from the sign-in answer. The v1 endpoints
    /// (`/v1/auctions/...`) require it and reject a v2 Bearer token.
    #[serde(default)]
    pub v1_jwt: String,
}

impl Session {
    /// The Authorization header of the v2 API.
    pub fn auth_header(&self) -> String {
        format!("Bearer {}", self.access_token)
    }

    /// The Authorization header of the v1 API, which uses the `JWT` scheme.
    pub fn v1_auth_header(&self) -> String {
        if self.v1_jwt.is_empty() {
            self.auth_header()
        } else {
            format!("JWT {}", self.v1_jwt)
        }
    }

    /// The tokens as the JSON the app saves, read back by [`SavedTokens::parse`].
    pub fn token_json(&self) -> String {
        serde_json::json!({
            "accessToken":  self.access_token,
            "refreshToken": self.refresh_token,
            "clientId":     self.client_id,
            "deviceId":     self.device_id,
            "v1Jwt":        self.v1_jwt,
        })
        .to_string()
    }
}

/// The tokens of a saved session, before `/v2/me` confirms them.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SavedTokens {
    pub access_token: String,
    pub refresh_token: String,
    pub client_id: String,
    pub device_id: String,
    pub v1_jwt: String,
}

impl SavedTokens {
    /// The tokens in `saved`: the JSON of [`Session::token_json`], or a bare
    /// access token as older versions saved it.
    pub fn parse(saved: &str) -> SavedTokens {
        let data: serde_json::Value = serde_json::from_str(saved)
            .unwrap_or_else(|_| serde_json::json!({ "accessToken": saved }));
        let field = |key: &str| data[key].as_str().unwrap_or("").to_string();
        SavedTokens {
            access_token: data["accessToken"].as_str().unwrap_or(saved).to_string(),
            refresh_token: field("refreshToken"),
            client_id: field("clientId"),
            device_id: field("deviceId"),
            v1_jwt: field("v1Jwt"),
        }
    }

    /// The session these tokens open for `username` with `status`.
    pub fn into_session(self, username: String, status: String) -> Session {
        Session {
            access_token: self.access_token,
            refresh_token: self.refresh_token,
            client_id: self.client_id,
            device_id: self.device_id,
            username,
            status,
            v1_jwt: self.v1_jwt,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saved_tokens_round_trip_and_a_bare_token_still_reads() {
        let session = SavedTokens {
            access_token: "a".into(),
            refresh_token: "r".into(),
            client_id: "c".into(),
            device_id: "d".into(),
            v1_jwt: "j".into(),
        }
        .into_session("Tenno".into(), "online".into());
        let back = SavedTokens::parse(&session.token_json());
        assert_eq!(back.into_session("Tenno".into(), "online".into()), session);

        let bare = SavedTokens::parse("eyJ.bare");
        assert_eq!(bare.access_token, "eyJ.bare");
        assert_eq!(bare.refresh_token, "");
    }

    #[test]
    fn v1_requests_use_the_jwt_when_there_is_one() {
        let mut session = SavedTokens::parse("tok").into_session("T".into(), "online".into());
        assert_eq!(session.v1_auth_header(), "Bearer tok");
        session.v1_jwt = "jwt".into();
        assert_eq!(session.v1_auth_header(), "JWT jwt");
        assert_eq!(session.auth_header(), "Bearer tok");
    }
}
