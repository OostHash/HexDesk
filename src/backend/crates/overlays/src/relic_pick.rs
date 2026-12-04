//! What the Relic Pick overlay lists: every relic of the era the player has,
//! reconciled with the relic list on screen and scored by its rewards.
//!
//! The app hands in the catalogue, what the player owns, market prices and the
//! tiles OCR read; the crate decides which relics and counts the list shows.
//! Nothing here reads a file, the screen or the network.

use std::collections::{BTreeSet, HashMap, HashSet};

use hexdesk_catalogue::{RelicReward, WfcdItem};
use serde::Serialize;

use crate::read::relic_list::RelicList;

/// One reward a relic can drop, with what it is worth to the player.
#[derive(Serialize, Clone)]
pub struct Reward {
    pub name: String,
    pub rarity: String, // "Bronze" | "Silver" | "Gold"
    pub drop_rate: f64, // relic_drop_rate(rarity, refinement) for this relic
    pub ducats: u32,
    pub plat: u32,
    pub vaulted: bool,
    pub owned: bool,
}

/// One relic the overlay lists, with its rewards.
#[derive(Serialize, Clone)]
pub struct Relic {
    pub name: String,       // "Lith A1 Intact"
    pub base_name: String,  // "Lith A1"
    pub refinement: String, // "intact" | "exceptional" | "flawless" | "radiant"
    pub count: i64,
    /// Whether the relic list on screen showed it; None when that is not
    /// known.
    pub on_screen: Option<bool>,
    pub unowned_score: f64,
    pub ducat_score: f64,
    pub plat_score: f64,
    pub rewards: Vec<Reward>,
    /// How many of `rewards` the player does not have.
    pub new_rewards: u32,
    /// The rewards worth showing for each priority, as indices into
    /// `rewards`.
    pub best_rewards: PerPriority,
}

/// One list of indices per Relic Pick priority.
#[derive(Serialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct PerPriority {
    pub unowned: Vec<usize>,
    pub ducat: Vec<usize>,
    pub platinum: Vec<usize>,
}

/// The index of the first reward with the most of `value`, if any.
fn most(rewards: &[Reward], value: impl Fn(&Reward) -> u32) -> Vec<usize> {
    rewards
        .iter()
        .enumerate()
        .fold(None, |best: Option<(usize, u32)>, (i, reward)| match best {
            Some((_, top)) if top >= value(reward) => best,
            _ => Some((i, value(reward))),
        })
        .map(|(i, _)| vec![i])
        .unwrap_or_default()
}

/// For the unowned priority every reward the player does not have, most
/// likely first; for ducats and platinum the one reward worth the most.
fn best_rewards(rewards: &[Reward]) -> PerPriority {
    let mut unowned: Vec<usize> = (0..rewards.len()).filter(|&i| !rewards[i].owned).collect();
    unowned.sort_by(|&a, &b| {
        rewards[b]
            .drop_rate
            .partial_cmp(&rewards[a].drop_rate)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    PerPriority {
        unowned,
        ducat: most(rewards, |r| r.ducats),
        platinum: most(rewards, |r| r.plat),
    }
}

/// The three relics to recommend for each priority, best first, as indices
/// into `relics`. A relic a complete on-screen list did not show is never
/// recommended.
fn top_relics(relics: &[Relic]) -> PerPriority {
    let top = |score: fn(&Relic) -> f64| {
        let mut order: Vec<usize> = (0..relics.len())
            .filter(|&i| relics[i].on_screen != Some(false))
            .collect();
        order.sort_by(|&a, &b| {
            score(&relics[b])
                .partial_cmp(&score(&relics[a]))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        order.truncate(3);
        order
    };
    PerPriority {
        unowned: top(|r| r.unowned_score),
        ducat: top(|r| r.ducat_score),
        platinum: top(|r| r.plat_score),
    }
}

/// How the relic list on screen changed a relic against the inventory, for
/// the log.
pub struct ScreenChange {
    pub relic: String,
    pub change: String,
}

/// Everything the payload is built from.
pub struct PickInput<'a> {
    /// The era on screen: "LITH", "MESO", "NEO", "AXI" or "ALL".
    pub era: &'a str,
    /// Every catalogue item.
    pub items: &'a [WfcdItem],
    /// Relic rewards keyed by display name ("Lith A1 Intact").
    pub relic_rewards: &'a HashMap<String, Vec<RelicReward>>,
    /// What the player owns, keyed by unique name.
    pub quantities: &'a HashMap<String, i64>,
    /// Market prices keyed by lower-cased reward name.
    pub plat_prices: &'a HashMap<String, u32>,
    /// What the relic list OCR read, when it read one.
    pub screen: Option<&'a RelicList>,
}

/// The Relic Pick view and the changes the screen made to the inventory.
pub struct Pick {
    /// The `relic-pick-open` payload.
    pub payload: serde_json::Value,
    pub changes: Vec<ScreenChange>,
    pub relics: usize,
}

/// Drop rate of a rarity at a refinement named in lower case.
fn relic_drop_rate(rarity: &str, refinement: &str) -> f64 {
    ["intact", "exceptional", "flawless", "radiant"]
        .iter()
        .position(|r| *r == refinement)
        .map_or(0.0, |i| hexdesk_catalogue::drop_rate(rarity, i))
}

/// The names of every relic of an era as the relic list shows them, such as
/// "Meso V13"; every era for "ALL".
pub fn era_relic_names(era: &str, items: &[WfcdItem]) -> Vec<String> {
    let prefix = era_prefix(era).unwrap_or("");
    let names: BTreeSet<String> = items
        .iter()
        .filter(|item| item.category == "Relics" && item.name.starts_with(prefix))
        .filter_map(|item| item.name.rsplit_once(' ').map(|(base, _)| base.to_string()))
        .collect();
    names.into_iter().collect()
}

/// The relics of an era the inventory says the player has, as the relic list
/// names them ("Meso V13").
pub fn owned_relic_names(
    era: &str,
    items: &[WfcdItem],
    quantities: &HashMap<String, i64>,
) -> Vec<String> {
    let prefix = era_prefix(era).unwrap_or("");
    let names: BTreeSet<String> = items
        .iter()
        .filter(|item| item.category == "Relics" && item.name.starts_with(prefix))
        .filter(|item| quantities.get(&item.unique_name).is_some_and(|&q| q > 0))
        .filter_map(|item| item.name.rsplit_once(' ').map(|(base, _)| base.to_string()))
        .collect();
    names.into_iter().collect()
}

/// The start of the relic names of an era ("Lith A1 Intact" starts with
/// "Lith "); empty for "ALL", None for an unknown era.
fn era_prefix(era: &str) -> Option<&'static str> {
    match era {
        "LITH" => Some("Lith "),
        "MESO" => Some("Meso "),
        "NEO" => Some("Neo "),
        "AXI" => Some("Axi "),
        "ALL" => Some(""),
        _ => None,
    }
}

/// Owned tiles that OCR did not identify. The collected counter is more
/// reliable than the number of tile names OCR found, so it also accounts for
/// tiles that OCR missed entirely.
fn unread_owned_tiles(list: &RelicList) -> usize {
    let named_owned = list
        .tiles
        .iter()
        .filter(|tile| tile.owned == Some(true) && tile.relic.is_some())
        .count();
    list.collected.map_or_else(
        || {
            list.tiles
                .iter()
                .filter(|tile| tile.owned == Some(true) && tile.relic.is_none())
                .count()
        },
        |(owned, _)| (owned as usize).saturating_sub(named_owned),
    )
}

/// The Relic Pick payload: every relic of the era the player has, scored.
/// What the relic list on screen shows wins over the inventory, which the
/// game does not update during a mission: a faded tile leaves its relic out
/// and a count badge sets the count. On a list that is complete on screen, a
/// relic that is not shown is left out too, or, while some tiles could not
/// be named, kept and marked as not on screen. A tile never adds a relic the
/// inventory does not list: OCR misreads one relic as another.
pub fn build(input: PickInput<'_>, is_owned: impl Fn(&str) -> bool) -> Pick {
    let PickInput {
        era,
        items,
        relic_rewards,
        quantities,
        plat_prices,
        screen,
    } = input;
    let Some(era_prefix) = era_prefix(era) else {
        return Pick {
            payload: serde_json::json!({ "era": era, "relics": [], "top": PerPriority::default() }),
            changes: Vec::new(),
            relics: 0,
        };
    };
    let mut changes = Vec::new();

    let ducat_map: HashMap<String, u32> = items
        .iter()
        .filter_map(|item| item.ducats.map(|d| (item.name.to_lowercase(), d)))
        .collect();

    let vaulted_map: HashMap<String, bool> = items
        .iter()
        .filter_map(|item| item.vaulted.map(|v| (item.name.to_lowercase(), v)))
        .collect();

    // Refinements as they appear in display names (capitalised).
    const REFINEMENTS: &[(&str, &str)] = &[
        ("Intact", "intact"),
        ("Exceptional", "exceptional"),
        ("Flawless", "flawless"),
        ("Radiant", "radiant"),
    ];

    // Relics the inventory has at any refinement, as "Lith A1".
    let owned_bases: HashSet<String> = items
        .iter()
        .filter(|item| item.category == "Relics")
        .filter(|item| quantities.get(&item.unique_name).is_some_and(|&q| q > 0))
        .filter_map(|item| item.name.rsplit_once(' ').map(|(base, _)| base.to_string()))
        .collect();

    let relics: Vec<Relic> = items
        .iter()
        .filter(|item| item.category == "Relics")
        .filter(|item| era_prefix.is_empty() || item.name.starts_with(era_prefix))
        .filter_map(|item| {
            let in_inventory = *quantities.get(&item.unique_name).unwrap_or(&0);
            let (suffix_cap, refinement) = REFINEMENTS
                .iter()
                .find(|(cap, _)| item.name.ends_with(cap))?;
            let refinement = refinement.to_string();
            let base_name = item.name[..item.name.len() - suffix_cap.len() - 1].to_string();

            // When two tiles name this relic, OCR misread one of them; the
            // one the player has wins, so a misread can never remove a relic.
            let tile = screen.and_then(|list| {
                let mut named = list.tiles.iter().filter(|t| {
                    t.relic.as_deref() == Some(base_name.as_str())
                        && t.refinement.eq_ignore_ascii_case(&refinement)
                });
                let first = named.clone().next();
                named.find(|t| t.owned == Some(true)).or(first)
            });
            let complete = screen.is_some_and(|list| list.complete);
            let unread = screen.map_or(0, unread_owned_tiles);
            let mut on_screen = None;
            let (count, change) = match tile.and_then(|t| t.owned.map(|owned| (owned, t.count))) {
                Some((false, _)) => (
                    0,
                    (in_inventory > 0)
                        .then(|| format!("not owned on screen, inventory {in_inventory}")),
                ),
                // Refining moves a relic from one refinement to another, so a
                // relic the inventory has at another refinement is added.
                Some((true, badge)) if in_inventory <= 0 && owned_bases.contains(&base_name) => {
                    on_screen = Some(true);
                    let count = badge.map_or(1, i64::from);
                    (
                        count,
                        Some(format!(
                            "owned on screen; the inventory has it at another refinement: added, count {count}"
                        )),
                    )
                }
                Some((true, _)) if in_inventory <= 0 => (
                    0,
                    Some("owned on screen, not in inventory: not added".to_string()),
                ),
                Some((true, badge)) => {
                    on_screen = Some(true);
                    let count = badge.map_or(in_inventory, i64::from);
                    let change = (count != in_inventory)
                        .then(|| format!("count {count} on screen, inventory {in_inventory}"));
                    (count, change)
                }
                None if complete && in_inventory > 0 && unread == 0 => (
                    0,
                    Some(format!("not on the complete list on screen, inventory {in_inventory}")),
                ),
                None if complete && in_inventory > 0 => {
                    on_screen = Some(false);
                    (
                        in_inventory,
                        Some(format!(
                            "not confirmed on the complete list ({unread} owned tiles unread), inventory {in_inventory}: kept, marked not on screen"
                        )),
                    )
                }
                None => (in_inventory, None),
            };
            if let Some(change) = change {
                changes.push(ScreenChange {
                    relic: item.name.clone(),
                    change,
                });
            }
            if count <= 0 {
                return None;
            }

            // Relic rewards are keyed by display name, not unique-name path.
            let reward_list: Vec<Reward> = relic_rewards
                .get(&item.name)
                .map(|rewards| {
                    rewards
                        .iter()
                        .map(|reward| {
                            let key = reward.name.to_lowercase();
                            let drop_rate = relic_drop_rate(&reward.rarity, &refinement);
                            let ducats = ducat_map.get(&key).copied().unwrap_or(0);
                            let plat = plat_prices.get(&key).copied().unwrap_or(0);
                            let vaulted = vaulted_map.get(&key).copied().unwrap_or(false);
                            let owned = is_owned(&reward.name);
                            Reward {
                                name: reward.name.clone(),
                                rarity: reward.rarity.clone(),
                                drop_rate,
                                ducats,
                                plat,
                                vaulted,
                                owned,
                            }
                        })
                        .collect()
                })
                .unwrap_or_default();

            let unowned_score: f64 = reward_list
                .iter()
                .filter(|reward| !reward.owned)
                .map(|reward| reward.drop_rate)
                .sum();
            let ducat_score: f64 = reward_list
                .iter()
                .map(|reward| reward.drop_rate * reward.ducats as f64)
                .sum();
            let plat_score: f64 = reward_list
                .iter()
                .map(|reward| reward.drop_rate * reward.plat as f64)
                .sum();

            let best_rewards = best_rewards(&reward_list);
            let new_rewards = reward_list.iter().filter(|reward| !reward.owned).count() as u32;
            Some(Relic {
                name: item.name.clone(),
                base_name,
                refinement,
                count,
                on_screen,
                unowned_score,
                ducat_score,
                plat_score,
                rewards: reward_list,
                new_rewards,
                best_rewards,
            })
        })
        .collect();

    let mut relics = relics;
    relics.sort_by(|a, b| {
        b.ducat_score
            .partial_cmp(&a.ducat_score)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let relics_count = relics.len();
    let top = top_relics(&relics);
    Pick {
        payload: serde_json::json!({ "era": era, "relics": relics, "top": top }),
        changes,
        relics: relics_count,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::read::relic_list::RelicTile;

    fn tile(relic: Option<&str>) -> RelicTile {
        RelicTile {
            relic: relic.map(str::to_string),
            text: relic.unwrap_or("unread").to_string(),
            refinement: "Intact",
            owned: Some(true),
            count: None,
        }
    }

    #[test]
    fn collected_counter_includes_tiles_ocr_missed_entirely() {
        let list = RelicList {
            tiles: vec![
                tile(Some("Neo V12")),
                tile(Some("Neo T11")),
                tile(Some("Neo A16")),
                tile(Some("Neo K10")),
                tile(Some("Neo V13")),
                tile(Some("Neo Y2")),
                tile(None),
            ],
            collected: Some((8, 8)),
            complete: true,
        };

        assert_eq!(unread_owned_tiles(&list), 2);
    }

    #[test]
    fn an_unknown_era_lists_no_relics() {
        let pick = build(
            PickInput {
                era: "SOMEWHERE",
                items: &[],
                relic_rewards: &HashMap::new(),
                quantities: &HashMap::new(),
                plat_prices: &HashMap::new(),
                screen: None,
            },
            |_| false,
        );
        assert_eq!(pick.relics, 0);
        assert_eq!(pick.payload["era"], "SOMEWHERE");
        assert_eq!(pick.payload["relics"], serde_json::json!([]));
        assert_eq!(pick.payload["top"]["unowned"], serde_json::json!([]));
        assert!(pick.changes.is_empty());
    }

    fn reward(name: &str, drop_rate: f64, ducats: u32, plat: u32, owned: bool) -> Reward {
        Reward {
            name: name.into(),
            rarity: "Silver".into(),
            drop_rate,
            ducats,
            plat,
            vaulted: false,
            owned,
        }
    }

    fn relic(name: &str, on_screen: Option<bool>, scores: (f64, f64, f64)) -> Relic {
        Relic {
            name: name.into(),
            base_name: name.into(),
            refinement: "intact".into(),
            count: 1,
            on_screen,
            unowned_score: scores.0,
            ducat_score: scores.1,
            plat_score: scores.2,
            rewards: Vec::new(),
            new_rewards: 0,
            best_rewards: PerPriority::default(),
        }
    }

    #[test]
    fn best_rewards_per_priority() {
        let rewards = [
            reward("Forma", 0.25, 0, 0, true),
            reward("Rhino Prime Blueprint", 0.02, 45, 30, false),
            reward("Nyx Prime Neuroptics", 0.11, 100, 12, false),
            reward("Lex Prime Barrel", 0.11, 100, 8, false),
        ];
        let best = best_rewards(&rewards);
        assert_eq!(best.unowned, [2, 3, 1], "unowned, most likely first");
        assert_eq!(best.ducat, [2], "the first of equal ducats");
        assert_eq!(best.platinum, [1]);
        assert_eq!(best_rewards(&[]), PerPriority::default());
    }

    #[test]
    fn top_relics_skip_relics_the_screen_did_not_show() {
        let relics = [
            relic("Lith S1", Some(true), (0.1, 20.0, 30.0)),
            relic("Meso N1", None, (0.3, 50.0, 10.0)),
            relic("Neo Z9", Some(false), (0.9, 90.0, 90.0)),
            relic("Axi R4", Some(true), (0.5, 40.0, 40.0)),
            relic("Axi A1", Some(true), (0.05, 1.0, 1.0)),
        ];
        let top = top_relics(&relics);
        assert_eq!(top.unowned, [3, 1, 0]);
        assert_eq!(top.ducat, [1, 3, 0]);
        assert_eq!(top.platinum, [3, 0, 1]);
    }
}
