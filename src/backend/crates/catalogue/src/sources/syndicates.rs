//! WFCD drop data `syndicates.json`: what each syndicate sells.

use std::collections::{HashMap, HashSet};

use tracing::warn;

use crate::types::{SyndicateOffer, WfcdItem};

/// The most standing a store price can plausibly be. Store prices go up to
/// 130,000, so only a broken value is refused.
const MAX_STANDING: u64 = 1_000_000;
/// The most items one purchase can plausibly give.
const MAX_QUANTITY: u32 = 1000;

/// Read the syndicate store catalog from warframe-drop-data/syndicates.json.
/// This covers all vendor-purchased items: sigils, specters, health restores,
/// weapon blueprints, augment mods — items that WFCD's `drops` field mostly omits.
#[tracing::instrument(target = "hexdesk::catalogue", level = "debug", skip_all)]
pub(crate) fn parse_syndicate_store_catalog(
    json: Option<&serde_json::Value>,
    items: &[WfcdItem],
) -> HashMap<String, Vec<SyndicateOffer>> {
    let json = match json {
        Some(v) => v,
        None => {
            warn!("no syndicates.json available");
            return HashMap::new();
        }
    };

    // Lowercase name → index lookup into items slice
    let by_name: HashMap<String, usize> = items
        .iter()
        .enumerate()
        .map(|(i, item)| (item.name.to_lowercase(), i))
        .collect();

    let mut catalog: HashMap<String, Vec<SyndicateOffer>> = HashMap::new();
    let mut seen: HashSet<(String, String)> = HashSet::new();

    let syndicates_obj = match json.get("syndicates").and_then(|v| v.as_object()) {
        Some(o) => o,
        None => return catalog,
    };

    for (raw_key, entries_val) in syndicates_obj {
        // Normalize "NecraLoid" → "Necraloid" to match SYNDICATE_META keys
        let syn_name = if raw_key == "NecraLoid" {
            "Necraloid".to_string()
        } else {
            raw_key.clone()
        };

        let entries = match entries_val.as_array() {
            Some(a) => a,
            None => continue,
        };

        for entry in entries {
            let raw_item = match entry.get("item").and_then(|v| v.as_str()) {
                Some(s) => s.trim(),
                None => continue,
            };

            // Cephalon Simaris has non-item gate entries like "Complete Natah (Quest)"
            if raw_item.starts_with("Complete ")
                || raw_item.starts_with("Defeat ")
                || raw_item.starts_with("Unlock ")
            {
                continue;
            }

            let raw_place = entry.get("place").and_then(|v| v.as_str()).unwrap_or("");

            // Extract tier from "SyndicateName, Tier" → "Tier".
            // For Cephalon Simaris the place holds the item name as the tier — use "" so
            // all Simaris items land in one un-tiered group.
            let tier = if syn_name == "Cephalon Simaris" {
                String::new()
            } else if raw_place.starts_with(raw_key.as_str()) {
                let after = &raw_place[raw_key.len()..];
                let t = after.trim_start_matches(", ").trim();
                // Some entries have "Rank N\u{a0}: TierName" with non-breaking space — normalise
                if t.contains('\u{00a0}') || t.starts_with("Rank ") {
                    String::new()
                } else {
                    t.to_string()
                }
            } else {
                String::new()
            };

            let (unique_name, display_name, category, image_name, ducats) =
                resolve_syn_item(raw_item, items, &by_name);
            let standing = standing_of(entry);
            if standing.is_none() {
                warn!(
                    syndicate = %syn_name,
                    item = raw_item,
                    "offer has no valid standing price"
                );
            }

            if seen.insert((syn_name.clone(), unique_name.clone())) {
                catalog
                    .entry(syn_name.clone())
                    .or_default()
                    .push(SyndicateOffer {
                        unique_name,
                        name: display_name,
                        category,
                        image_name,
                        tier,
                        ducats,
                        result_unique: None,
                        standing,
                        quantity: quantity_of(raw_item),
                    });
            }
        }
    }

    catalog
}

/// The standing an offer costs: a positive whole number up to [`MAX_STANDING`].
fn standing_of(entry: &serde_json::Value) -> Option<u32> {
    entry
        .get("standing")
        .and_then(serde_json::Value::as_u64)
        .filter(|standing| (1..=MAX_STANDING).contains(standing))
        .and_then(|standing| u32::try_from(standing).ok())
}

/// How many one purchase gives: the 5 of "5x Roller Specter", 1 without a
/// count or with an implausible one.
fn quantity_of(raw: &str) -> u32 {
    raw.trim()
        .split_once("x ")
        .filter(|(count, _)| !count.is_empty() && count.chars().all(|c| c.is_ascii_digit()))
        .and_then(|(count, _)| count.parse::<u32>().ok())
        .filter(|count| (1..=MAX_QUANTITY).contains(count))
        .unwrap_or(1)
}

/// Resolve a syndicates.json display name to a WFCD catalog entry.
/// Returns (unique_name, display_name, category, image_name, ducats).
fn resolve_syn_item(
    raw: &str,
    items: &[WfcdItem],
    by_name: &HashMap<String, usize>,
) -> (String, String, String, Option<String>, Option<u32>) {
    // Normalize internal whitespace (some entries have double spaces)
    let normed: String = raw.split_whitespace().collect::<Vec<_>>().join(" ");

    // Strip leading "Nx " quantity prefix ("5x Roller Specter" → "Roller Specter")
    let no_qty = {
        let mut s = normed.clone();
        if let Some(x_pos) = s.find("x ") {
            if x_pos > 0 && s[..x_pos].chars().all(|c| c.is_ascii_digit()) {
                s = s[x_pos + 2..].trim().to_string();
            }
        }
        s
    };

    // Strip trailing " (Something)" only when string ends with ")" — augment mod labels like
    // "Path of Statues (Atlas)" → "Path of Statues". Does NOT strip "(Large)" from
    // "Squad Health Restore (Large) Blueprint" since that doesn't end with ")".
    let strip_trailing_paren = |s: &str| -> String {
        if s.ends_with(')') {
            if let Some(p) = s.rfind(" (") {
                return s[..p].trim().to_string();
            }
        }
        s.to_string()
    };

    let no_paren = strip_trailing_paren(&normed);
    let no_qty_no_paren = strip_trailing_paren(&no_qty);

    // Strip inline "xN" / "XN" quantity from resource bundle blueprints.
    // syndicates.json: "Tear Azurite x10 Blueprint" → WFCD: "Tear Azurite Blueprint"
    let no_inline_xqty = {
        let suffix = if normed.ends_with(" Blueprint") {
            " Blueprint"
        } else if normed.ends_with(" blueprint") {
            " blueprint"
        } else {
            ""
        };
        if !suffix.is_empty() {
            let base = &normed[..normed.len() - suffix.len()];
            // Try both uppercase " X" and lowercase " x"
            let x_pos = base.rfind(" X").or_else(|| base.rfind(" x"));
            if let Some(xp) = x_pos {
                let digits = &base[xp + 2..];
                if !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit()) {
                    format!("{}{}", &base[..xp], suffix)
                } else {
                    normed.clone()
                }
            } else {
                normed.clone()
            }
        } else {
            normed.clone()
        }
    };

    let candidates: [&str; 5] = [
        &normed,
        &no_qty,
        &no_paren,
        &no_qty_no_paren,
        &no_inline_xqty,
    ];

    for &candidate in &candidates {
        if candidate.is_empty() {
            continue;
        }
        if let Some(&idx) = by_name.get(&candidate.to_lowercase()) {
            let item = &items[idx];
            return (
                item.unique_name.clone(),
                item.name.clone(),
                item.category.clone(),
                item.image_name.clone(),
                item.ducats,
            );
        }
    }

    // No WFCD match — create a stub so the item still appears in the completionist view.
    // Stubs use a synthetic unique_name that never matches inventory paths.
    let stub_id = format!(
        "syndicate/stub/{}",
        normed
            .to_lowercase()
            .split_whitespace()
            .collect::<Vec<_>>()
            .join("_")
            .chars()
            .filter(|c| c.is_alphanumeric() || *c == '_')
            .collect::<String>()
    );
    let lower = normed.to_lowercase();
    let category = if lower.contains("sigil") {
        "Sigils"
    } else if lower.contains("specter") {
        "Specters"
    } else if lower.ends_with("blueprint") || lower.contains("blueprint") {
        "Blueprints"
    } else if lower.contains("restore") {
        "Consumables"
    } else {
        "Unknown"
    };
    (stub_id, normed, category.to_string(), None, None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn offers(entries: serde_json::Value) -> Vec<SyndicateOffer> {
        let json = json!({ "syndicates": { "Steel Meridian": entries } });
        parse_syndicate_store_catalog(Some(&json), &[])
            .remove("Steel Meridian")
            .unwrap_or_default()
    }

    #[test]
    fn an_offer_keeps_its_standing_and_bundle_size() {
        let offers = offers(json!([
            { "item": "Steel Meridian Sigil", "place": "Steel Meridian, Brave", "standing": 1000 },
            { "item": "5x Roller Specter", "place": "Steel Meridian, Brave", "standing": 2500 },
        ]));

        let prices: Vec<(Option<u32>, u32)> =
            offers.iter().map(|o| (o.standing, o.quantity)).collect();
        assert_eq!(prices, [(Some(1000), 1), (Some(2500), 5)]);
    }

    #[test]
    fn a_missing_or_implausible_standing_leaves_the_price_out() {
        let offers = offers(json!([
            { "item": "A", "place": "Steel Meridian, Brave" },
            { "item": "B", "place": "Steel Meridian, Brave", "standing": "1000" },
            { "item": "C", "place": "Steel Meridian, Brave", "standing": 0 },
            { "item": "D", "place": "Steel Meridian, Brave", "standing": -5 },
            { "item": "E", "place": "Steel Meridian, Brave", "standing": 5_000_000 },
        ]));

        assert_eq!(offers.len(), 5, "the offers themselves are kept");
        assert!(offers.iter().all(|o| o.standing.is_none()));
    }

    #[test]
    fn only_a_leading_count_is_a_bundle_size() {
        assert_eq!(quantity_of("5x Roller Specter"), 5);
        assert_eq!(quantity_of("Roller Specter"), 1);
        assert_eq!(quantity_of("Tear Azurite x10 Blueprint"), 1);
        assert_eq!(quantity_of("0x Nothing"), 1);
        assert_eq!(quantity_of("99999x Too Many"), 1);
    }
}
