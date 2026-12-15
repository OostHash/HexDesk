//! One reader per [`SectionKind`]. Each reader takes the section's value from
//! the blob and returns what it holds.

use crate::section_read::{SectionContent, SectionState};
use crate::sections::{Scalar, Section, SectionKind};
use crate::{
    compute_riven_mod_name, xp_to_rank, ArchonShard, BlobCircuitTier, BlobCircuitTrack,
    BlobPendingRecipe, BlobRivenEntry, BlobRivenStat, BlobStackableEntry, BlobStanding,
    BlobUniqueEntry, LeftOutEntry, ModCount, RivenState,
};
use serde_json::Value;
use std::collections::HashMap;

const ARRAY: &str = "an array";

/// The most standing, positive or negative, an `Affiliations` entry can
/// plausibly hold. Store syndicates stop near 132,000 and Nightwave counts
/// higher, so only a broken value is refused.
const MAX_STANDING: i64 = 100_000_000;

/// The standing ranks an `Affiliations` entry can plausibly hold. Store
/// syndicates go from -2 to 5; Nightwave ranks go far higher.
const RANK_RANGE: std::ops::RangeInclusive<i64> = -10..=1000;

/// The most standing one daily pool can plausibly have left. The real caps
/// stay below 50,000.
const MAX_DAILY_STANDING: u64 = 1_000_000;

/// The most progress a track of The Circuit can plausibly hold. The last tier
/// repeats without end, but takes 900 or 1,400 each time.
const MAX_CIRCUIT_PROGRESS: u64 = 10_000_000;

/// The most choices, tiers, and rewards of one tier a track of The Circuit can
/// plausibly have. The game has 2 choices, 10 tiers and 1 reward.
const MAX_CIRCUIT_LIST: usize = 50;

/// The most of one item a tier of The Circuit can plausibly give.
const MAX_CIRCUIT_COUNT: u64 = 1_000_000;

/// The longest item path that is accepted in a track of The Circuit.
const MAX_PATH_LEN: usize = 300;

/// The longest syndicate tag or internal name that is accepted.
const MAX_TAG_LEN: usize = 64;

/// Reads one section. `value` is `None` when the blob does not have it.
pub(crate) fn read_section(section: &Section, value: Option<&Value>) -> SectionState {
    let Some(value) = value else {
        return SectionState::Missing;
    };
    let content = match section.kind {
        SectionKind::Scalar(scalar) => {
            let number = match scalar {
                // Mastery rank is never negative; a negative value is not a rank.
                Scalar::MasteryRank => value.as_u64().map(|v| v as i64),
                Scalar::DailyStanding => {
                    match value.as_u64().filter(|v| *v <= MAX_DAILY_STANDING) {
                        Some(v) => Some(v as i64),
                        None => return unreadable("a number from 0 to 1000000"),
                    }
                }
                _ => value.as_i64(),
            };
            match number {
                Some(v) => SectionContent::Scalar(v),
                None => return unreadable("a number"),
            }
        }
        SectionKind::Unique => {
            let Some(arr) = value.as_array() else {
                return unreadable(ARRAY);
            };
            let mut items = Vec::new();
            read_unique(arr, section.name, &mut items);
            SectionContent::Unique(items)
        }
        SectionKind::Stackable { sockets } => {
            let Some(arr) = value.as_array() else {
                return unreadable(ARRAY);
            };
            let mut items = Vec::new();
            read_stackable(arr, sockets, &mut items);
            SectionContent::Stackable(items)
        }
        SectionKind::RawUpgrades | SectionKind::Upgrades => {
            let Some(arr) = value.as_array() else {
                return unreadable(ARRAY);
            };
            let mut mods = HashMap::new();
            let mut rivens = Vec::new();
            if section.kind == SectionKind::RawUpgrades {
                read_raw_upgrades(arr, &mut mods, &mut rivens);
            } else {
                read_upgrades(arr, &mut mods, &mut rivens);
            }
            SectionContent::Upgrades { mods, rivens }
        }
        SectionKind::FlavourItems | SectionKind::WeaponSkins => {
            let Some(arr) = value.as_array() else {
                return unreadable(ARRAY);
            };
            let mut counts = HashMap::new();
            read_occurrences(arr, &mut counts);
            SectionContent::Occurrences(counts)
        }
        SectionKind::Mastery => {
            let Some(arr) = value.as_array() else {
                return unreadable(ARRAY);
            };
            let mut ranks = HashMap::new();
            read_mastery(arr, &mut ranks);
            SectionContent::Mastery(ranks)
        }
        SectionKind::PendingRecipes => {
            let Some(arr) = value.as_array() else {
                return unreadable(ARRAY);
            };
            let mut recipes = Vec::new();
            read_pending_recipes(arr, &mut recipes);
            SectionContent::PendingRecipes(recipes)
        }
        SectionKind::Helminth => {
            let Some(obj) = value.as_object() else {
                return unreadable("an object");
            };
            let mut suits = Vec::new();
            // A Helminth that has not consumed anything has no list.
            match obj.get("ConsumedSuits") {
                None => {}
                Some(list) => match list.as_array() {
                    Some(arr) => read_consumed_suits(arr, &mut suits),
                    None => return unreadable("an object with an array ConsumedSuits"),
                },
            }
            SectionContent::ConsumedSuits(suits)
        }
        SectionKind::Affiliations => {
            let Some(arr) = value.as_array() else {
                return unreadable(ARRAY);
            };
            read_affiliations(arr)
        }
        SectionKind::ChallengeProgress => {
            let Some(arr) = value.as_array() else {
                return unreadable(ARRAY);
            };
            read_challenge_progress(arr)
        }
        SectionKind::Circuit => {
            let Some(arr) = value.as_array() else {
                return unreadable(ARRAY);
            };
            read_circuit(arr)
        }
    };
    SectionState::Read(content)
}

/// Reads `Affiliations`: one entry per syndicate with a `Tag`, a `Standing`
/// and a `Title`, the rank. The game leaves out a `Standing` or `Title` of 0.
/// An entry without a valid tag, with a wrong-typed or implausible field, or
/// with a tag seen before, is left out with its reason; the other entries are
/// still read.
fn read_affiliations(arr: &[Value]) -> SectionContent {
    let mut entries: Vec<BlobStanding> = Vec::new();
    let mut left_out = Vec::new();
    for (index, e) in arr.iter().enumerate() {
        let tag = e
            .get("Tag")
            .and_then(Value::as_str)
            .filter(|t| is_valid_tag(t))
            .map(String::from);
        let mut leave_out = |reason: &str| {
            left_out.push(LeftOutEntry {
                index,
                tag: tag.clone(),
                reason: reason.to_string(),
            });
        };
        if !e.is_object() {
            leave_out("not an object");
            continue;
        }
        let Some(valid_tag) = tag.clone() else {
            leave_out("no valid Tag");
            continue;
        };
        let standing = match e.get("Standing") {
            None => 0,
            Some(v) => match v.as_i64() {
                Some(s) if s.abs() <= MAX_STANDING => s,
                Some(_) => {
                    leave_out("Standing out of range");
                    continue;
                }
                None => {
                    leave_out("Standing is not a whole number");
                    continue;
                }
            },
        };
        let rank = match e.get("Title") {
            None => 0,
            Some(v) => match v.as_i64() {
                Some(r) if RANK_RANGE.contains(&r) => r as i32,
                Some(_) => {
                    leave_out("Title out of range");
                    continue;
                }
                None => {
                    leave_out("Title is not a whole number");
                    continue;
                }
            },
        };
        if entries.iter().any(|known| known.tag == valid_tag) {
            leave_out("Tag seen before");
            continue;
        }
        entries.push(BlobStanding {
            tag: valid_tag,
            standing,
            rank,
        });
    }
    SectionContent::Standing { entries, left_out }
}

/// The most progress a challenge can plausibly hold. Hidden counters such as
/// the credits earned reach millions.
const MAX_CHALLENGE_PROGRESS: u64 = 1_000_000_000_000;

/// Reads `ChallengeProgress`: one entry per challenge with a `Name` and a
/// `Progress`, which the game leaves out when it is 0. An entry without a valid
/// name, with an implausible progress, or with a name seen before is left out
/// with its reason; the other entries are still read.
fn read_challenge_progress(arr: &[Value]) -> SectionContent {
    let mut progress = std::collections::BTreeMap::new();
    let mut left_out = Vec::new();
    for (index, e) in arr.iter().enumerate() {
        let name = e["Name"].as_str().filter(|n| is_valid_tag(n));
        let mut leave_out = |reason: &str| {
            left_out.push(LeftOutEntry {
                index,
                tag: name.map(String::from),
                reason: reason.to_string(),
            });
        };
        let Some(name) = name else {
            leave_out("no valid Name");
            continue;
        };
        let count = match e.get("Progress") {
            None => 0,
            Some(v) => match v.as_u64().filter(|n| *n <= MAX_CHALLENGE_PROGRESS) {
                Some(n) => n,
                None => {
                    leave_out("Progress is not a plausible whole number");
                    continue;
                }
            },
        };
        if progress.contains_key(name) {
            leave_out("Name seen before");
            continue;
        }
        progress.insert(name.to_string(), count);
    }
    SectionContent::Progress { progress, left_out }
}

/// Reads `EndlessXP`: one entry per track of The Circuit the player chose
/// something for, also when its week has ended. An entry that is not complete
/// or has an implausible field is left out with its reason; the other entries
/// are still read.
fn read_circuit(arr: &[Value]) -> SectionContent {
    let mut tracks = Vec::new();
    let mut left_out = Vec::new();
    for (index, e) in arr.iter().enumerate() {
        match circuit_track(e) {
            Ok(track) => tracks.push(track),
            Err(reason) => left_out.push(LeftOutEntry {
                index,
                tag: e["Category"]
                    .as_str()
                    .filter(|t| is_valid_tag(t))
                    .map(String::from),
                reason: reason.to_string(),
            }),
        }
    }
    SectionContent::Circuit { tracks, left_out }
}

fn circuit_track(e: &Value) -> Result<BlobCircuitTrack, &'static str> {
    let steel_path = match e["Category"].as_str() {
        Some("EXC_NORMAL") => false,
        Some("EXC_HARD") => true,
        _ => return Err("Category is not a known track"),
    };
    let choices = short_list(&e["Choices"])
        .filter(|choices| !choices.is_empty())
        .ok_or("no valid Choices")?
        .iter()
        .map(|c| c.as_str().filter(|c| is_valid_tag(c)).map(String::from))
        .collect::<Option<Vec<_>>>()
        .ok_or("no valid Choices")?;
    let earned = match e.get("Earn") {
        // The game leaves out numbers that are 0.
        None => 0,
        Some(v) => whole_number(v, MAX_CIRCUIT_PROGRESS).ok_or("Earn is not a valid number")?,
    };
    let expiry_ms = date_ms(&e["Expiry"])
        .filter(|ms| *ms > 0)
        .ok_or("no valid Expiry")?;
    let tiers = match e.get("PendingRewards") {
        None => Vec::new(),
        Some(list) => short_list(list)
            .and_then(|list| list.iter().map(circuit_tier).collect())
            .ok_or("no valid PendingRewards")?,
    };
    Ok(BlobCircuitTrack {
        steel_path,
        choices,
        earned,
        expiry_ms,
        tiers,
    })
}

fn circuit_tier(tier: &Value) -> Option<BlobCircuitTier> {
    let rewards = short_list(&tier["Rewards"])?
        .iter()
        .map(|reward| {
            let path = reward["StoreItem"]
                .as_str()
                .filter(|p| p.starts_with("/Lotus/") && p.len() <= MAX_PATH_LEN)?;
            let count = whole_number(&reward["ItemCount"], MAX_CIRCUIT_COUNT).filter(|n| *n > 0)?;
            Some((path.to_string(), count))
        })
        .collect::<Option<Vec<_>>>()?;
    Some(BlobCircuitTier {
        progress: whole_number(&tier["RequiredTotalXp"], MAX_CIRCUIT_PROGRESS)?,
        rewards,
    })
}

/// An array of at most [`MAX_CIRCUIT_LIST`] entries.
fn short_list(value: &Value) -> Option<&Vec<Value>> {
    value.as_array().filter(|l| l.len() <= MAX_CIRCUIT_LIST)
}

/// A whole number from 0 to `max`, which has to fit in a `u32`.
fn whole_number(value: &Value, max: u64) -> Option<u32> {
    value
        .as_u64()
        .filter(|v| *v <= max)
        .and_then(|v| u32::try_from(v).ok())
}

/// A time in milliseconds since the Unix epoch. The game writes it as a string
/// or as a number.
fn date_ms(value: &Value) -> Option<i64> {
    let date = &value["$date"]["$numberLong"];
    date.as_str()
        .and_then(|s| s.parse::<i64>().ok())
        .or_else(|| date.as_i64())
}

/// A tag is a short game identifier such as `CetusSyndicate`.
fn is_valid_tag(tag: &str) -> bool {
    !tag.is_empty()
        && tag.len() <= MAX_TAG_LEN
        && tag.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

fn unreadable(expected: &'static str) -> SectionState {
    SectionState::Unreadable { expected }
}

/// The item path of an entry, when it is a game path.
fn lotus_item_type(e: &Value) -> Option<&str> {
    e["ItemType"]
        .as_str()
        .filter(|it| it.starts_with("/Lotus/"))
}

fn read_unique(arr: &[Value], section: &str, out: &mut Vec<BlobUniqueEntry>) {
    for e in arr {
        let Some(it) = lotus_item_type(e) else {
            continue;
        };
        let archon_shards = e["ArchonCrystalUpgrades"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|s| {
                        Some(ArchonShard {
                            color: s["Color"].as_str()?.to_string(),
                            upgrade_type: s["UpgradeType"].as_str().unwrap_or("").to_string(),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        let modular_parts = e["ModularParts"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|p| p.as_str().map(String::from))
                    .collect()
            })
            .unwrap_or_default();
        out.push(BlobUniqueEntry {
            item_type: it.to_string(),
            section: section.to_string(),
            polarized: e["Polarized"].as_u64().unwrap_or(0) as u32,
            xp: e["XP"].as_i64().unwrap_or(0),
            item_name: e["ItemName"].as_str().map(String::from),
            pet_name: e["Details"]["Name"].as_str().map(String::from),
            focus_lens: e["FocusLens"].as_str().map(String::from),
            archon_shards,
            modular_parts,
        });
    }
}

fn read_stackable(arr: &[Value], sockets: bool, out: &mut Vec<BlobStackableEntry>) {
    for e in arr {
        let Some(it) = lotus_item_type(e) else {
            continue;
        };
        let count = e["ItemCount"].as_i64().unwrap_or(0);
        if count <= 0 {
            continue;
        }
        out.push(BlobStackableEntry {
            item_type: it.to_string(),
            item_count: count,
            sockets: if sockets { e["Sockets"].as_i64() } else { None },
        });
    }
}

/// Riven paths contain "RandomMod"; rivens are listed apart from the mods.
fn is_riven(item_type: &str) -> bool {
    item_type.contains("RandomMod")
}

fn read_raw_upgrades(
    arr: &[Value],
    mods: &mut HashMap<String, ModCount>,
    rivens: &mut Vec<BlobRivenEntry>,
) {
    for e in arr {
        let Some(it) = lotus_item_type(e) else {
            continue;
        };
        let count = e["ItemCount"].as_i64().unwrap_or(0);
        if count <= 0 {
            continue;
        }
        if is_riven(it) {
            // Unrevealed rivens are stacked here and show only their type.
            rivens.push(BlobRivenEntry {
                item_id: String::new(),
                item_type: it.to_string(),
                riven_state: RivenState::Unrevealed,
                compat: None,
                challenge_type: None,
                challenge_complication: None,
                lvl_req: None,
                polarity: None,
                buffs: vec![],
                curses: vec![],
                mod_rank: 0,
                count: count as u32,
                rerolls: 0,
                mod_name: String::new(),
            });
            continue;
        }
        let mc = mods.entry(it.to_string()).or_default();
        *mc.by_rank.entry(0).or_insert(0) += count;
        mc.total += count;
    }
}

fn read_upgrades(
    arr: &[Value],
    mods: &mut HashMap<String, ModCount>,
    rivens: &mut Vec<BlobRivenEntry>,
) {
    for e in arr {
        let Some(it) = lotus_item_type(e) else {
            continue;
        };
        if is_riven(it) {
            if let Some(riven) = read_riven(e, it) {
                rivens.push(riven);
                continue;
            }
        }
        let rank = mod_rank(e["UpgradeFingerprint"].as_str());
        let mc = mods.entry(it.to_string()).or_default();
        *mc.by_rank.entry(rank).or_insert(0) += 1;
        mc.total += 1;
    }
}

/// A revealed or unlocked riven from `Upgrades`. `None` when its fingerprint
/// says neither, so the entry counts as a plain mod.
fn read_riven(e: &Value, item_type: &str) -> Option<BlobRivenEntry> {
    let fp_str = e["UpgradeFingerprint"].as_str().unwrap_or("{}");
    let fp = serde_json::from_str::<Value>(fp_str).ok()?;
    let item_id = e["ItemId"]["$oid"].as_str().unwrap_or("").to_string();
    if let Some(compat) = fp["compat"].as_str() {
        // Unlocked: a weapon is assigned and the stats are visible.
        let buffs = riven_stats(&fp["buffs"]);
        let curses = riven_stats(&fp["curses"]);
        let mod_name = compute_riven_mod_name(&buffs);
        return Some(BlobRivenEntry {
            item_id,
            item_type: item_type.to_string(),
            riven_state: RivenState::Unlocked,
            compat: Some(compat.to_string()),
            challenge_type: None,
            challenge_complication: None,
            lvl_req: fp["lvlReq"].as_u64().map(|v| v as u32),
            polarity: fp["pol"].as_str().map(String::from),
            mod_rank: fp["lvl"].as_u64().map(|v| v as u8).unwrap_or(0),
            count: 1,
            rerolls: fp["rerolls"].as_u64().unwrap_or(0) as u32,
            mod_name,
            buffs,
            curses,
        });
    }
    if fp["challenge"].is_object() {
        // Revealed: the challenge is known but not yet completed.
        return Some(BlobRivenEntry {
            item_id,
            item_type: item_type.to_string(),
            riven_state: RivenState::Revealed,
            compat: None,
            challenge_type: fp["challenge"]["Type"].as_str().map(String::from),
            challenge_complication: fp["challenge"]["Complication"].as_str().map(String::from),
            lvl_req: None,
            polarity: None,
            buffs: vec![],
            curses: vec![],
            mod_rank: 0,
            count: 1,
            rerolls: 0,
            mod_name: String::new(),
        });
    }
    None
}

fn riven_stats(value: &Value) -> Vec<BlobRivenStat> {
    value
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|s| {
                    Some(BlobRivenStat {
                        tag: s["Tag"].as_str()?.to_string(),
                        value: s["Value"].as_i64().unwrap_or(0),
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

/// The `lvl` field of a mod's UpgradeFingerprint; 0 for an unranked mod or a
/// missing fingerprint.
fn mod_rank(fingerprint: Option<&str>) -> u8 {
    fingerprint
        .and_then(|fp| {
            let pos = fp.find("\"lvl\":")?;
            let after = fp[pos + 6..].trim_start();
            let end = after
                .find(|c: char| !c.is_ascii_digit())
                .unwrap_or(after.len());
            after[..end].parse::<u8>().ok()
        })
        .unwrap_or(0)
}

/// Counts how often each item path occurs.
fn read_occurrences(arr: &[Value], out: &mut HashMap<String, i64>) {
    for e in arr {
        if let Some(it) = lotus_item_type(e) {
            *out.entry(it.to_string()).or_insert(0) += 1;
        }
    }
}

/// Mastery rank per item. Items at rank 0 are left out.
fn read_mastery(arr: &[Value], out: &mut HashMap<String, u32>) {
    for e in arr {
        let Some(it) = e["ItemType"].as_str() else {
            continue;
        };
        if let Some(xp) = e["XP"].as_i64() {
            let rank = xp_to_rank(xp, it);
            if rank > 0 {
                out.insert(it.to_string(), rank);
            }
        }
    }
}

fn read_pending_recipes(arr: &[Value], out: &mut Vec<BlobPendingRecipe>) {
    for e in arr {
        let Some(it) = e["ItemType"].as_str() else {
            continue;
        };
        let completion_ms = date_ms(&e["CompletionDate"]).unwrap_or(0);
        out.push(BlobPendingRecipe {
            item_type: it.to_string(),
            completion_ms,
        });
    }
}

fn read_consumed_suits(arr: &[Value], out: &mut Vec<String>) {
    out.extend(arr.iter().filter_map(|e| e["s"].as_str().map(String::from)));
}
