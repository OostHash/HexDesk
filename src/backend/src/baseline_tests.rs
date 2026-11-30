//! Baseline snapshots: what the data pipelines build from recorded upstream
//! bodies.
//!
//! The fixtures in `src/backend/tests/fixtures/baseline` are trimmed copies of
//! real upstream answers, made by `make-fixtures.mts` in that folder. Each test
//! runs a pipeline on them and compares the result with a JSON file in
//! `src/backend/tests/snapshots`. A difference fails the test. Set
//! `UPDATE_SNAPSHOTS=1` to write the current output instead, and review the
//! diff before committing it.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use serde::Serialize;
use serde_json::Value;

use hexdesk_catalogue::Catalogue;

use crate::{pricing, rivens, wfcd, wfm, worldstate};

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/baseline")
}

fn fixture_text(name: &str) -> String {
    let path = fixtures().join(name);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn fixture(name: &str) -> Value {
    serde_json::from_str(&fixture_text(name)).unwrap_or_else(|e| panic!("{name}: {e}"))
}

/// The value with every object's keys sorted, so maps built from a `HashMap`
/// compare the same on every run.
fn canonical(value: Value) -> Value {
    match value {
        Value::Object(map) => {
            let mut entries: Vec<(String, Value)> = map.into_iter().collect();
            entries.sort_by(|a, b| a.0.cmp(&b.0));
            Value::Object(
                entries
                    .into_iter()
                    .map(|(k, v)| (k, canonical(v)))
                    .collect(),
            )
        }
        Value::Array(items) => Value::Array(items.into_iter().map(canonical).collect()),
        other => other,
    }
}

/// Compares `value` with the snapshot `name`, or writes it when
/// `UPDATE_SNAPSHOTS` is set.
fn assert_snapshot(name: &str, value: &impl Serialize) {
    let value = canonical(serde_json::to_value(value).expect("snapshot values serialize"));
    let text = serde_json::to_string_pretty(&value).expect("snapshot values serialize") + "\n";
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/snapshots")
        .join(format!("{name}.json"));
    if std::env::var_os("UPDATE_SNAPSHOTS").is_some() {
        std::fs::create_dir_all(path.parent().expect("the snapshot folder has a parent"))
            .expect("snapshot folder can be created");
        std::fs::write(&path, &text).expect("snapshot can be written");
        return;
    }
    let expected = std::fs::read_to_string(&path).unwrap_or_else(|_| {
        panic!(
            "{} is missing; run with UPDATE_SNAPSHOTS=1 to create it",
            path.display()
        )
    });
    assert!(
        expected.replace("\r\n", "\n") == text,
        "{name} differs from {}; run with UPDATE_SNAPSHOTS=1 to update it and review the diff",
        path.display()
    );
}

/// The relic reward names from the wiki fixtures.
fn wiki_reward_names() -> HashSet<String> {
    hexdesk_catalogue::sources::wiki::parse_reward_names(
        Some(&fixture_text("wiki/void-module.json")),
        Some(&fixture_text("wiki/by-relic.json")),
    )
}

/// The catalogue built from the WFCD, Public Export Plus and wiki fixtures,
/// with the bundled corrections.
fn build_catalogue() -> Catalogue {
    let bodies: HashMap<&str, Value> = wfcd::CATEGORIES
        .iter()
        .map(|c| (*c, fixture(&format!("wfcd/{c}.json"))))
        .collect();
    let categories: Vec<(&str, &Value)> =
        wfcd::CATEGORIES.iter().map(|c| (*c, &bodies[c])).collect();
    let recipes = fixture("wfcd/ExportRecipes.json");
    let syndicates = fixture("wfcd/syndicates.json");
    let resources = fixture("wfcd/ExportResources.json");
    let dict = fixture("wfcd/dict_en.json");
    let ducat_exceptions = fixture("wfcd/DucatExceptions.json");
    let corrections =
        crate::app_state::load_corrections(Path::new("no user corrections in a test"));
    Catalogue::build(
        hexdesk_catalogue::Bodies {
            categories: &categories,
            recipes: Some(&recipes),
            syndicates: Some(&syndicates),
            relics: Some(&bodies["Relics"]),
            resources: Some(&resources),
            dict: Some(&dict),
            ducat_exceptions: Some(&ducat_exceptions),
        },
        wiki_reward_names(),
        corrections,
    )
    .expect("the catalogue builds from the fixtures")
}

#[test]
fn catalogue() {
    let result = build_catalogue();
    let mut list = result.list.clone();
    list.sort_by(|a, b| a.unique_name.cmp(&b.unique_name));

    let mut wfcd_items = result.items.clone();
    wfcd_items.sort_by(|a, b| a.unique_name.cmp(&b.unique_name));
    assert_snapshot("catalogue-wfcd-items", &wfcd_items);
    assert_snapshot("catalogue-items", &list);
    assert_snapshot("catalogue-recipes", &result.recipes);
    assert_snapshot("catalogue-relic-drops", &result.relic_drops);
    assert_snapshot("catalogue-relic-rewards", &result.relic_rewards);
    assert_snapshot("catalogue-blueprint-names", &result.blueprint_names);
    assert_snapshot("catalogue-syndicates", &result.syndicate_catalog);
    assert_snapshot("catalogue-dispositions", &result.weapon_dispositions);

    let sorted = |mut list: Vec<hexdesk_catalogue::CatalogItem>| {
        list.sort_by(|a, b| a.unique_name.cmp(&b.unique_name));
        list
    };
    assert_snapshot("catalogue-weapons", &sorted(result.weapons()));
    assert_snapshot("catalogue-relics", &result.relics());
    assert_snapshot("catalogue-prime-sets", &result.prime_sets());
    assert_snapshot("catalogue-craftable", &sorted(result.craftable()));
    let mut detailed: Vec<&str> = result
        .items
        .iter()
        .map(|i| i.unique_name.as_str())
        .filter(|u| result.details.get(u).is_some())
        .collect();
    detailed.sort();
    assert_snapshot("catalogue-detailed-items", &detailed);

    let mut wiki_names: Vec<String> = result.wiki_reward_names.into_iter().collect();
    wiki_names.sort();
    assert_snapshot("catalogue-wiki-reward-names", &wiki_names);
}

#[test]
fn bulk_prices() {
    let items: Vec<Value> = serde_json::from_value(fixture("pricing/items.json"))
        .expect("the pricing items fixture is a list");
    let (by_name, by_slug) =
        pricing::parse_bulk_prices(items, &fixture("pricing/price_history_latest.json"));
    assert_snapshot(
        "bulk-prices",
        &serde_json::json!({ "by_name": by_name, "by_slug": by_slug }),
    );
}

#[test]
fn market() {
    let mut items = wfm::parse_items(&fixture("market/items.json"))
        .unwrap_or_else(|_| panic!("the market items fixture parses"));
    items.sort_by(|a, b| a.url_name.cmp(&b.url_name));
    assert_snapshot("market-items", &items);

    let prices: HashMap<&str, Option<u32>> = ["ash_prime_set", "serration"]
        .into_iter()
        .map(|slug| {
            let stats = fixture(&format!("market/statistics-{slug}.json"));
            (slug, wfm::price_from_statistics(&stats))
        })
        .collect();
    assert_snapshot("market-prices", &prices);
}

#[test]
fn worldstate() {
    worldstate::init_lookups(
        &fixture("worldstate/languages.json"),
        &fixture("worldstate/solNodes.json"),
    );
    let raw = fixture("worldstate/worldState.json");
    // The time the fixture was recorded, so timers come out as they did then.
    let now_ms = raw["Time"].as_i64().expect("the worldstate has a time") * 1000;
    let names: HashMap<String, String> = build_catalogue()
        .items
        .into_iter()
        .map(|i| (i.unique_name, i.name))
        .collect();
    assert_snapshot(
        "worldstate",
        &worldstate::parse_worldstate_value(&raw, now_ms, &names),
    );
    assert_snapshot(
        "worldstate-news",
        &worldstate::parse_news(&fixture("worldstate/steam-news.json")),
    );
}

#[test]
fn riven_database() {
    let mut database = HashMap::new();
    for gid in ["0", "1505239276", "1413904270", "289737427", "965095749"] {
        database.extend(rivens::parse_riven_csv(&fixture_text(&format!(
            "rivens/tab-{gid}.csv"
        ))));
    }
    assert_snapshot("riven-database", &database);
}
