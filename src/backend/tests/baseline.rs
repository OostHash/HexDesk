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

use hexdesk_catalogue::sources::CATEGORIES;
use hexdesk_catalogue::Catalogue;

/// Bundled corrections, embedded the same way the application loads them.
const BUNDLED_CORRECTIONS: &str = include_str!("../resources/corrections.json");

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
    let bodies: HashMap<&str, Value> = CATEGORIES
        .iter()
        .map(|c| (*c, fixture(&format!("wfcd/{c}.json"))))
        .collect();
    let categories: Vec<(&str, &Value)> = CATEGORIES.iter().map(|c| (*c, &bodies[c])).collect();
    let recipes = fixture("wfcd/ExportRecipes.json");
    let syndicates = fixture("wfcd/syndicates.json");
    let resources = fixture("wfcd/ExportResources.json");
    let dict = fixture("wfcd/dict_en.json");
    let ducat_exceptions = fixture("wfcd/DucatExceptions.json");
    let corrections = hexdesk_catalogue::merge_corrections(BUNDLED_CORRECTIONS, None);
    Catalogue::build(
        hexdesk_catalogue::Bodies {
            categories: &categories,
            recipes: Some(&recipes),
            syndicates: Some(&syndicates),
            export_syndicates: None,
            relics: Some(&bodies["Relics"]),
            resources: Some(&resources),
            dict: Some(&dict),
            ducat_exceptions: Some(&ducat_exceptions),
            vendors: None,
            bundles: None,
            nightwave: None,
            rewards: None,
            drop_tables: None,
            challenges: None,
            credit_bundles: None,
            vendor_name_tables: &[],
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
    let by_slug = hexdesk_market::bulk::parse(
        &fixture("pricing/items.json"),
        &fixture("pricing/price_history_latest.json"),
    )
    .expect("the pricing fixtures are usable");
    assert_snapshot("bulk-prices", &by_slug);
}

#[test]
fn market() {
    let mut items = hexdesk_market::parse::items(&fixture("market/items.json"))
        .expect("the market items fixture parses");
    items.sort_by(|a, b| a.url_name.cmp(&b.url_name));
    assert_snapshot("market-items", &items);

    let prices: HashMap<&str, Option<u32>> = ["ash_prime_set", "serration"]
        .into_iter()
        .map(|slug| {
            let stats = fixture(&format!("market/statistics-{slug}.json"));
            (slug, hexdesk_market::parse::price(&stats))
        })
        .collect();
    assert_snapshot("market-prices", &prices);
}

#[test]
fn worldstate() {
    let lookups = hexdesk_worldstate::Names::new(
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
        &hexdesk_worldstate::parse(&raw, now_ms, &lookups, &names, &HashMap::new(), None),
    );
    assert_snapshot(
        "worldstate-news",
        &hexdesk_worldstate::parse_news(&fixture("worldstate/steam-news.json")),
    );
}

#[test]
fn riven_database() {
    let tabs: HashMap<u64, String> = hexdesk_rivens::api::TABS
        .iter()
        .map(|&gid| (gid, fixture_text(&format!("rivens/tab-{gid}.csv"))))
        .collect();
    let database = hexdesk_rivens::Database::from_tabs(&tabs).expect("every tab lists weapons");
    assert_snapshot("riven-database", database.entries());
}

/// The item window's view joins the catalogue with what the player owns.
mod item_view {
    use std::collections::{BTreeMap, HashMap};

    use hexdesk_data::{item_view, Copies, Holdings};

    use super::build_catalogue;

    #[test]
    fn relics_carry_the_owned_refinements_and_owned_relics_come_first() {
        let catalogue = build_catalogue();
        let relics = catalogue.relics();
        let (relic, reward) = relics
            .iter()
            .find_map(|r| {
                r.refinements[0]
                    .is_some()
                    .then_some((r, r.rewards.first()?))
            })
            .expect("a relic with a reward");
        let intact = relic.refinements[0].clone().unwrap();
        let holdings = Holdings {
            quantities: HashMap::from([(intact, 2)]),
            ..Holdings::default()
        };

        let view = item_view(&catalogue, &holdings, &reward.unique_name);

        let first = view.relics.first().expect("the reward drops from a relic");
        assert_eq!(first.relic.unique_name, relic.unique_name);
        assert_eq!(first.owned.intact, 2);
        assert_eq!(first.owned.total, 2);
        assert!(view.relics[1..].iter().all(|s| s.owned.total == 0));
    }

    #[test]
    fn components_carry_their_names_and_owned_counts() {
        let catalogue = build_catalogue();
        let (item, crafting) = catalogue
            .items
            .iter()
            .find_map(|i| {
                let crafting = catalogue.details.get(&i.unique_name)?.crafting()?.clone();
                Some((i.unique_name.clone(), crafting)).filter(|(_, c)| !c.components.is_empty())
            })
            .expect("an item with a recipe");
        let part = crafting.components[0].unique_name.clone();
        let holdings = Holdings {
            quantities: HashMap::from([(part.clone(), 5)]),
            ..Holdings::default()
        };

        let view = item_view(&catalogue, &holdings, &item);

        assert_eq!(view.components.len(), crafting.components.len());
        let first = &view.components[0];
        assert_eq!(first.unique_name, part);
        assert_eq!(first.owned, 5);
        let listed = catalogue.list.iter().find(|i| i.unique_name == part);
        assert_eq!(first.name, listed.map(|i| i.name.clone()));
    }

    #[test]
    fn mod_copies_count_as_owned() {
        let catalogue = build_catalogue();
        let copies = Copies {
            total: 3,
            by_rank: BTreeMap::from([(0, 2), (5, 1)]),
        };
        let holdings = Holdings {
            mods: HashMap::from([("/Mods/Example".to_string(), copies.clone())]),
            ..Holdings::default()
        };

        let view = item_view(&catalogue, &holdings, "/Mods/Example");

        assert_eq!(view.owned, 3);
        assert_eq!(view.copies, Some(copies));
    }

    #[test]
    fn summaries_carry_ownership_mastery_and_market_slugs() {
        let catalogue = build_catalogue();
        let frame = catalogue
            .list
            .iter()
            .find(|i| i.category == "Warframes")
            .expect("a warframe")
            .unique_name
            .clone();
        let other = catalogue
            .list
            .iter()
            .find(|i| i.category == "Primary")
            .expect("a primary")
            .unique_name
            .clone();
        let holdings = Holdings {
            quantities: HashMap::from([(frame.clone(), 1), (other.clone(), 2)]),
            mastery: HashMap::from([(other.clone(), 30)]),
            subsumed: std::collections::HashSet::from([frame.clone()]),
            ..Holdings::default()
        };
        let slugs = HashMap::from([(other.clone(), "some_slug".to_string())]);

        let summaries = hexdesk_data::item_summaries(catalogue.list.clone(), &holdings, &slugs);

        assert_eq!(summaries.len(), catalogue.list.len());
        let of = |id: &str| summaries.iter().find(|s| s.item.unique_name == id).unwrap();
        assert_eq!(of(&frame).owned, 0, "a subsumed warframe counts as none");
        assert!(of(&frame).subsumed);
        assert_eq!(of(&other).owned, 2);
        assert_eq!(of(&other).mastery, 30);
        assert!(of(&other).mastered, "a primary is mastered at its 30 cap");
        assert!(of(&other).collected);
        assert!(
            !of(&frame).collected,
            "a subsumed warframe is not collected"
        );
        assert_eq!(of(&other).market_slug.as_deref(), Some("some_slug"));
    }

    #[test]
    fn recipe_parts_carry_owned_counts_and_owned_relics() {
        let catalogue = build_catalogue();
        let (parent, part, relic) = catalogue
            .recipes
            .iter()
            .find_map(|(parent, components)| {
                components.iter().find_map(|c| {
                    let relic = catalogue.relic_drops.get(&c.unique_name)?.first()?;
                    Some((parent.clone(), c.unique_name.clone(), relic.clone()))
                })
            })
            .expect("a recipe with a part that drops from a relic");
        let base = ["Bronze", "Silver", "Gold", "Platinum"]
            .iter()
            .find_map(|r| relic.strip_suffix(r))
            .unwrap_or(&relic)
            .to_string();
        let flawless = format!("{base}Gold");
        let holdings = Holdings {
            quantities: HashMap::from([(part.clone(), 1), (flawless.clone(), 1)]),
            ..Holdings::default()
        };

        let recipe = hexdesk_data::recipe(&catalogue, &holdings, &parent);
        let node = recipe
            .components
            .iter()
            .find(|n| n.unique_name == part)
            .expect("the part is in the recipe");

        assert_eq!(node.owned, 1);
        assert!(!node.relics.is_empty());
        let name = catalogue
            .list
            .iter()
            .find(|i| i.unique_name == flawless)
            .map(|i| i.name.clone())
            .unwrap_or_else(|| relic.rsplit('/').next().unwrap().to_string());
        assert!(
            node.owned_relics.contains(&name),
            "{:?} lacks {name}",
            node.owned_relics
        );
        let empty = hexdesk_data::recipe(&catalogue, &Holdings::default(), &parent);
        assert!(empty
            .components
            .iter()
            .all(|n| n.owned == 0 && n.owned_relics.is_empty()));
    }

    #[test]
    fn sets_carry_owned_parts_and_set_slugs() {
        let catalogue = build_catalogue();
        let sets = hexdesk_data::set_summaries(
            &catalogue,
            &Holdings::default(),
            &HashMap::new(),
            &HashMap::new(),
        );
        let set = sets.first().expect("a prime set");
        let part = set.parts[0].summary.item.unique_name.clone();
        let parent = set.parent.item.unique_name.clone();
        let holdings = Holdings {
            quantities: HashMap::from([(part.clone(), 2)]),
            ..Holdings::default()
        };
        let set_slugs = HashMap::from([(parent.clone(), "a_set".to_string())]);

        let sets = hexdesk_data::set_summaries(&catalogue, &holdings, &HashMap::new(), &set_slugs);
        let set = sets
            .iter()
            .find(|s| s.parent.item.unique_name == parent)
            .unwrap();

        assert_eq!(set.set_market_slug.as_deref(), Some("a_set"));
        let owned = set
            .parts
            .iter()
            .find(|p| p.summary.item.unique_name == part)
            .unwrap();
        assert_eq!(owned.summary.owned, 2);
        assert_eq!(owned.in_set, owned.required.min(2));
        assert_eq!(owned.spare, (2 - owned.required).max(0));
        assert_eq!(set.owned_parts, 1);
        assert_eq!(set.complete, set.parts.len() == 1);
        assert_eq!(set.has_spares, owned.spare > 0);
        let ducats = i64::from(owned.summary.item.ducats.unwrap_or(0));
        assert_eq!(set.ducats, ducats * 2);
        assert_eq!(set.spare_ducats, ducats * owned.spare);
    }

    #[test]
    fn relics_carry_owned_refinements_and_reward_states() {
        let catalogue = build_catalogue();
        let relics = catalogue.relics();
        let (relic, reward) = relics
            .iter()
            .find_map(|r| {
                let reward = r.rewards.iter().find(|w| w.parent.is_some())?;
                r.refinements[3].is_some().then_some((r, reward))
            })
            .expect("a relic with a prime part reward and a Radiant refinement");
        let radiant = relic.refinements[3].clone().unwrap();
        let parent = reward.parent.clone().unwrap();

        let view = |holdings: &Holdings| {
            hexdesk_data::relic_views(&catalogue, holdings)
                .into_iter()
                .find(|v| v.unique_name == relic.unique_name)
                .unwrap()
        };
        let reward_of = |v: &hexdesk_data::RelicView| {
            v.rewards
                .iter()
                .find(|w| w.reward.unique_name == reward.unique_name)
                .unwrap()
                .clone()
        };

        let none = view(&Holdings::default());
        assert_eq!(none.owned.total, 0);
        assert!(!reward_of(&none).owned && !reward_of(&none).parent_complete);

        let owned = view(&Holdings {
            quantities: HashMap::from([(radiant, 2), (reward.unique_name.clone(), 1)]),
            ..Holdings::default()
        });
        assert_eq!(owned.owned.radiant, 2);
        assert_eq!(owned.owned.total, 2);
        assert!(reward_of(&owned).owned);

        let mastered = view(&Holdings {
            mastery: HashMap::from([(parent.clone(), 30)]),
            ..Holdings::default()
        });
        assert!(reward_of(&mastered).parent_complete);
        let levelling = view(&Holdings {
            mastery: HashMap::from([(parent, 29)]),
            ..Holdings::default()
        });
        assert!(!reward_of(&levelling).parent_complete);
    }

    #[test]
    fn a_resource_lists_what_it_is_used_in_with_the_parts_included() {
        let mut catalogue = build_catalogue();
        let parent = catalogue
            .list
            .iter()
            .find(|i| catalogue.recipes.contains_key(&i.unique_name))
            .map(|i| i.unique_name.clone())
            .expect("a listed item has a recipe");
        let line =
            |unique: &str, count, result_count, components| hexdesk_catalogue::RecipeComponent {
                unique_name: unique.into(),
                name: unique.into(),
                count,
                result_count,
                components,
            };
        let other = "/Other/Item".to_string();
        catalogue.recipes.insert(other.clone(), Vec::new());
        catalogue.recipes.insert(
            parent.clone(),
            vec![
                line("/Res/Test", 5, 1, Vec::new()),
                line(
                    "/Part/Own",
                    2,
                    1,
                    vec![line("/Res/Test", 10, 1, Vec::new())],
                ),
                // An item with its own recipe is listed for itself.
                line(&other, 1, 1, vec![line("/Res/Test", 99, 1, Vec::new())]),
            ],
        );

        let view = item_view(&catalogue, &Holdings::default(), "/Res/Test");

        assert_eq!(view.used_in.len(), 1);
        assert_eq!(view.used_in[0].unique_name, parent);
        assert_eq!(view.used_in[0].count, 25);
    }

    #[test]
    fn an_unknown_item_has_an_empty_view() {
        let catalogue = build_catalogue();
        let view = item_view(&catalogue, &Holdings::default(), "/Not/In/The/Catalogue");
        assert!(view.details.is_none());
        assert!(view.relics.is_empty());
        assert!(view.components.is_empty());
        assert!(view.used_in.is_empty());
        assert_eq!(view.owned, 0);
    }
}
