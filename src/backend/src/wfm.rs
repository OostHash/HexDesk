// ==============================================================================
// warframe.market client
// ==============================================================================
//
// `Wfm` is the single seam to warframe.market. `hexdesk-market` describes
// each request and reads each answer; `Wfm` holds the session, keeps the rate
// limits and the price cache, sends through the app's client and turns
// failures into the errors the UI shows.
//
// What stays *outside* this module, at the Tauri boundary: acquiring a session
// (the login webview + injected token scrape needs an `AppHandle`), persisting
// it to the OS keyring, the price-prefetch queue and its event emission, and the
// multi-source pricing glue.

use std::collections::VecDeque;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use hexdesk_diag::{debug, info, DiagError, Kind, Source};
use hexdesk_market::{api, parse, SavedTokens};
use hexdesk_net::{Method, Request};

pub use hexdesk_market::{
    sanitize_display_name, to_wfm_slug, RivenAttribute as WfmRivenAttribute, Session as WfmSession,
    WfmItem, WfmTopItem,
};

/// An answered warframe.market request.
type Response = hexdesk_net::Response;

/// A warframe.market request that failed.
#[derive(Debug)]
enum HttpError {
    /// The site answered with an error status.
    Status {
        code: u16,
        url: String,
        body: String,
    },
    /// No answer came: DNS, connection, TLS or a timeout.
    Transport {
        url: String,
        error: hexdesk_net::NetError,
    },
}

/// Sends a warframe.market request through the app's client.
fn send(request: &Request) -> Result<Response, HttpError> {
    finish(&request.url, crate::net::client().send(request))
}

/// [`send`] with its own timeout.
fn send_timeout(request: &Request, timeout: Duration) -> Result<Response, HttpError> {
    let options = hexdesk_net::Options {
        timeout: Some(timeout),
        ..hexdesk_net::Options::default()
    };
    finish(
        &request.url,
        crate::net::client().send_with(request, &options),
    )
}

/// Turns an error status into [`HttpError::Status`] with the body the site
/// sent, and a missing answer into [`HttpError::Transport`].
fn finish(
    url: &str,
    result: Result<Response, hexdesk_net::NetError>,
) -> Result<Response, HttpError> {
    match result {
        Ok(resp) if resp.status >= 400 => Err(HttpError::Status {
            code: resp.status,
            url: strip_query(url).to_string(),
            body: String::from_utf8_lossy(&resp.body).into_owned(),
        }),
        Ok(resp) => Ok(resp),
        Err(error) => Err(HttpError::Transport {
            url: strip_query(url).to_string(),
            error,
        }),
    }
}

/// Reads a response body as JSON.
trait ReadBody {
    fn into_json<T: serde::de::DeserializeOwned>(self) -> Result<T, serde_json::Error>;
}

impl ReadBody for Response {
    fn into_json<T: serde::de::DeserializeOwned>(self) -> Result<T, serde_json::Error> {
        serde_json::from_slice(&self.body)
    }
}

/// The path of a warframe.market URL, for the log.
fn path_of(url: &str) -> &str {
    url.strip_prefix(api::API_BASE).unwrap_or(url)
}

/// The method as the log names it.
fn method_name(method: Method) -> &'static str {
    match method {
        Method::Get => "GET",
        Method::Post => "POST",
        Method::Put => "PUT",
        Method::Patch => "PATCH",
        Method::Delete => "DELETE",
    }
}

// ==============================================================================
// Rate limiter
// ==============================================================================
//
// A sliding-window limiter. `try_acquire` records a slot or reports how long to
// sleep; the caller sleeps *after* the lock is released so no request blocks
// another while merely waiting its turn.

struct RateLimiter {
    times: VecDeque<Instant>,
    limit: usize,
    window: Duration,
}

impl RateLimiter {
    fn new(limit: usize, window: Duration) -> Self {
        Self {
            times: VecDeque::new(),
            limit,
            window,
        }
    }

    /// Returns None if a slot is available (and records the timestamp),
    /// or Some(duration) if the caller should sleep before retrying.
    fn try_acquire(&mut self) -> Option<Duration> {
        let now = Instant::now();
        while let Some(&front) = self.times.front() {
            if now.duration_since(front) >= self.window {
                self.times.pop_front();
            } else {
                break;
            }
        }
        if self.times.len() < self.limit {
            self.times.push_back(now);
            None
        } else {
            let oldest = *self
                .times
                .front()
                .expect("times.len() >= limit >= 1, so the window is non-empty");
            Some(self.window.saturating_sub(now.duration_since(oldest)) + Duration::from_millis(10))
        }
    }
}

// ==============================================================================
// The client
// ==============================================================================

pub struct Wfm {
    session: Mutex<Option<WfmSession>>,
    /// General limit: ≤3 requests/second across every WFM endpoint.
    limiter: Mutex<RateLimiter>,
    /// Contract limit: ≤10 requests/minute for /v1/auctions/... (rivens, liches, sisters).
    auction_limiter: Mutex<RateLimiter>,
    /// slug → (price, fetched_at). None price = unlisted. Shared with the prefetch thread.
    price_cache: Mutex<std::collections::HashMap<String, (Option<u32>, Instant)>>,
    /// Top-items-by-volume result, cached in memory for the session.
    top_cache: Mutex<Option<(Instant, Vec<WfmTopItem>)>>,
    /// Prime-set (name, slug) pairs, fetched once per session.
    prime_sets_cache: Mutex<Option<Vec<(String, String)>>>,
}

impl Default for Wfm {
    fn default() -> Self {
        Self {
            session: Mutex::new(None),
            limiter: Mutex::new(RateLimiter::new(3, Duration::from_secs(1))),
            auction_limiter: Mutex::new(RateLimiter::new(10, Duration::from_secs(60))),
            price_cache: Mutex::new(std::collections::HashMap::new()),
            top_cache: Mutex::new(None),
            prime_sets_cache: Mutex::new(None),
        }
    }
}

impl Wfm {
    pub fn new() -> Self {
        Self::default()
    }

    // ── Rate limiting (internal) ──────────────────────────────────────────────

    /// Block until the general 3/sec budget allows another request.
    fn wait(&self) {
        loop {
            let sleep_dur = self
                .limiter
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .try_acquire();
            match sleep_dur {
                None => break,
                Some(d) => std::thread::sleep(d),
            }
        }
    }

    /// Block until both the general 3/sec and the auction 10/min budgets allow one.
    fn auction_wait(&self) {
        self.wait();
        loop {
            let sleep_dur = self
                .auction_limiter
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .try_acquire();
            match sleep_dur {
                None => break,
                Some(d) => std::thread::sleep(d),
            }
        }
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
        self.wait();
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
        self.wait();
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
        self.wait();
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

        let mut ws = crate::net::client()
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

    // ── Orders ────────────────────────────────────────────────────────────────

    /// Current buy + sell orders for an item, each sorted best-first and capped
    /// at 15. When `mod_rank` is set, results are filtered to that rank.
    pub fn item_orders(
        &self,
        url_name: &str,
        mod_rank: Option<u32>,
    ) -> Result<serde_json::Value, DiagError> {
        let auth = self.auth_opt();
        self.wait();
        let json: serde_json::Value = send(&api::item_orders(url_name, auth.as_deref()))
            .map_err(fail("Item orders could not be loaded"))?
            .into_json()
            .map_err(unreadable)?;
        Ok(parse::orders_best_first(&json, mod_rank))
    }

    /// 90-day daily price statistics for an item (for the chart).
    pub fn item_statistics(&self, url_name: &str) -> Result<serde_json::Value, DiagError> {
        let auth = self.auth_opt();
        self.wait();
        let json: serde_json::Value = send(&api::statistics(url_name, auth.as_deref()))
            .map_err(fail("Item statistics could not be loaded"))?
            .into_json()
            .map_err(unreadable)?;
        Ok(parse::ninety_days(&json))
    }

    /// The internal WFM item detail for a slug (needed to create orders). The
    /// caller enriches it further; `Wfm` returns only what the wire gives.
    pub fn item_info(&self, url_name: &str) -> Result<serde_json::Value, DiagError> {
        let auth = self.auth_opt().unwrap_or_default();
        self.wait();
        self.call(api::item_info(url_name, &auth))
            .map_err(fail("Item info could not be loaded"))?
            .into_json::<serde_json::Value>()
            .map_err(unreadable)
            .map(|j| j["data"].clone())
    }

    /// The authenticated user's active buy + sell orders.
    pub fn my_orders(&self) -> Result<serde_json::Value, DiagError> {
        let auth = self.auth()?;
        self.wait();
        let json: serde_json::Value = self
            .call(api::my_orders(&auth))
            .map_err(fail("Your orders could not be loaded"))?
            .into_json()
            .map_err(unreadable)?;
        Ok(json["data"].clone())
    }

    /// Create a buy or sell order. `mod_rank` must be set for mods — WFM 400s without it.
    pub fn create_order(
        &self,
        item_id: &str,
        order_type: &str,
        platinum: u32,
        quantity: u32,
        visible: bool,
        mod_rank: Option<u32>,
    ) -> Result<serde_json::Value, DiagError> {
        let auth = self.auth()?;
        self.wait();
        self.call(api::create_order(
            &auth, item_id, order_type, platinum, quantity, visible, mod_rank,
        ))
        .map_err(fail("Order could not be created"))?
        .into_json::<serde_json::Value>()
        .map_err(unreadable)
        .map(|j| j["data"].clone())
    }

    /// Update an order's price, quantity, or visibility.
    pub fn update_order(
        &self,
        order_id: &str,
        platinum: u32,
        quantity: u32,
        visible: bool,
    ) -> Result<serde_json::Value, DiagError> {
        let auth = self.auth()?;
        self.wait();
        self.call(api::update_order(
            &auth, order_id, platinum, quantity, visible,
        ))
        .map_err(fail("Order could not be updated"))?
        .into_json::<serde_json::Value>()
        .map_err(unreadable)
        .map(|j| j["data"].clone())
    }

    /// Delete an order.
    pub fn delete_order(&self, order_id: &str) -> Result<(), DiagError> {
        let auth = self.auth()?;
        self.wait();
        self.call(api::delete_order(&auth, order_id))
            .map_err(fail("Order could not be deleted"))?;
        Ok(())
    }

    /// Record a sale or purchase against an order. WFM decrements the quantity
    /// and removes a fully completed order while retaining transaction history.
    pub fn close_order(
        &self,
        order_id: &str,
        quantity: u32,
    ) -> Result<serde_json::Value, DiagError> {
        let auth = self.auth()?;
        self.wait();
        self.call(api::close_order(&auth, order_id, quantity))
            .map_err(fail("Order could not be closed"))?
            .into_json::<serde_json::Value>()
            .map_err(unreadable)
            .map(|json| json["data"].clone())
    }

    // ── Riven auctions (v1) ───────────────────────────────────────────────────

    /// Post a revealed riven as an auction. Returns the full response JSON; the
    /// caller extracts the new auction id for its own bookkeeping.
    #[allow(clippy::too_many_arguments)]
    pub fn create_riven_auction(
        &self,
        weapon_url_name: &str,
        riven_name: &str,
        mastery_level: u32,
        mod_rank: u8,
        re_rolls: u32,
        polarity: &str,
        attributes: &[WfmRivenAttribute],
        starting_price: u32,
        buyout_price: Option<u32>,
        minimal_reputation: u32,
        note: &str,
        visible: bool,
        is_direct_sell: bool,
    ) -> Result<serde_json::Value, DiagError> {
        let auth = self.v1_auth()?;
        let listing = api::RivenListing {
            weapon_url_name,
            riven_name,
            mastery_level,
            mod_rank,
            re_rolls,
            polarity,
            attributes,
        };
        let terms = api::AuctionTerms {
            starting_price,
            buyout_price,
            minimal_reputation,
            note,
            visible,
            is_direct_sell,
        };
        self.auction_wait();
        self.call(api::create_riven_auction(&auth, &listing, &terms))
            .map_err(fail("Riven auction could not be created"))?
            .into_json()
            .map_err(unreadable)
    }

    /// Switch an auction between Auction and Direct Sale by close-and-recreate
    /// (WFM's update endpoint won't change is_direct_sell). Fetches the full
    /// entry first so attributes and polarity carry over. Returns the new
    /// auction JSON; the caller already holds the now-closed id it passed in.
    pub fn switch_riven_type(
        &self,
        auction_id: &str,
        new_is_direct_sell: bool,
        starting_price: u32,
        buyout_price: Option<u32>,
        visible: bool,
    ) -> Result<serde_json::Value, DiagError> {
        let auth = self.v1_auth()?;

        self.auction_wait();
        let entry: serde_json::Value = self
            .call(api::auction_entry(&auth, auction_id))
            .map_err(fail("Riven auction could not be loaded"))?
            .into_json()
            .map_err(unreadable)?;

        self.auction_wait();
        self.call(api::close_auction(&auth, auction_id))
            .map_err(fail("Riven auction could not be deleted"))?;

        self.auction_wait();
        self.call(api::recreate_riven_auction(
            &auth,
            &entry,
            starting_price,
            buyout_price,
            visible,
            new_is_direct_sell,
        ))
        .map_err(fail("Riven auction could not be created"))?
        .into_json()
        .map_err(unreadable)
    }

    /// Close (delete) a riven auction.
    pub fn delete_auction(&self, auction_id: &str) -> Result<(), DiagError> {
        let auth = self.v1_auth()?;
        self.auction_wait();
        self.call(api::close_auction(&auth, auction_id))
            .map_err(fail("Riven auction could not be deleted"))?;
        Ok(())
    }

    /// Update an auction's starting price, buyout price, and visibility.
    /// `buyout_price = None` clears the buyout.
    pub fn update_auction(
        &self,
        auction_id: &str,
        starting_price: u32,
        buyout_price: Option<u32>,
        visible: bool,
    ) -> Result<(), DiagError> {
        let auth = self.v1_auth()?;
        self.auction_wait();
        self.call(api::update_auction(
            &auth,
            auction_id,
            starting_price,
            buyout_price,
            visible,
        ))
        .map_err(fail("Riven auction could not be updated"))?;
        Ok(())
    }

    /// Toggle an auction's visibility.
    pub fn set_auction_visible(&self, auction_id: &str, visible: bool) -> Result<(), DiagError> {
        let auth = self.v1_auth()?;
        self.auction_wait();
        self.call(api::set_auction_visible(&auth, auction_id, visible))
            .map_err(fail("Riven auction visibility could not be changed"))?;
        Ok(())
    }

    /// The current user's riven auctions: the visible ones from the profile,
    /// then each stored id the profile did not list (hidden auctions HexDesk
    /// created), skipping closed ones.
    pub fn my_riven_auctions(&self, stored_ids: &[String]) -> Result<serde_json::Value, DiagError> {
        let (v1_auth, username) =
            self.with_session(|s| (s.v1_auth_header(), s.username.clone()))?;

        self.auction_wait();
        let profile: serde_json::Value = self
            .call(api::profile_auctions(&v1_auth, &username))
            .map_err(fail("Your riven auctions could not be loaded"))?
            .into_json()
            .map_err(unreadable)?;

        let mut auctions = parse::profile_auctions(&profile);
        let seen_ids: std::collections::HashSet<String> = auctions
            .iter()
            .filter_map(|a| a["id"].as_str().map(|s| s.to_string()))
            .collect();

        for id in stored_ids {
            if seen_ids.contains(id) {
                continue;
            }
            self.auction_wait();
            let entry: Option<serde_json::Value> = self
                .call(api::auction_entry(&v1_auth, id))
                .ok()
                .and_then(|r| r.into_json().ok());
            if let Some(auction) = entry.as_ref().and_then(parse::open_auction) {
                auctions.push(auction);
            }
        }
        Ok(serde_json::json!({ "payload": { "auctions": auctions } }))
    }

    // ── Item list ─────────────────────────────────────────────────────────────

    /// The full warframe.market item list.
    pub fn items(&self) -> Result<Vec<WfmItem>, DiagError> {
        self.wait();
        let json: serde_json::Value = send(&api::items())
            .map_err(fail("Item list could not be loaded"))?
            .into_json()
            .map_err(unreadable)?;
        parse::items(&json)
            .ok_or_else(|| invalid("Item list could not be loaded: the answer has no data array"))
    }

    // ── Pricing ───────────────────────────────────────────────────────────────

    /// The price of a slug, or None if unlisted. Err only for network or
    /// parse failures, not for an item that is not listed.
    #[tracing::instrument(target = "hexdesk::market", level = "debug", skip_all, fields(slug = %slug))]
    pub fn price_for_slug(&self, slug: &str) -> Result<Option<u32>, DiagError> {
        self.wait();
        match send(&api::statistics(slug, None)) {
            Ok(resp) => {
                let json: serde_json::Value = resp.into_json().map_err(unreadable)?;
                Ok(parse::price(&json))
            }
            // 404 = item not on WFM, not a transient error — treat as unlisted.
            Err(HttpError::Status { code: 404, .. }) => Ok(None),
            Err(e) => Err(market_error("Price could not be loaded", e).log()),
        }
    }

    /// Price for a slug, retrying the blueprint-suffix variant — WFM is
    /// inconsistent about whether component blueprints keep the "_blueprint" suffix.
    pub fn price_with_fallback(&self, slug: &str) -> Result<Option<u32>, DiagError> {
        match self.price_for_slug(slug)? {
            Some(p) => Ok(Some(p)),
            None => {
                if let Some(stripped) = slug.strip_suffix("_blueprint") {
                    self.price_for_slug(stripped)
                } else {
                    self.price_for_slug(&format!("{}_blueprint", slug))
                }
            }
        }
    }

    /// 7-day price + average daily volume for a slug, or None if unlisted / stale.
    pub fn stats_7day(&self, slug: &str) -> Option<(u32, f64)> {
        self.wait();
        let json: serde_json::Value =
            send_timeout(&api::statistics(slug, None), Duration::from_secs(10))
                .ok()?
                .into_json()
                .ok()?;
        parse::week(&json)
    }

    /// Prime-set (name, slug) pairs, fetched once per session and cached.
    pub fn prime_sets(&self) -> Vec<(String, String)> {
        {
            let guard = self
                .prime_sets_cache
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            if let Some(ref sets) = *guard {
                return sets.clone();
            }
        }
        let sets = self.fetch_prime_sets();
        if !sets.is_empty() {
            *self
                .prime_sets_cache
                .lock()
                .unwrap_or_else(|e| e.into_inner()) = Some(sets.clone());
        }
        sets
    }

    fn fetch_prime_sets(&self) -> Vec<(String, String)> {
        self.wait();
        send_timeout(&api::items(), Duration::from_secs(15))
            .ok()
            .and_then(|r| r.into_json::<serde_json::Value>().ok())
            .map(|json| parse::prime_sets(&json))
            .unwrap_or_default()
    }

    // ── Price cache ───────────────────────────────────────────────────────────

    /// How long a "not listed" entry stays cached before we re-check.
    const NEGATIVE_PRICE_TTL: Duration = Duration::from_secs(60 * 60);
    /// How long a priced entry stays cached before we re-check.
    const POSITIVE_PRICE_TTL: Duration = Duration::from_secs(6 * 60 * 60);

    fn price_entry_live(price: Option<u32>, fetched_at: Instant) -> bool {
        let ttl = if price.is_some() {
            Self::POSITIVE_PRICE_TTL
        } else {
            Self::NEGATIVE_PRICE_TTL
        };
        fetched_at.elapsed() < ttl
    }

    /// The cached price for a slug when the entry is still live: `Some(price_opt)`
    /// when the slug was fetched recently, `None` when never fetched or TTL expired.
    pub fn cached_price(&self, slug: &str) -> Option<Option<u32>> {
        let guard = self.price_cache.lock().unwrap_or_else(|e| e.into_inner());
        guard.get(slug).and_then(|&(price, ts)| {
            if Self::price_entry_live(price, ts) {
                Some(price)
            } else {
                None
            }
        })
    }

    pub fn is_price_cached(&self, slug: &str) -> bool {
        self.cached_price(slug).is_some()
    }

    pub fn cache_price(&self, slug: String, price: Option<u32>) {
        self.price_cache
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(slug, (price, Instant::now()));
    }

    pub fn uncache_price(&self, slug: &str) {
        self.price_cache
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(slug);
    }

    /// A clone of the whole slug → price cache (live entries only).
    pub fn cached_prices(&self) -> std::collections::HashMap<String, Option<u32>> {
        self.price_cache
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
            .filter_map(|(slug, &(price, ts))| {
                if Self::price_entry_live(price, ts) {
                    Some((slug.clone(), price))
                } else {
                    None
                }
            })
            .collect()
    }

    // ── Top items cache ───────────────────────────────────────────────────────

    /// The in-memory top-items result if still within `max_age`.
    pub fn cached_top_items(&self, max_age: Duration) -> Option<Vec<WfmTopItem>> {
        let guard = self.top_cache.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((ts, ref items)) = *guard {
            if !items.is_empty() && ts.elapsed() < max_age {
                return Some(items.clone());
            }
        }
        None
    }

    pub fn top_items(&self) -> Option<Vec<WfmTopItem>> {
        self.top_cache
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
            .and_then(|(_, items)| (!items.is_empty()).then(|| items.clone()))
    }

    pub fn set_top_items(&self, items: Vec<WfmTopItem>) {
        *self.top_cache.lock().unwrap_or_else(|e| e.into_inner()) = Some((Instant::now(), items));
    }
}

// ==============================================================================
// Failure reporting
// ==============================================================================

/// Longest response body kept as the cause of a failed request.
const MAX_BODY_IN_LOG: usize = 300;

/// Logs a request made through `call` / `send_json`. Reads are debug entries;
/// requests that change something on warframe.market (an order, an auction)
/// are info, so they show in the console by default.
fn log_request(method: &str, path: &str, started: Instant, result: &Result<Response, HttpError>) {
    let elapsed_ms = started.elapsed().as_millis() as u64;
    let path = strip_query(path);
    let status = match result {
        Ok(resp) => Some(resp.status),
        Err(HttpError::Status { code, .. }) => Some(*code),
        Err(HttpError::Transport { .. }) => None,
    };
    let changes_something = method != "GET";
    match (status, changes_something) {
        (Some(status), true) => info!(market, method, path, status, elapsed_ms, "Request done"),
        (Some(status), false) => debug!(market, method, path, status, elapsed_ms, "Request done"),
        (None, true) => info!(market, method, path, elapsed_ms, "Request got no answer"),
        (None, false) => debug!(market, method, path, elapsed_ms, "Request got no answer"),
    }
}

/// The URL or path without its query string, which can carry tokens.
fn strip_query(url: &str) -> &str {
    url.split(['?', '#']).next().unwrap_or(url)
}

/// The error for a failed warframe.market request: the HTTP status and the
/// start of the response body when the site answered, the transport error
/// when it did not.
fn market_error(what: &str, e: HttpError) -> DiagError {
    match e {
        HttpError::Status { code, url, body } => {
            let kind = match code {
                401 | 403 => Kind::Denied,
                404 => Kind::NotFound,
                429 => Kind::Blocked,
                500..=599 => Kind::Unavailable,
                _ => Kind::Invalid,
            };
            let body = body.trim();
            // The UI text keeps "answered 401": the frontend refreshes the
            // session when it sees that status.
            let err = DiagError::new(
                Source::Market,
                kind,
                format!("{what}: warframe.market answered {code}"),
            )
            .with("status", code)
            .with("url", url);
            if body.is_empty() {
                err
            } else {
                err.caused_by_text(format!("response: {}", describe_body(body)))
            }
        }
        HttpError::Transport { url, error } => {
            let text = error.to_string();
            let kind = if matches!(error, hexdesk_net::NetError::Timeout { .. }) {
                Kind::Timeout
            } else {
                Kind::Network
            };
            DiagError::new(
                Source::Market,
                kind,
                format!("{what}: no answer from warframe.market"),
            )
            .with("transport", transport_kind(&error))
            .with("url", url)
            .caused_by_text(text)
        }
    }
}

/// The kind of transport failure, for the log.
fn transport_kind(error: &hexdesk_net::NetError) -> &'static str {
    match error {
        hexdesk_net::NetError::Timeout { .. } => "Timeout",
        hexdesk_net::NetError::Transport { .. } => "Connection",
        hexdesk_net::NetError::BodyTooLarge { .. } => "BodyTooLarge",
        hexdesk_net::NetError::Invalid { .. } => "Invalid",
    }
}

/// A response body as one log-friendly line: an HTML page (a Cloudflare
/// challenge, an error page) by its title and size, anything else with its
/// whitespace collapsed and cut to [`MAX_BODY_IN_LOG`] characters.
fn describe_body(body: &str) -> String {
    if body.starts_with('<') {
        let lower = body.to_ascii_lowercase();
        let title = lower
            .find("<title>")
            .and_then(|start| {
                let from = start + "<title>".len();
                lower[from..]
                    .find("</title>")
                    .map(|end| body[from..from + end].trim())
            })
            .filter(|t| !t.is_empty());
        return match title {
            Some(title) => format!("HTML page \"{title}\" ({} bytes)", body.len()),
            None => format!("HTML page ({} bytes)", body.len()),
        };
    }
    let flat = body.split_whitespace().collect::<Vec<_>>().join(" ");
    flat.chars().take(MAX_BODY_IN_LOG).collect()
}

/// `map_err` adapter: logs the failed request and returns the message the UI
/// shows.
fn fail(what: &'static str) -> impl FnOnce(HttpError) -> DiagError {
    move |e| market_error(what, e).log()
}

/// Like [`fail`] for steps that are not plain HTTP requests (DNS, TCP,
/// WebSocket).
fn fail_other<E: std::fmt::Display>(what: &'static str) -> impl FnOnce(E) -> DiagError {
    move |e| {
        DiagError::new(Source::Market, Kind::Network, what)
            .caused_by_text(e)
            .log()
    }
}

/// `map_err` adapter for a response body that could not be read or parsed.
fn unreadable<E: std::fmt::Display>(e: E) -> DiagError {
    DiagError::new(
        Source::Market,
        Kind::Parse,
        "warframe.market response could not be read",
    )
    .caused_by_text(e)
    .log()
}

/// No session: a normal state, so it is returned without being logged.
fn not_logged_in() -> DiagError {
    DiagError::new(
        Source::Market,
        Kind::Denied,
        "Not logged in to warframe.market",
    )
}

/// An answer or input that does not have what the request needs. Logged.
fn invalid(message: &'static str) -> DiagError {
    DiagError::new(Source::Market, Kind::Invalid, message).log()
}

// ==============================================================================
// Tests — the pure core, no network
// ==============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rate_limiter_admits_up_to_limit_then_defers() {
        let mut rl = RateLimiter::new(3, Duration::from_secs(1));
        assert!(rl.try_acquire().is_none());
        assert!(rl.try_acquire().is_none());
        assert!(rl.try_acquire().is_none());
        // Fourth within the window must be told to wait.
        assert!(rl.try_acquire().is_some());
    }

    fn status_error(code: u16, body: &str) -> HttpError {
        HttpError::Status {
            code,
            url: "https://api.warframe.market/v2/order".to_string(),
            body: body.to_string(),
        }
    }

    #[test]
    fn a_rejected_request_keeps_the_status_for_the_session_refresh() {
        // The frontend refreshes the session when the text contains "401".
        let err = market_error(
            "Order could not be created",
            status_error(401, r#"{"error":"unauthorized"}"#),
        );
        assert_eq!(err.code(), "market.denied");
        assert_eq!(
            err.to_string(),
            "Order could not be created: warframe.market answered 401"
        );
        assert!(err
            .fields()
            .iter()
            .any(|(k, v)| k == "status" && v == "401"));
        assert_eq!(err.causes(), [r#"response: {"error":"unauthorized"}"#]);
    }

    #[test]
    fn statuses_map_to_kinds() {
        let kind = |code| market_error("x", status_error(code, "")).kind();
        assert_eq!(kind(404), hexdesk_diag::Kind::NotFound);
        assert_eq!(kind(429), hexdesk_diag::Kind::Blocked);
        assert_eq!(kind(503), hexdesk_diag::Kind::Unavailable);
        assert_eq!(kind(400), hexdesk_diag::Kind::Invalid);
        assert!(market_error("x", status_error(500, "")).causes().is_empty());
    }

    #[test]
    fn html_pages_are_named_by_their_title() {
        let page = "<!DOCTYPE html><html><head><title>Just a moment...</title></head>
<body>x</body></html>";
        let err = market_error("x", status_error(403, page));
        assert_eq!(
            err.causes(),
            [format!(
                "response: HTML page \"Just a moment...\" ({} bytes)",
                page.len()
            )]
        );
        let err = market_error(
            "x",
            status_error(
                400,
                "{
  \"error\": \"bad\"
}",
            ),
        );
        assert_eq!(err.causes(), [r#"response: { "error": "bad" }"#]);
    }

    #[test]
    fn long_response_bodies_are_cut() {
        let body = "e".repeat(1000);
        let err = market_error("x", status_error(400, &body));
        assert_eq!(err.causes()[0].len(), "response: ".len() + MAX_BODY_IN_LOG);
    }

    #[test]
    fn query_strings_are_left_out_of_logged_urls() {
        assert_eq!(
            strip_query("/v2/orders/item/ash?token=abc"),
            "/v2/orders/item/ash"
        );
        assert_eq!(strip_query("/v2/me"), "/v2/me");
    }
}
