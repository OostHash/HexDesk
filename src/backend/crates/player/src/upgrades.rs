//! Archon Shards and Forma: what the scans store of them, as the screens show
//! them.

use std::collections::HashMap;

use hexdesk_blob::ArchonShard;
use serde::Serialize;

use crate::PlayerState;

/// One socketed Archon Shard.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ShardView {
    /// "Crimson", "Azure", "Viridian", "Amber", "Violet" or "Unknown".
    #[serde(rename = "type")]
    pub kind: &'static str,
    pub tauforged: bool,
    /// The boost, such as "Ability Strength"; `None` when the path names none.
    pub boost: Option<String>,
}

/// Colour prefixes as the game writes them; a number picks one by its
/// remainder of 5.
const SHARD_TYPES: [(&str, &str); 5] = [
    ("ACC_RED", "Crimson"),
    ("ACC_BLUE", "Azure"),
    ("ACC_GREEN", "Viridian"),
    ("ACC_YELLOW", "Amber"),
    ("ACC_PURPLE", "Violet"),
];

/// A shard as the screens show it. The game writes the colour as a name
/// ("ACC_YELLOW_MYTHIC") or as a number 0–9, where 5 and up is Tauforged.
pub fn shard_view(shard: &ArchonShard) -> ShardView {
    let upper = shard.color.to_uppercase();
    let number = (!upper.is_empty() && upper.bytes().all(|b| b.is_ascii_digit()))
        .then(|| upper.parse::<u64>().ok())
        .flatten();
    let color = number.map_or(upper.as_str(), |n| SHARD_TYPES[(n % 5) as usize].0);
    let tauforged =
        color.contains("MYTHIC") || color.contains("TAU") || number.is_some_and(|n| n >= 5);
    let kind = SHARD_TYPES
        .iter()
        .find(|(prefix, _)| color.starts_with(prefix))
        .map_or("Unknown", |(_, kind)| kind);
    let segment = shard.upgrade_type.rsplit('/').next().unwrap_or_default();
    let name = segment
        .strip_prefix("ArchonCrystalUpgrade")
        .map_or(segment, |rest| {
            rest.strip_prefix("Warframe")
                .or_else(|| rest.strip_prefix("Companion"))
                .unwrap_or(rest)
        });
    let boost = spaced(name);
    ShardView {
        kind,
        tauforged,
        boost: (!boost.is_empty()).then_some(boost),
    }
}

/// "AbilityStrength" → "Ability Strength".
fn spaced(name: &str) -> String {
    let mut out = String::with_capacity(name.len() + 4);
    for c in name.chars() {
        if c.is_ascii_uppercase() && !out.is_empty() {
            out.push(' ');
        }
        out.push(c);
    }
    out
}

/// The Archon Shards socketed in each warframe and the Forma applied to each
/// item, by unique name. Every scan rebuilds both from the whole inventory,
/// so a snapshot always replaces the one before it.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct ItemUpgrades {
    /// Only items with at least one shard.
    pub socketed_shards: HashMap<String, Vec<ShardView>>,
    /// Only items with at least one Forma.
    pub forma_counts: HashMap<String, u32>,
}

impl ItemUpgrades {
    /// The snapshot of the shards and Forma a scan keeps.
    pub fn new(shards: &HashMap<String, Vec<ArchonShard>>, forma: &HashMap<String, u32>) -> Self {
        ItemUpgrades {
            socketed_shards: shards
                .iter()
                .filter(|(_, list)| !list.is_empty())
                .map(|(path, list)| (path.clone(), list.iter().map(shard_view).collect()))
                .collect(),
            forma_counts: forma
                .iter()
                .filter(|(_, &count)| count > 0)
                .map(|(path, &count)| (path.clone(), count))
                .collect(),
        }
    }

    /// The snapshot of a stored player state.
    pub fn of(player: &PlayerState) -> Self {
        ItemUpgrades {
            socketed_shards: player
                .items
                .iter()
                .filter(|(_, item)| !item.archon_shards.is_empty())
                .map(|(path, item)| {
                    (
                        path.to_string(),
                        item.archon_shards.iter().map(shard_view).collect(),
                    )
                })
                .collect(),
            forma_counts: player
                .items
                .iter()
                .filter_map(|(path, item)| {
                    item.forma_count
                        .filter(|&count| count > 0)
                        .map(|count| (path.to_string(), count))
                })
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shard(upgrade_type: &str, color: &str) -> ArchonShard {
        ArchonShard {
            upgrade_type: upgrade_type.to_string(),
            color: color.to_string(),
        }
    }

    #[test]
    fn a_shard_reads_its_colour_and_boost() {
        assert_eq!(
            shard_view(&shard(
                "/Lotus/Upgrades/Invigorations/ArchonCrystalUpgrades/ArchonCrystalUpgradeWarframeAbilityStrength",
                "ACC_RED"
            )),
            ShardView {
                kind: "Crimson",
                tauforged: false,
                boost: Some("Ability Strength".to_string()),
            }
        );
        assert_eq!(
            shard_view(&shard(
                "/X/ArchonCrystalUpgradeCompanionHealth",
                "acc_green"
            ))
            .boost,
            Some("Health".to_string())
        );
    }

    #[test]
    fn a_tauforged_shard_is_named_or_numbered_from_five() {
        let mythic = shard_view(&shard("/X/Y", "ACC_YELLOW_MYTHIC"));
        assert_eq!((mythic.kind, mythic.tauforged), ("Amber", true));
        let six = shard_view(&shard("/X/Y", "6"));
        assert_eq!((six.kind, six.tauforged), ("Azure", true));
        let four = shard_view(&shard("/X/Y", "4"));
        assert_eq!((four.kind, four.tauforged), ("Violet", false));
    }

    #[test]
    fn an_unknown_colour_and_an_empty_boost_stay_readable() {
        let view = shard_view(&shard("/X/ArchonCrystalUpgradeWarframe", "ACC_ORANGE"));
        assert_eq!(view.kind, "Unknown");
        assert_eq!(view.boost, None);
    }

    #[test]
    fn a_snapshot_leaves_out_items_without_shards_or_forma() {
        let shards = HashMap::from([
            ("/Volt".to_string(), vec![shard("/X/Y", "ACC_RED")]),
            ("/Excalibur".to_string(), Vec::new()),
        ]);
        let forma = HashMap::from([("/Volt".to_string(), 2), ("/Braton".to_string(), 0)]);

        let snapshot = ItemUpgrades::new(&shards, &forma);

        assert_eq!(snapshot.socketed_shards.len(), 1);
        assert_eq!(snapshot.socketed_shards["/Volt"][0].kind, "Crimson");
        assert_eq!(
            snapshot.forma_counts,
            HashMap::from([("/Volt".to_string(), 2)])
        );
    }
}
