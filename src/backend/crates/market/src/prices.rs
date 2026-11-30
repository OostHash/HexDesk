//! The one store of market prices, by slug, each with where it came from and
//! when.

use std::collections::HashMap;

/// Where a price came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Provider {
    /// The item's own warframe.market statistics.
    Live,
    /// The HexDeskPricing bulk price of the day.
    Bulk,
}

/// One price.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Price {
    /// Platinum; `None` when warframe.market does not list the item.
    pub plat: Option<u32>,
    pub provider: Provider,
    /// When it was fetched, in Unix seconds.
    pub at: u64,
}

/// How long a live price stays current.
const LIVE_TTL: u64 = 6 * 60 * 60;
/// How long "not listed" stays current before the item is asked again.
const UNLISTED_TTL: u64 = 60 * 60;
/// How long a bulk price stays current: the mirror publishes once a day.
const BULK_TTL: u64 = 26 * 60 * 60;

impl Price {
    /// Whether the price is still current at `now`.
    pub fn is_current(&self, now: u64) -> bool {
        let ttl = match (self.provider, self.plat) {
            (Provider::Bulk, _) => BULK_TTL,
            (Provider::Live, Some(_)) => LIVE_TTL,
            (Provider::Live, None) => UNLISTED_TTL,
        };
        now.saturating_sub(self.at) < ttl
    }
}

/// Prices by slug.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct PriceStore {
    by_slug: HashMap<String, Price>,
}

impl PriceStore {
    /// The current price of `slug`, if there is one.
    pub fn get(&self, slug: &str, now: u64) -> Option<Price> {
        self.by_slug
            .get(slug)
            .copied()
            .filter(|p| p.is_current(now))
    }

    /// Stores a price fetched from the item's own statistics.
    pub fn set_live(&mut self, slug: String, plat: Option<u32>, now: u64) {
        self.by_slug.insert(
            slug,
            Price {
                plat,
                provider: Provider::Live,
                at: now,
            },
        );
    }

    /// Stores the bulk prices of the day. A current live price is kept: it is
    /// the item's own and newer.
    pub fn set_bulk(&mut self, prices: HashMap<String, u32>, now: u64) {
        for (slug, plat) in prices {
            let live = self
                .by_slug
                .get(&slug)
                .is_some_and(|p| p.provider == Provider::Live && p.is_current(now));
            if !live {
                self.by_slug.insert(
                    slug,
                    Price {
                        plat: Some(plat),
                        provider: Provider::Bulk,
                        at: now,
                    },
                );
            }
        }
    }

    /// Drops the price of `slug`, so it is fetched again.
    pub fn forget(&mut self, slug: &str) {
        self.by_slug.remove(slug);
    }

    /// Every current price, by slug.
    pub fn current(&self, now: u64) -> HashMap<String, Option<u32>> {
        self.by_slug
            .iter()
            .filter(|(_, p)| p.is_current(now))
            .map(|(slug, p)| (slug.clone(), p.plat))
            .collect()
    }

    /// Whether any bulk price is still current.
    pub fn has_bulk(&self, now: u64) -> bool {
        self.by_slug
            .values()
            .any(|p| p.provider == Provider::Bulk && p.is_current(now))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prices_expire_by_provider_and_listing() {
        let mut store = PriceStore::default();
        store.set_live("listed".into(), Some(10), 0);
        store.set_live("unlisted".into(), None, 0);
        store.set_bulk(HashMap::from([("bulk".into(), 5)]), 0);
        let hour = 60 * 60;
        assert_eq!(store.get("listed", 5 * hour).and_then(|p| p.plat), Some(10));
        assert!(store.get("unlisted", hour).is_none());
        assert!(store.get("listed", 6 * hour).is_none());
        assert_eq!(
            store.get("bulk", 25 * hour).map(|p| p.provider),
            Some(Provider::Bulk)
        );
        assert!(!store.has_bulk(27 * hour));
    }

    #[test]
    fn a_bulk_price_never_replaces_a_current_live_one() {
        let mut store = PriceStore::default();
        store.set_live("ash_prime_set".into(), Some(80), 100);
        store.set_bulk(
            HashMap::from([("ash_prime_set".into(), 60), ("lex_prime_set".into(), 30)]),
            200,
        );
        assert_eq!(
            store.get("ash_prime_set", 200).and_then(|p| p.plat),
            Some(80)
        );
        assert_eq!(
            store.get("lex_prime_set", 200).and_then(|p| p.plat),
            Some(30)
        );
        store.forget("ash_prime_set");
        assert!(store.get("ash_prime_set", 200).is_none());
        assert_eq!(store.current(200).len(), 1);
    }
}
