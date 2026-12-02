// ==============================================================================
// warframe.market client
// ==============================================================================
//
// `Wfm` is the single seam to warframe.market. `hexdesk-market` describes
// each request, its rate rules and reads each answer; `Wfm` holds the session
// and the price cache, sends through the app's client, which keeps the rate
// rules, and turns failures into the errors the UI shows.
//
// What stays *outside* this module, at the Tauri boundary: acquiring a session
// (the login webview + injected token scrape needs an `AppHandle`), persisting
// it to the OS keyring, the price-prefetch queue and its event emission, and the
// multi-source pricing glue.

mod http;
mod orders;
mod prices;

use std::sync::Mutex;
use std::time::{Duration, Instant};

use hexdesk_diag::{DiagError, Kind, Source};
use hexdesk_market::{api, parse, SavedTokens};
use hexdesk_net::Request;

use http::{
    fail, fail_other, invalid, log_request, method_name, not_logged_in, path_of, send, unreadable,
    HttpError, ReadBody, Response,
};

pub use hexdesk_market::{
    sanitize_display_name, to_wfm_slug, RivenAttribute as WfmRivenAttribute, Session as WfmSession,
    WfmItem, WfmTopItem,
};

// ==============================================================================
// The client
// ==============================================================================

pub struct Wfm {
    session: Mutex<Option<WfmSession>>,
    /// Top-items-by-volume result, cached in memory for the session.
    top_cache: Mutex<Option<(Instant, Vec<WfmTopItem>)>>,
    /// Prime-set (name, slug) pairs, fetched once per session.
    prime_sets_cache: Mutex<Option<Vec<(String, String)>>>,
}

impl Default for Wfm {
    fn default() -> Self {
        Self {
            session: Mutex::new(None),
            top_cache: Mutex::new(None),
            prime_sets_cache: Mutex::new(None),
        }
    }
}

impl Wfm {
    pub fn new() -> Self {
        Self::default()
    }

    /// Sends a request that acts for the user or reads an API resource, and
    /// logs it.
    fn call(&self, request: Request) -> Result<Response, HttpError> {
        let started = Instant::now();
        let result = send(&request);
        log_request(
            method_name(request.method),
            path_of(&request.url),
            started,
            &result,
        );
        result
    }

    // ── Auth derivation (internal) ────────────────────────────────────────────

    /// Reads the session, or an error when there is none.
    fn with_session<T>(&self, f: impl FnOnce(&WfmSession) -> T) -> Result<T, DiagError> {
        self.session
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
            .map(f)
            .ok_or_else(not_logged_in)
    }

    /// Bearer auth header, or an error when there is no session.
    fn auth(&self) -> Result<String, DiagError> {
        self.with_session(WfmSession::auth_header)
    }

    /// v1 ("JWT ...") auth header, or an error when there is no session.
    fn v1_auth(&self) -> Result<String, DiagError> {
        self.with_session(WfmSession::v1_auth_header)
    }

    /// Bearer auth header when logged in, for read endpoints that work
    /// anonymously but return richer data with a session.
    fn auth_opt(&self) -> Option<String> {
        self.auth().ok()
    }

    /// The raw access token, or an error when there is no session.
    fn access_token(&self) -> Result<String, DiagError> {
        self.with_session(|s| s.access_token.clone())
    }

    // ── Session lifecycle ─────────────────────────────────────────────────────

    fn set_session(&self, s: WfmSession) {
        *self.session.lock().unwrap_or_else(|e| e.into_inner()) = Some(s);
    }

    pub fn clear_session(&self) {
        *self.session.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }

    /// (username, status) for the current session, or None if not logged in.
    pub fn identity(&self) -> Option<(String, String)> {
        self.with_session(|s| (s.username.clone(), s.status.clone()))
            .ok()
    }

    /// The current token bundle as the JSON the boundary saves.
    pub fn token_json(&self) -> Option<String> {
        self.with_session(WfmSession::token_json).ok()
    }

    /// Overwrite the in-memory status so `identity()` reflects a status change.
    fn set_cached_status(&self, status: String) {
        if let Some(s) = self
            .session
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_mut()
        {
            s.status = status;
        }
    }

    /// GET /v2/me with a token that may not be in the session yet. `err_ctx`
    /// prefixes the failure each caller reports.
    fn me(
        &self,
        access_token: &str,
        err_ctx: &'static str,
    ) -> Result<serde_json::Value, DiagError> {
        send(&api::me(access_token))
            .map_err(fail(err_ctx))?
            .into_json()
            .map_err(unreadable)
    }

    /// Restore a session from a saved token JSON string, validating via /v2/me.
    /// Returns (username, status).
    pub fn restore_from_json(&self, jwt: &str) -> Result<(String, String), DiagError> {
        let tokens = SavedTokens::parse(jwt);
        let json = self.me(&tokens.access_token, "Saved session could not be restored")?;
        let (username, status) = parse::me(&json);
        self.set_session(tokens.into_session(username.clone(), status.clone()));
        Ok((username, status))
    }

    /// Log in via the v1 sign-in. Returns the in-game username.
    pub fn login(&self, email: &str, password: &str) -> Result<String, DiagError> {
        let resp = send(&api::sign_in(email, password)).map_err(fail("Sign-in failed"))?;
        let token = resp
            .header("set-cookie")
            .and_then(parse::sign_in_token)
            .ok_or_else(|| invalid("Sign-in failed: warframe.market sent no JWT cookie"))?;
        let json: serde_json::Value = resp.into_json().map_err(unreadable)?;
        let (username, status) = parse::sign_in_user(&json);
        // The v1 sign-in JWT is the token for both APIs.
        let tokens = SavedTokens {
            access_token: token.clone(),
            v1_jwt: token,
            ..SavedTokens::default()
        };
        self.set_session(tokens.into_session(username.clone(), status));
        Ok(username)
    }

    /// Use the stored refresh token to silently mint a new access token.
    pub fn refresh(&self) -> Result<(), DiagError> {
        let (refresh_token, client_id, device_id) = self.with_session(|s| {
            (
                s.refresh_token.clone(),
                s.client_id.clone(),
                s.device_id.clone(),
            )
        })?;
        if refresh_token.is_empty() {
            return Err(invalid(
                "Session could not be refreshed: the saved session has no refresh token",
            ));
        }
        let json: serde_json::Value = send(&api::refresh(&refresh_token, &client_id, &device_id))
            .map_err(fail("Session could not be refreshed"))?
            .into_json()
            .map_err(unreadable)?;
        let (access, refresh) = parse::refreshed(&json, &refresh_token).ok_or_else(|| {
            invalid("Session could not be refreshed: the answer has no access token")
        })?;
        let mut lock = self.session.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(s) = lock.as_mut() {
            s.access_token = access;
            s.refresh_token = refresh;
        }
        Ok(())
    }

    /// Fetch the user's actual current status from WFM (/v2/me).
    /// Returns one of: "online" | "ingame" | "invisible" | "offline".
    pub fn fetch_status(&self) -> Result<String, DiagError> {
        let token = self.access_token()?;
        let json = self.me(&token, "Status could not be loaded")?;
        Ok(parse::me(&json).1)
    }

    /// Set WFM online status via WebSocket. Connects, authenticates, sends the
    /// status with a 6-hour duration (so it persists after disconnect), then
    /// closes. Values: "online" | "ingame" | "invisible".
    pub fn set_status(&self, status: &str) -> Result<(), DiagError> {
        if !["online", "ingame", "invisible"].contains(&status) {
            return Err(invalid("Status must be online, ingame or invisible"));
        }
        let token = self.access_token()?;

        let mut ws = crate::app::net::client()
            .open_socket(api::SOCKET_URL, Duration::from_secs(5))
            .map_err(fail_other(
                "Status could not be set: WebSocket connection failed",
            ))?;

        let send = |ws: &mut hexdesk_net::Socket, route: &str, payload: serde_json::Value| {
            ws.send_text(api::socket_message(route, payload))
                .map_err(fail_other(
                    "Status could not be set: WebSocket message could not be sent",
                ))
        };

        let wait_for = |ws: &mut hexdesk_net::Socket, command: &str| -> Result<(), DiagError> {
            let (ok_route, err_route) = (format!("{command}:ok"), format!("{command}:error"));
            for _ in 0..20 {
                match ws.read_text() {
                    Ok(Some(text)) => match parse::socket_answer(&text, &ok_route, &err_route) {
                        Some(Ok(())) => return Ok(()),
                        Some(Err(answer)) => {
                            return Err(DiagError::new(
                                Source::Market,
                                Kind::Invalid,
                                "Status could not be set: warframe.market answered with an error",
                            )
                            .with("route", err_route.as_str())
                            .caused_by_text(format!("payload: {}", answer["payload"]))
                            .log());
                        }
                        None => {}
                    },
                    Ok(None) => {}
                    Err(e) => {
                        return Err(fail_other(
                            "Status could not be set: WebSocket message could not be read",
                        )(e))
                    }
                }
            }
            Err(DiagError::new(
                Source::Market,
                Kind::Timeout,
                "Status could not be set: no answer from warframe.market within 20 messages",
            )
            .with("expected_route", ok_route.as_str())
            .log())
        };

        send(
            &mut ws,
            api::SOCKET_SIGN_IN,
            serde_json::json!({ "token": token }),
        )?;
        wait_for(&mut ws, api::SOCKET_SIGN_IN)?;
        send(&mut ws, api::SOCKET_SET_STATUS, api::status_payload(status))?;
        wait_for(&mut ws, api::SOCKET_SET_STATUS)?;

        ws.close();
        self.set_cached_status(status.to_string());
        Ok(())
    }
}
