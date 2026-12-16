//! Commands for item cards, the item window and the lists: card facts of
//! mods and arcanes, the view of one item and the summaries of every listed
//! item (`src/backend/crates/data`).

use std::collections::HashMap;

use hexdesk_catalogue::rules::prime_set_prefix;
use hexdesk_catalogue::{CatalogItem, Catalogue};
use hexdesk_data::{Copies, Holdings, InventoryCounts, ItemSummary, ItemView, ModGroupCounts};
use hexdesk_items::CardMeta;
use hexdesk_market::entries;
use hexdesk_model::ItemId;
use tauri::State;

use crate::app::state::AppState;

/// The catalogue list, with the items the player owns that the catalogue
/// does not know yet: named from the Public Export when it has them, and
/// blueprints otherwise named from their path.
pub(crate) fn listed_items(state: &AppState) -> Vec<CatalogItem> {
    let catalogue = state.catalogue.current();
    let owned_paths: Vec<String> = state
        .inventory
        .quantities
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .keys()
        .cloned()
        .collect();
    let mut list = catalogue.list.clone();
    if let Some(names) = crate::runtime::export_names::items() {
        // Mods, arcanes and unique items such as Warframes and weapons are
        // held apart from the stackable items.
        let inventory = &state.inventory;
        let mut every_owned = owned_paths.clone();
        every_owned.extend(
            inventory
                .mods
                .lock()
                .unwrap_or_else(|error| error.into_inner())
                .keys()
                .cloned(),
        );
        every_owned.extend(
            inventory
                .unique
                .lock()
                .unwrap_or_else(|error| error.into_inner())
                .keys()
                .cloned(),
        );
        list.extend(hexdesk_catalogue::owned_named_items(
            &list,
            &every_owned,
            &catalogue.corrections,
            |path| {
                names.get(path).map(|item| hexdesk_catalogue::NamedItem {
                    name: &item.name,
                    table: item.table.key(),
                    product_category: item.product_category.as_deref().unwrap_or(""),
                })
            },
        ));
    }
    list.extend(hexdesk_catalogue::owned_blueprints(&list, &owned_paths));
    list
}

#[tauri::command]
pub(crate) fn get_all_items(state: State<AppState>) -> Vec<CatalogItem> {
    listed_items(&state)
}

/// The requested items plus all items from the same Prime sets.
#[tauri::command]
pub(crate) fn get_items_by_paths(paths: Vec<String>, state: State<AppState>) -> Vec<CatalogItem> {
    let all = listed_items(&state);
    let requested: std::collections::HashSet<ItemId> =
        paths.iter().map(|path| ItemId::from_path(path)).collect();
    let prefixes: Vec<String> = all
        .iter()
        .filter(|item| requested.contains(&ItemId::from_path(&item.unique_name)))
        .filter_map(|item| prime_set_prefix(&item.name))
        .collect();

    all.into_iter()
        .filter(|item| {
            requested.contains(&ItemId::from_path(&item.unique_name))
                || prefixes
                    .iter()
                    .any(|prefix| item.name.to_lowercase().starts_with(&prefix.to_lowercase()))
        })
        .collect()
}

#[tauri::command]
pub(crate) fn get_item_list_status(state: State<AppState>) -> serde_json::Value {
    let catalogue = state.catalogue.current();
    let sample: Vec<&String> = catalogue.recipes.keys().take(3).collect();
    serde_json::json!({
        "count": catalogue.items.len(),
        "recipe_count": catalogue.recipes.len(),
        "recipe_sample": sample,
    })
}

/// Card facts (rarity, polarity, compatibility, augment) of every mod and
/// arcane, by unique name.
#[tauri::command]
pub(crate) fn get_card_meta(state: State<'_, AppState>) -> HashMap<String, CardMeta> {
    state.catalogue.current().details.card_metas()
}

/// What the player owns now: the counts of the last scan with the rewards
/// since, unique items and mods.
pub(crate) fn holdings(state: &AppState) -> Holdings {
    let mut quantities = state
        .inventory
        .quantities
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    for (path, &n) in state
        .inventory
        .unique
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .iter()
    {
        quantities.entry(path.clone()).or_insert(n);
    }
    let mods: HashMap<String, Copies> = state
        .inventory
        .mods
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .iter()
        .map(|(path, mc)| {
            quantities.entry(path.clone()).or_insert(mc.total);
            let copies = Copies {
                total: mc.total,
                by_rank: mc.by_rank.iter().map(|(&r, &n)| (r, n)).collect(),
            };
            (path.clone(), copies)
        })
        .collect();
    let player = state.inventory.player();
    let mastery = player
        .items
        .iter()
        .filter(|(_, item)| item.mastery_rank > 0)
        .map(|(id, item)| (id.to_string(), item.mastery_rank))
        .collect();
    let subsumed = player.consumed_suits().into_iter().collect();
    Holdings {
        quantities,
        mods,
        mastery,
        subsumed,
    }
}

/// One item as the item window shows it: details, copies owned, the relics
/// that drop it and the parts it is built from.
#[tauri::command]
pub(crate) fn get_item_view(unique_name: String, state: State<'_, AppState>) -> ItemView {
    hexdesk_data::item_view(&state.catalogue.current(), &holdings(&state), &unique_name)
}

/// Every item with what the player owns of it, its market slug and its
/// current price.
#[tauri::command]
pub(crate) fn get_item_summaries(state: State<'_, AppState>) -> Vec<ItemSummary> {
    priced(&state, all_summaries(&state))
}

/// The Items tab's list: the summaries with only the first of a display name
/// the player owns none of, with their current price.
#[tauri::command]
pub(crate) fn get_listed_items(state: State<'_, AppState>) -> Vec<ItemSummary> {
    priced(&state, hexdesk_data::listed(all_summaries(&state)))
}

/// The summaries with their current price and ducats per platinum.
fn priced(state: &AppState, mut summaries: Vec<ItemSummary>) -> Vec<ItemSummary> {
    let prices = state.market.item_prices(&state.catalogue.current());
    hexdesk_data::with_prices(&mut summaries, &prices);
    summaries
}

/// Owned and total listed items per category, and the ranks owned mods have.
#[tauri::command]
pub(crate) fn get_inventory_counts(state: State<'_, AppState>) -> InventoryCounts {
    hexdesk_data::inventory_counts(&hexdesk_data::listed(all_summaries(&state)))
}

/// Every catalogue item with what the player owns, and how Mods & Arcanes
/// files each mod and arcane.
fn all_summaries(state: &AppState) -> Vec<ItemSummary> {
    let catalogue = state.catalogue.current();
    let relic_drops = named_relic_drops(&catalogue);
    let mut summaries =
        hexdesk_data::item_summaries(listed_items(state), &holdings(state), &market_slugs(state));
    hexdesk_data::with_sources(&mut summaries, &catalogue.syndicate_catalog, &relic_drops);
    hexdesk_data::with_mod_info(&mut summaries, &catalogue.details.card_metas());
    summaries
}

/// Owned and total items per Mods & Arcanes navigator entry.
#[tauri::command]
pub(crate) fn get_mod_group_counts(state: State<'_, AppState>) -> ModGroupCounts {
    hexdesk_data::mod_group_counts(&all_summaries(&state))
}

fn craftable_summaries(state: &AppState) -> Vec<ItemSummary> {
    let catalogue = state.catalogue.current();
    let relic_drops = named_relic_drops(&catalogue);
    let mut summaries = hexdesk_data::item_summaries(
        catalogue.craftable(),
        &holdings(state),
        &market_slugs(state),
    );
    hexdesk_data::with_sources(&mut summaries, &catalogue.syndicate_catalog, &relic_drops);
    summaries
}

/// Item paths to the display names of the relics that drop them.
fn named_relic_drops(catalogue: &Catalogue) -> HashMap<String, Vec<String>> {
    let mut names = HashMap::new();
    for relic in catalogue.relics() {
        names.insert(relic.unique_name.clone(), relic.full_name.clone());
        for id in relic.refinements.iter().flatten() {
            names.insert(id.clone(), relic.full_name.clone());
        }
    }
    catalogue
        .relic_drops
        .iter()
        .map(|(item, relics)| {
            let names = relics
                .iter()
                .filter_map(|relic| names.get(relic).cloned())
                .collect();
            (item.clone(), names)
        })
        .collect()
}

/// Every craftable item with what the player owns of it.
#[tauri::command]
pub(crate) fn get_craftable_items(state: State<AppState>) -> Vec<hexdesk_data::CraftableItem> {
    craftable_summaries(&state)
        .into_iter()
        .map(hexdesk_data::craftable_item)
        .collect()
}

/// Collected and total craftable items per category, and `All`.
#[tauri::command]
pub(crate) fn get_foundry_progress(
    state: State<AppState>,
) -> std::collections::BTreeMap<String, hexdesk_data::Progress> {
    hexdesk_data::foundry_progress(&craftable_summaries(&state))
}

/// The items the Foundry `jobs` are building, by unique name.
#[tauri::command]
pub(crate) fn get_building_items(state: State<AppState>, jobs: Vec<String>) -> Vec<String> {
    hexdesk_data::building_items(
        jobs.iter().map(String::as_str),
        &state.catalogue.current().recipes,
    )
    .into_iter()
    .collect()
}

#[tauri::command]
pub(crate) fn get_recipes_bulk(
    state: State<AppState>,
    unique_names: Vec<String>,
) -> HashMap<String, hexdesk_data::Recipe> {
    let catalogue = state.catalogue.current();
    let holdings = holdings(&state);
    unique_names
        .into_iter()
        .map(|name| {
            let recipe = hexdesk_data::recipe(&catalogue, &holdings, &name);
            (name, recipe)
        })
        .collect()
}

/// Every Prime item with its relic parts and owned counts.
#[tauri::command]
pub(crate) fn get_prime_sets(state: State<AppState>) -> Vec<hexdesk_data::SetSummary> {
    let (slugs, set_slugs) = market_slugs_of(&state);
    hexdesk_data::set_summaries(
        &state.catalogue.current(),
        &holdings(&state),
        &slugs,
        &set_slugs,
    )
}

/// Prime sets per navigator entry, and the ducats in owned parts.
#[tauri::command]
pub(crate) fn get_set_counts(state: State<AppState>) -> hexdesk_data::SetCounts {
    hexdesk_data::set_counts(&get_prime_sets(state))
}

/// What every prime set fetches, by set name, at the current market prices
/// and the player's sell-from prices.
#[tauri::command]
pub(crate) fn get_set_values(state: State<AppState>) -> HashMap<String, hexdesk_data::SetValue> {
    let sets = get_prime_sets(state.clone());
    let prices = state
        .market
        .prices
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .current(crate::app::clock::now_unix());
    hexdesk_data::set_values(&sets, &prices, &sell_from(&state))
}

/// The sell-from prices with the defaults filled in, and the range a price
/// may take.
#[derive(serde::Serialize)]
pub(crate) struct SellFromTable {
    table: hexdesk_data::SellFrom,
    tiers: [u32; 5],
    min: u32,
    max: u32,
}

#[tauri::command]
pub(crate) fn get_sell_from(state: State<AppState>) -> SellFromTable {
    let (min, max) = hexdesk_data::SELL_FROM_RANGE;
    SellFromTable {
        table: sell_from(&state),
        tiers: hexdesk_data::DUCAT_TIERS,
        min,
        max,
    }
}

/// The player's sell-from prices from the `sellFrom` setting.
fn sell_from(state: &AppState) -> hexdesk_data::SellFrom {
    let settings = state.settings.snapshot();
    hexdesk_data::SellFrom::from_setting(
        settings.get("sellFrom").unwrap_or(&serde_json::Value::Null),
    )
}

/// Every relic with its rewards and owned counts.
#[tauri::command]
pub(crate) fn get_relics(state: State<AppState>) -> Vec<hexdesk_data::RelicView> {
    hexdesk_data::relic_views(&state.catalogue.current(), &holdings(&state))
}

/// How many relics there are and how many the player owns.
#[tauri::command]
pub(crate) fn get_relic_counts(state: State<AppState>) -> hexdesk_data::RelicCounts {
    hexdesk_data::relic_counts(&hexdesk_data::relic_views(
        &state.catalogue.current(),
        &holdings(&state),
    ))
}

/// The player's relics per fissure tier; `None` without inventory data.
#[tauri::command]
pub(crate) fn get_fissure_relics(
    state: State<AppState>,
) -> Option<Vec<hexdesk_data::FissureRelics>> {
    let catalogue = state.catalogue.current();
    let holdings = holdings(&state);
    let views = hexdesk_data::relic_views(&catalogue, &holdings);
    let prices = state.market.item_prices(&catalogue);
    let values = hexdesk_data::relic_values(&catalogue.relics(), &prices);
    hexdesk_data::fissure_relics(&views, &values, &holdings)
}

/// What running every relic is worth at the current market prices, by the
/// Intact relic's unique name.
#[tauri::command]
pub(crate) fn get_relic_values(
    state: State<AppState>,
) -> HashMap<String, hexdesk_data::RelicValue> {
    let catalogue = state.catalogue.current();
    let prices = state.market.item_prices(&catalogue);
    hexdesk_data::relic_values(&catalogue.relics(), &prices)
}

/// The chance of each reward rarity per refinement.
#[tauri::command]
pub(crate) fn get_drop_rates() -> HashMap<&'static str, HashMap<&'static str, f64>> {
    hexdesk_data::drop_rates()
}

/// The warframe.market slug of every catalogue item the market lists.
pub(crate) fn market_slugs(state: &AppState) -> HashMap<String, String> {
    market_slugs_of(state).0
}

/// The market slugs of the catalogue items and of the sets they build, by
/// unique name.
pub(crate) fn market_slugs_of(
    state: &AppState,
) -> (HashMap<String, String>, HashMap<String, String>) {
    let mut items = HashMap::new();
    let mut sets = HashMap::new();
    for (id, entry) in entries(&state.catalogue.current(), &state.market.index()) {
        if let Some(set) = entry.set {
            sets.insert(id.clone(), set.slug);
        }
        if let Some(item) = entry.item {
            items.insert(id, item.slug);
        }
    }
    (items, sets)
}

/// The relics that drop each of `unique_names`, with how many of each the
/// player owns per refinement.
#[tauri::command]
pub(crate) fn get_relic_sources(
    unique_names: Vec<String>,
    state: State<'_, AppState>,
) -> HashMap<String, Vec<hexdesk_data::RelicSource>> {
    hexdesk_data::relic_sources_of(&state.catalogue.current(), &holdings(&state), &unique_names)
}
