//! The warframe.market item list, prices and the top-items cache.

use std::time::{Duration, Instant};

use hexdesk_diag::DiagError;
use hexdesk_market::{api, parse};

use super::http::{
    fail, invalid, market_error, send, send_timeout, unreadable, HttpError, ReadBody,
};
use super::{Wfm, WfmItem, WfmTopItem};

impl Wfm {
    // ── Item list ─────────────────────────────────────────────────────────────

    /// The full warframe.market item list.
    pub fn items(&self) -> Result<Vec<WfmItem>, DiagError> {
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
        send_timeout(&api::items(), Duration::from_secs(15))
            .ok()
            .and_then(|r| r.into_json::<serde_json::Value>().ok())
            .map(|json| parse::prime_sets(&json))
            .unwrap_or_default()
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
