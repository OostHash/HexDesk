//! The warframe.market item list, and the market item of each catalogue item.

use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

use hexdesk_catalogue::Catalogue;
use hexdesk_market::{MarketIndex, MarketItem};
use hexdesk_model::ItemId;
use tauri::{Emitter, Manager, State};
use tracing::{info, warn};

use crate::app_state::AppState;
use crate::{cache, events};

/// Where the last `/v2/items` answer is kept, and the ETag it came with.
const ITEMS_FILE: &str = "market_items.json";
const ETAG_FILE: &str = "market_items.etag";

/// What warframe.market lists a catalogue item as.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MarketEntry {
    /// The item itself; `None` when the market lists only its set.
    pub item: Option<MarketItem>,
    /// The set the item builds, for a prime item.
    pub set: Option<MarketItem>,
}

/// The index of the stored `/v2/items` answer; empty when none is stored.
pub(crate) fn load_index(cache_dir: &Path) -> MarketIndex {
    std::fs::read(cache_dir.join(ITEMS_FILE))
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .and_then(|json| MarketIndex::parse(&json))
        .unwrap_or_default()
}

/// The market entry of every catalogue item warframe.market lists. See
/// [`entry_of`].
pub(crate) fn entries(catalogue: &Catalogue, index: &MarketIndex) -> HashMap<String, MarketEntry> {
    let crafted_by = crafted_by(catalogue);
    catalogue
        .list
        .iter()
        .filter(|i| i.tradeable_wfm != Some(false))
        .filter_map(|i| {
            let entry = lookup(catalogue, &crafted_by, index, &i.unique_name)?;
            Some((i.unique_name.clone(), entry))
        })
        .collect()
}

/// What warframe.market lists `unique_name` as. An item the market lists
/// only as its blueprint, or a blueprint it lists only as what it crafts,
/// takes that entry. `None` when the market lists neither.
pub(crate) fn entry_of(
    catalogue: &Catalogue,
    index: &MarketIndex,
    unique_name: &str,
) -> Option<MarketEntry> {
    lookup(catalogue, &crafted_by(catalogue), index, unique_name)
}

/// The path of a caught fish without its size: the market lists each fish
/// once, as the fish of no size (`...FishItemLarge` and `...FishBLargeItem`
/// are `...FishItem` and `...FishBItem` there).
fn unsized_fish(unique_name: &str) -> Option<String> {
    if !unique_name.contains("/Fish/") {
        return None;
    }
    ["Large", "Medium", "Small"].into_iter().find_map(|size| {
        if let Some(base) = unique_name.strip_suffix(size) {
            return Some(base.to_string());
        }
        let base = unique_name.strip_suffix("Item")?.strip_suffix(size)?;
        Some(format!("{base}Item"))
    })
}

/// result → the blueprint that crafts it.
fn crafted_by(catalogue: &Catalogue) -> HashMap<&str, &str> {
    catalogue
        .blueprint_results
        .iter()
        .map(|(bp, result)| (result.as_str(), bp.as_str()))
        .collect()
}

fn lookup(
    catalogue: &Catalogue,
    crafted_by: &HashMap<&str, &str>,
    index: &MarketIndex,
    unique_name: &str,
) -> Option<MarketEntry> {
    let id = ItemId::from_path(unique_name);
    let mut related: Vec<ItemId> = [
        catalogue
            .blueprint_results
            .get(unique_name)
            .map(String::as_str),
        crafted_by.get(unique_name).copied(),
    ]
    .into_iter()
    .flatten()
    .map(ItemId::from_path)
    .collect();
    related.extend(unsized_fish(unique_name).map(|p| ItemId::from_path(&p)));
    let entry = MarketEntry {
        item: index.item_or_related(&id, &related).cloned(),
        set: index.set(&id).cloned(),
    };
    (entry.item.is_some() || entry.set.is_some()).then_some(entry)
}

/// The market entry of every catalogue item warframe.market lists, by
/// unique name.
#[tauri::command]
pub(crate) fn get_market_items(state: State<AppState>) -> HashMap<String, MarketEntry> {
    entries(&state.catalogue(), &state.market())
}

/// Daily: downloads the item list when it changed, keeps it on disk and
/// publishes its index.
pub fn refresh_market_items(app: &tauri::AppHandle, force: bool) -> Result<(), String> {
    let state = app.state::<AppState>();
    let dir = crate::paths::cache_dir();
    let stored_etag = std::fs::read_to_string(dir.join(ETAG_FILE)).ok();
    let send_etag = if force || state.market().is_empty() {
        None
    } else {
        stored_etag.as_deref()
    };
    let fetched = cache::get_conditional(&hexdesk_market::api::items().url, send_etag);
    let status = |source, warning: Option<String>| {
        cache::set_status(
            "market-items",
            cache::CacheStatus {
                source,
                last_updated: Some(cache::now_unix()),
                warning,
            },
        )
    };
    let (body, etag) = match fetched {
        Ok(cache::Fetched::NotModified) => {
            status(cache::Source::Fresh, None);
            return Ok(());
        }
        Ok(cache::Fetched::New(body, etag)) => (body, etag),
        Err(e) => {
            let source = if state.market().is_empty() {
                cache::Source::Fallback
            } else {
                cache::Source::Stale
            };
            status(
                source,
                Some(format!("market items: the refresh failed: {e}")),
            );
            return Err(e);
        }
    };
    let index = serde_json::from_str(&body)
        .ok()
        .and_then(|json| MarketIndex::parse(&json))
        .ok_or_else(|| "market items: the answer lists no items".to_string())?;
    if let Err(e) = hexdesk_persist::atomic_write(&dir.join(ITEMS_FILE), body.as_bytes()) {
        warn!("cannot store the market items: {e}");
    }
    match etag {
        Some(tag) => {
            let _ = hexdesk_persist::atomic_write(&dir.join(ETAG_FILE), tag.as_bytes());
        }
        None => {
            let _ = std::fs::remove_file(dir.join(ETAG_FILE));
        }
    }
    info!(target: "hexdesk::market", items = index.len(), "market items refreshed");
    state.publish_market(Arc::new(index));
    status(cache::Source::Refreshed, None);
    // The screens read slugs with the catalogue, so they refresh on this event.
    let _ = app.emit(events::CATALOGUE_UPDATED, state.catalogue().items.len());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn catalogue_with(items: &[(&str, &str)], blueprints: &[(&str, &str)]) -> Catalogue {
        let mut catalogue = crate::catalogue::load_catalogue(Path::new("none"), HashMap::new());
        catalogue.list = items
            .iter()
            .map(|(u, n)| hexdesk_catalogue::CatalogItem {
                unique_name: u.to_string(),
                name: n.to_string(),
                category: "Misc".into(),
                image_name: None,
                vaulted: None,
                ducats: None,
                mastery_req: None,
                max_level_cap: None,
                masterable: None,
                tradeable_wfm: None,
                source_type: None,
            })
            .collect();
        catalogue.blueprint_results = blueprints
            .iter()
            .map(|(b, r)| (b.to_string(), r.to_string()))
            .collect();
        catalogue
    }

    #[test]
    fn items_take_their_own_entry_else_their_blueprint_or_result() {
        let index = MarketIndex::parse(&json!([
            { "slug": "lua_madurai_lens", "gameRef": "/Lens" },
            { "slug": "lex_prime_set", "gameRef": "/Lex", "tags": ["set"] },
            { "slug": "voidrig_casing_blueprint", "gameRef": "/CasingBlueprint" },
        ]))
        .expect("the list parses");
        let catalogue = catalogue_with(
            &[
                ("/LensBlueprint", "Lua Madurai Lens Blueprint"),
                ("/Lex", "Lex Prime"),
                ("/Casing", "Voidrig Casing"),
                ("/Twitch", "Twitch"),
            ],
            &[("/LensBlueprint", "/Lens"), ("/CasingBlueprint", "/Casing")],
        );
        let entries = entries(&catalogue, &index);
        let slug = |u: &str| entries[u].item.as_ref().map(|m| m.slug.as_str());
        assert_eq!(slug("/LensBlueprint"), Some("lua_madurai_lens"));
        assert_eq!(slug("/Casing"), Some("voidrig_casing_blueprint"));
        assert_eq!(slug("/Lex"), None);
        assert_eq!(
            entries["/Lex"].set.as_ref().map(|m| m.slug.as_str()),
            Some("lex_prime_set")
        );
        assert!(!entries.contains_key("/Twitch"), "no name matching");
    }

    #[test]
    fn a_fish_of_any_size_is_the_fish() {
        assert_eq!(
            unsized_fish("/Lotus/Types/Items/Fish/Deimos/InfestedCommonDFishItemLarge").as_deref(),
            Some("/Lotus/Types/Items/Fish/Deimos/InfestedCommonDFishItem")
        );
        assert_eq!(
            unsized_fish("/Lotus/Types/Items/Fish/Solaris/CorpusWarmCommonFishBMediumItem")
                .as_deref(),
            Some("/Lotus/Types/Items/Fish/Solaris/CorpusWarmCommonFishBItem")
        );
        assert_eq!(
            unsized_fish("/Lotus/Types/Items/Fish/Solaris/CorpusWarmCommonFishBItem"),
            None
        );
        assert_eq!(unsized_fish("/Lotus/Weapons/LargeSword"), None);
    }
}
