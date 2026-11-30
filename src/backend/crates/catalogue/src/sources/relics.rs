//! WFCD `Relics.json`: what each relic drops, at which rarity.

use std::collections::{BTreeMap, HashMap, HashSet};

use tracing::warn;

use crate::types::{RelicReward, WfcdItem};

/// Relic refinements as they end a relic's unique name, Intact first.
const RELIC_REFINEMENTS: [&str; 4] = ["Bronze", "Silver", "Gold", "Platinum"];

/// Reward item unique name → the relics that drop it, from Relics.json. Each
/// relic is listed once, by its Intact (Bronze) path, whichever refinements
/// Relics.json lists it under.
pub(crate) fn parse_relic_drops(json: Option<&serde_json::Value>) -> HashMap<String, Vec<String>> {
    let mut out: HashMap<String, Vec<String>> = HashMap::new();
    let Some(relics) = json.and_then(|v| v.as_array()) else {
        return out;
    };
    for relic in relics {
        let Some(path) = relic.get("uniqueName").and_then(|v| v.as_str()) else {
            continue;
        };
        let Some(base) = RELIC_REFINEMENTS.iter().find_map(|r| path.strip_suffix(r)) else {
            continue;
        };
        let intact = format!("{base}{}", RELIC_REFINEMENTS[0]);
        let rewards = relic.get("rewards").and_then(|v| v.as_array());
        for reward in rewards.into_iter().flatten() {
            let item = reward
                .get("item")
                .and_then(|i| i.get("uniqueName"))
                .and_then(|v| v.as_str())
                .unwrap_or("");
            if item.is_empty() {
                continue;
            }
            let list = out.entry(item.to_string()).or_default();
            if !list.contains(&intact) {
                list.push(intact.clone());
            }
        }
    }
    out
}

/// Adds the relics in `from` to `into`, without listing a relic twice per item.
pub(crate) fn merge_relic_drops(
    into: &mut HashMap<String, Vec<String>>,
    from: HashMap<String, Vec<String>>,
) {
    for (item, relics) in from {
        let list = into.entry(item).or_default();
        for relic in relics {
            if !list.contains(&relic) {
                list.push(relic);
            }
        }
    }
}

/// Catalogues relic rewards that no item in `items` has yet, as Blueprints like
/// every other relic reward. Returns how many were added.
///
/// Relics can name one reward differently: a relic that drops two Forma
/// Blueprints lists "2X Forma Blueprint" under the same uniqueName as "Forma
/// Blueprint". The item takes the name without a quantity, else the shortest.
pub(crate) fn add_missing_relic_rewards(
    items: &mut Vec<WfcdItem>,
    relic_rewards: &HashMap<String, Vec<RelicReward>>,
) -> usize {
    let known: HashSet<&str> = items.iter().map(|i| i.unique_name.as_str()).collect();
    let mut best: BTreeMap<&str, &RelicReward> = BTreeMap::new();
    for r in relic_rewards.values().flatten() {
        if r.unique_name.is_empty() || r.name.is_empty() || known.contains(r.unique_name.as_str()) {
            continue;
        }
        best.entry(&r.unique_name)
            .and_modify(|kept| {
                if name_rank(&r.name) < name_rank(&kept.name) {
                    *kept = r;
                }
            })
            .or_insert(r);
    }
    let missing: Vec<RelicReward> = best.into_values().cloned().collect();
    let added = missing.len();
    items.extend(missing.into_iter().map(|r| WfcdItem {
        name: r.name.clone(),
        unique_name: r.unique_name.clone(),
        category: "Blueprints".to_string(),
        item_type: String::new(),
        product_category: String::new(),
        image_name: r.image_name.clone(),
        vaulted: None,
        ducats: None,
        mastery_req: None,
        omega_attenuation: None,
        fusion_limit: None,
        max_level_cap: None,
        tradable: None,
        masterable: None,
    }));
    added
}

/// Orders the names relics give one reward: without a quantity prefix
/// ("2X ") first, then shorter, then alphabetically.
fn name_rank(name: &str) -> (bool, usize, &str) {
    let has_quantity = name
        .split_once(' ')
        .and_then(|(first, _)| first.strip_suffix(['X', 'x']))
        .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
    (has_quantity, name.len(), name)
}

/// Relics.json reward items, uniqueName → name.
pub(crate) fn parse_relic_item_names(json: Option<&serde_json::Value>) -> HashMap<String, String> {
    let mut out = HashMap::new();
    let Some(relics) = json.and_then(|v| v.as_array()) else {
        return out;
    };
    for relic in relics {
        for reward in relic
            .get("rewards")
            .and_then(|v| v.as_array())
            .into_iter()
            .flatten()
        {
            let Some(item) = reward.get("item") else {
                continue;
            };
            let (Some(unique), Some(name)) = (
                item.get("uniqueName").and_then(|v| v.as_str()),
                item.get("name").and_then(|v| v.as_str()),
            ) else {
                continue;
            };
            if !name.is_empty() {
                out.entry(unique.trim().to_string())
                    .or_insert_with(|| name.to_string());
            }
        }
    }
    out
}

/// Read relic → reward mappings from WFCD Relics.json.
/// Each entry is one specific refinement (Bronze/Silver/Gold/Platinum) with a
/// uniqueName that matches the EE.log path exactly — no normalization needed.
#[tracing::instrument(target = "hexdesk::catalogue", level = "debug", skip_all)]
pub(crate) fn parse_relics_rewards(
    json: Option<&serde_json::Value>,
    image_by_name: &HashMap<String, String>,
) -> HashMap<String, Vec<RelicReward>> {
    let json = match json {
        Some(v) => v,
        None => {
            warn!("no Relics.json available");
            return HashMap::new();
        }
    };

    let relics = match json.as_array() {
        Some(a) => a,
        None => return HashMap::new(),
    };

    let mut result: HashMap<String, Vec<RelicReward>> = HashMap::new();

    for relic in relics {
        // Keyed by display name ("Lith A1 Intact") so readers can join by item
        // name. Any uniqueName path format is accepted (Lotus or /Game/).
        let relic_name = match relic.get("name").and_then(|v| v.as_str()) {
            Some(n) if !n.is_empty() => n.to_string(),
            _ => continue,
        };

        let rewards_arr = match relic.get("rewards").and_then(|v| v.as_array()) {
            Some(a) => a,
            None => continue,
        };

        // WFCD's rewards[].rarity string never labels the 3-slot Common tier —
        // across the whole Relics.json it only ever emits "Uncommon" or "Rare",
        // which silently collapses Common into Uncommon and breaks any Bronze-
        // tier ducat derivation downstream. Every relic's 6 reward slots always
        // split 3 Common / 2 Uncommon / 1 Rare sharing an identical `chance`
        // value, so derive the tier structurally from that grouping instead of
        // trusting the mislabeled string.
        let mut chance_counts: HashMap<String, usize> = HashMap::new();
        for r in rewards_arr {
            if let Some(chance) = r.get("chance").and_then(|v| v.as_f64()) {
                *chance_counts.entry(format!("{chance:.2}")).or_insert(0) += 1;
            }
        }

        let mut reward_list: Vec<RelicReward> = rewards_arr
            .iter()
            .filter_map(|r| {
                // Relics.json structure: rewards[].item.name (not rewards[].name)
                let item = r.get("item")?;
                let name = item.get("name").and_then(|v| v.as_str())?.to_string();
                if name.is_empty() {
                    return None;
                }
                let unique_name = item
                    .get("uniqueName")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                let chance = r.get("chance").and_then(|v| v.as_f64());
                let slot_count =
                    chance.and_then(|c| chance_counts.get(&format!("{c:.2}")).copied());
                let rarity = match slot_count {
                    Some(3) => "Bronze",
                    Some(2) => "Silver",
                    Some(1) => "Gold",
                    _ => {
                        // Non-standard relic (e.g. a flat equal-odds reward table) —
                        // fall back to WFCD's string label (never "Common", but
                        // harmless here since these relics don't carry standard-
                        // formula ducat items).
                        let rarity_raw =
                            r.get("rarity").and_then(|v| v.as_str()).unwrap_or("Common");
                        match rarity_raw.to_lowercase().as_str() {
                            "uncommon" => "Silver",
                            "rare" => "Gold",
                            _ => "Bronze",
                        }
                    }
                }
                .to_string();
                let image_name = image_by_name
                    .get(&name.to_lowercase())
                    .cloned()
                    .or_else(|| {
                        let no_bp = name.to_lowercase().replace(" blueprint", "");
                        image_by_name.get(&no_bp).cloned()
                    });
                Some(RelicReward {
                    unique_name,
                    name,
                    rarity,
                    image_name,
                })
            })
            .collect();

        reward_list.sort_by_key(|r| match r.rarity.as_str() {
            "Silver" => 1u8,
            "Gold" => 2,
            _ => 0,
        });
        if !reward_list.is_empty() {
            // Also key by uniqueName (EE.log path) so the OCR prefilter can look
            // up directly by the path it gets from EE.log without any decoding.
            if let Some(unique_name) = relic.get("uniqueName").and_then(|v| v.as_str()) {
                if !unique_name.is_empty() {
                    result.insert(unique_name.to_string(), reward_list.clone());
                }
            }
            result.insert(relic_name, reward_list);
        }
    }

    result
}

#[cfg(test)]
mod tests {
    use super::*;

    // ── parse_relics_rewards: rarity derived from chance grouping, not the
    // mislabeled WFCD string (real bug: Lex Prime showed 45 ducats for all
    // three parts because WFCD's `rarity` field never emits "Common") ──────

    fn reward(name: &str, chance: f64) -> serde_json::Value {
        serde_json::json!({
            "item": { "name": name, "uniqueName": format!("/Lotus/{name}") },
            // WFCD mislabels every Common slot as "Uncommon" — the fixture
            // deliberately keeps that wrong string to prove the fix ignores it.
            "rarity": "Uncommon",
            "chance": chance
        })
    }

    #[test]
    fn relic_rarity_comes_from_chance_grouping_not_the_mislabeled_string() {
        // Mirrors a real relic shape: 3 Common slots sharing one chance value,
        // 2 Uncommon, 1 Rare — all three tiers wrongly say "Uncommon" upstream.
        let relics = serde_json::json!([{
            "name": "Lith A1 Intact",
            "uniqueName": "/Lotus/Relics/LithA1Intact",
            "rewards": [
                reward("Lex Prime Barrel", 25.33),
                reward("Lex Prime Barrel", 25.33),
                reward("Lex Prime Barrel", 25.33),
                reward("Lex Prime Receiver", 11.0),
                reward("Lex Prime Receiver", 11.0),
                reward("Lex Prime Blueprint", 2.0),
            ]
        }]);

        let result = parse_relics_rewards(Some(&relics), &HashMap::new());
        let rewards = result
            .get("Lith A1 Intact")
            .expect("relic should be keyed by name");

        let rarity_of = |name: &str| {
            rewards
                .iter()
                .find(|r| r.name == name)
                .map(|r| r.rarity.clone())
        };
        assert_eq!(rarity_of("Lex Prime Barrel"), Some("Bronze".to_string()));
        assert_eq!(rarity_of("Lex Prime Receiver"), Some("Silver".to_string()));
        assert_eq!(rarity_of("Lex Prime Blueprint"), Some("Gold".to_string()));
    }

    #[test]
    fn relic_rarity_falls_back_to_string_label_for_non_standard_relics() {
        // Requiem Eterna Relic's real shape: 8 equal-chance slots, no 3/2/1
        // grouping exists, so the chance-based derivation can't apply.
        let relics = serde_json::json!([{
            "name": "Requiem Eterna Relic",
            "uniqueName": "/Lotus/Relics/RequiemEterna",
            "rewards": [
                reward("Requiem Mod A", 12.5),
                reward("Requiem Mod B", 12.5),
            ]
        }]);

        let result = parse_relics_rewards(Some(&relics), &HashMap::new());
        let rewards = result
            .get("Requiem Eterna Relic")
            .expect("relic should be keyed by name");
        // Falls back to the (mislabeled) string for this shape.
        assert!(rewards.iter().all(|r| r.rarity == "Silver"));
    }

    #[test]
    fn relic_drops_list_each_relic_once_by_its_intact_path() {
        let relics = serde_json::json!([
            { "uniqueName": "/Lotus/Types/Game/Projections/T1VoidProjectionS19Bronze", "rewards": [
                { "item": { "uniqueName": "/Recipes/CitrinePrimeSystemsBlueprint" } },
                { "item": { "uniqueName": "/Recipes/FormaBlueprint" } }
            ] },
            { "uniqueName": "/Lotus/Types/Game/Projections/T1VoidProjectionS19Platinum", "rewards": [
                { "item": { "uniqueName": "/Recipes/CitrinePrimeSystemsBlueprint" } }
            ] },
            { "uniqueName": "/Lotus/Types/Game/Projections/T4VoidProjectionC12Gold", "rewards": [
                { "item": { "uniqueName": "/Recipes/CitrinePrimeSystemsBlueprint" } },
                { "item": { "name": "No unique name" } }
            ] },
            { "uniqueName": "/Lotus/Types/Game/Projections/NotARelic", "rewards": [
                { "item": { "uniqueName": "/Recipes/Other" } }
            ] }
        ]);
        let drops = parse_relic_drops(Some(&relics));
        assert_eq!(
            drops.get("/Recipes/CitrinePrimeSystemsBlueprint"),
            Some(&vec![
                "/Lotus/Types/Game/Projections/T1VoidProjectionS19Bronze".to_string(),
                "/Lotus/Types/Game/Projections/T4VoidProjectionC12Bronze".to_string(),
            ])
        );
        assert_eq!(
            drops.len(),
            2,
            "rewards without a unique name or relic are skipped"
        );

        let mut merged = HashMap::from([(
            "/Recipes/FormaBlueprint".to_string(),
            vec!["/Lotus/Types/Game/Projections/T1VoidProjectionS19Bronze".to_string()],
        )]);
        merge_relic_drops(&mut merged, drops);
        assert_eq!(merged["/Recipes/FormaBlueprint"].len(), 1);
        assert!(parse_relic_drops(None).is_empty());
    }

    #[test]
    fn relic_rewards_missing_from_the_catalogue_are_added_once() {
        let known = WfcdItem {
            name: "Citrine Prime Blueprint".into(),
            unique_name: "/Recipes/CitrinePrimeBlueprint".into(),
            category: "Blueprints".into(),
            item_type: String::new(),
            product_category: String::new(),
            image_name: None,
            vaulted: None,
            ducats: Some(100),
            mastery_req: None,
            omega_attenuation: None,
            fusion_limit: None,
            max_level_cap: None,
            tradable: None,
            masterable: None,
        };
        let reward = |unique: &str, name: &str| RelicReward {
            unique_name: unique.into(),
            name: name.into(),
            rarity: "Silver".into(),
            image_name: None,
        };
        let rewards = HashMap::from([
            (
                "Lith S19 Intact".to_string(),
                vec![
                    reward("/Recipes/CitrinePrimeBlueprint", "Citrine Prime Blueprint"),
                    reward(
                        "/Recipes/CitrinePrimeSystemsBlueprint",
                        "Citrine Prime Systems Blueprint",
                    ),
                ],
            ),
            (
                "Lith S19 Radiant".to_string(),
                vec![
                    reward(
                        "/Recipes/CitrinePrimeSystemsBlueprint",
                        "Citrine Prime Systems Blueprint",
                    ),
                    reward("", "Nameless path"),
                ],
            ),
        ]);
        let mut items = vec![known];
        assert_eq!(add_missing_relic_rewards(&mut items, &rewards), 1);
        let added = items.last().expect("one item was added");
        assert_eq!(added.name, "Citrine Prime Systems Blueprint");
        assert_eq!(added.category, "Blueprints");
        assert_eq!(added.ducats, None, "the rarity backfill sets ducats later");
    }

    #[test]
    fn a_reward_named_differently_by_two_relics_takes_the_name_without_a_quantity() {
        let reward = |name: &str| RelicReward {
            unique_name: "/Recipes/FormaBlueprint".into(),
            name: name.into(),
            rarity: "Bronze".into(),
            image_name: None,
        };
        // Every key order the map may iterate in gives the same name.
        for keys in [["A", "B"], ["B", "A"]] {
            let rewards = HashMap::from([
                (keys[0].to_string(), vec![reward("2X Forma Blueprint")]),
                (keys[1].to_string(), vec![reward("Forma Blueprint")]),
            ]);
            let mut items = Vec::new();
            assert_eq!(add_missing_relic_rewards(&mut items, &rewards), 1);
            assert_eq!(items[0].name, "Forma Blueprint");
        }
        assert!(name_rank("2X Forma Blueprint") > name_rank("Forma Blueprint"));
        assert!(!name_rank("Xaku Prime Blueprint").0);
    }
}
