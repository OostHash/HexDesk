//! What the player owns, as the last full account blob showed it, kept
//! between runs.
//!
//! The state holds only ownership: counts, ranks, mastery, subsumed
//! warframes, shards, forma, modular builds and rivens, keyed by item
//! identity, the player's syndicate standing and the progress in The Circuit.
//! Names, categories, prices and every other fact about an item come from the
//! catalogue or the market when they are needed, so a stored state never
//! disagrees with them.
//!
//! The serialized form is the app's inventory state file. Fields a stored
//! file holds that the state no longer has are ignored when it is read, and
//! [`PlayerState::normalized`] moves keys to their identity, so a file from
//! an earlier version reads into the current shape.

use std::collections::{BTreeMap, HashMap, HashSet};

use hexdesk_blob::{
    ArchonShard, BlobInventory, BlobRivenEntry, BlobUniqueEntry, ModCount, Scalar, SectionKind,
    SECTIONS,
};
use hexdesk_model::{CircuitRun, CircuitRunTier, ItemId, Standing, SyndicateStanding};
use serde::{Deserialize, Serialize};

/// The rank items are capped at for mastery. Raw XP can go past it.
const MAX_ITEM_RANK: u32 = 30;

/// Everything the player owns.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PlayerState {
    /// Owned items by identity.
    #[serde(default)]
    pub items: HashMap<ItemId, OwnedItem>,
    /// The player's own mastery rank.
    #[serde(default)]
    pub mastery_rank: Option<u32>,
    /// Every owned riven mod, veiled and revealed.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rivens: Vec<BlobRivenEntry>,
    /// Standing and rank per syndicate, and what is left of each daily pool.
    #[serde(default, skip_serializing_if = "Standing::is_empty")]
    pub standing: Standing,
    /// The tracks of The Circuit the player made a choice for. Tracks of weeks
    /// that have ended can be among them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub circuit: Vec<CircuitRun>,
    /// How far the player is in each Nightwave challenge, by its name, such
    /// as `SeasonDailyArtist`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub nightwave_progress: BTreeMap<String, u32>,
}

/// What the player owns of one item.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct OwnedItem {
    /// Owned copies, or the quantity of a stackable item.
    #[serde(default)]
    pub amount: i64,
    /// Item rank reached for mastery, 0 to 30; 0 when not levelled.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub mastery_rank: u32,
    /// Archon shards socketed in a warframe.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub archon_shards: Vec<ArchonShard>,
    /// The components a modular item is built from.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub modular_parts: Vec<ModularPart>,
    /// Copies by rank, for mods, arcanes and rivens. The counts add up to
    /// `amount`. Ranks are strings because the file keeps them as JSON keys.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mod_ranks: Option<HashMap<String, i64>>,
    /// Forma applied to the item.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub forma_count: Option<u32>,
    /// The warframe was fed to the Helminth.
    #[serde(default, skip_serializing_if = "is_false")]
    pub subsumed: bool,
    /// The item came from FlavourItems or WeaponSkins (glyphs, palettes,
    /// skins, sigils).
    #[serde(default, skip_serializing_if = "is_false")]
    pub is_flavour: bool,
    /// The item came from a section that counts copies (MiscItems, Recipes,
    /// FlavourItems, WeaponSkins) or is stackable by correction. Some of these
    /// have paths of unique items (Kubrow eggs, blueprints and parts under
    /// `/Lotus/Powersuits/`), and this is what keeps them counted rather than
    /// owned once.
    #[serde(default, skip_serializing_if = "is_false")]
    pub is_stackable: bool,
}

/// One component of a modular item (an amp prism, a kitgun barrel).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ModularPart {
    pub path: ItemId,
}

fn is_false(v: &bool) -> bool {
    !v
}

fn is_zero(v: &u32) -> bool {
    *v == 0
}

impl OwnedItem {
    /// Copies by rank, for mods, arcanes and rivens.
    pub fn ranks(&self) -> Option<HashMap<u8, i64>> {
        self.mod_ranks.as_ref().map(|ranks| {
            ranks
                .iter()
                .filter_map(|(r, &c)| r.parse::<u8>().ok().map(|rank| (rank, c)))
                .collect()
        })
    }
}

impl PlayerState {
    /// The state with every key moved to its identity. A key that already
    /// was an identity wins over one that normalizes to it.
    pub fn normalized(self) -> PlayerState {
        let mut items: HashMap<ItemId, OwnedItem> = HashMap::with_capacity(self.items.len());
        let mut moved = Vec::new();
        for (key, mut item) in self.items {
            for part in &mut item.modular_parts {
                part.path = ItemId::from_path(part.path.as_str());
            }
            let id = ItemId::from_path(key.as_str());
            if id == key {
                items.insert(id, item);
            } else {
                moved.push((id, item));
            }
        }
        for (id, item) in moved {
            items.entry(id).or_insert(item);
        }
        PlayerState { items, ..self }
    }

    /// The subsumed warframes.
    pub fn consumed_suits(&self) -> Vec<String> {
        self.items
            .iter()
            .filter(|(_, v)| v.subsumed)
            .map(|(k, _)| k.to_string())
            .collect()
    }

    /// Counts of the items counted by quantity: stackable items, cosmetics
    /// (once each) and every item outside the unique paths.
    pub fn quantities(&self) -> HashMap<String, i64> {
        self.items
            .iter()
            .filter(|(k, v)| {
                v.is_flavour
                    || (v.mod_ranks.is_none()
                        && (v.is_stackable || !is_unique_path(k.as_str()))
                        && v.amount > 0)
            })
            .map(|(k, v)| (k.to_string(), if v.is_flavour { 1 } else { v.amount }))
            .collect()
    }

    /// The unique items owned, each once: warframes, weapons, companions and
    /// the rest of [`is_unique_path`], apart from stackable items.
    pub fn unique(&self) -> HashMap<String, i64> {
        self.items
            .iter()
            .filter(|(k, v)| {
                v.mod_ranks.is_none()
                    && !v.is_stackable
                    && v.amount > 0
                    && is_unique_path(k.as_str())
            })
            .map(|(k, _)| (k.to_string(), 1))
            .collect()
    }

    /// Mods, arcanes and rivens with their copies by rank.
    pub fn mods(&self) -> HashMap<String, ModCount> {
        self.items
            .iter()
            .filter_map(|(k, v)| {
                v.ranks().map(|by_rank| {
                    (
                        k.to_string(),
                        ModCount {
                            total: v.amount,
                            by_rank,
                        },
                    )
                })
            })
            .collect()
    }

    /// The state a full account blob describes. Every section is taken as
    /// read: the blob replaces the whole state. Paths in `excluded` are left
    /// out; paths in `stackable` are counted even when they are unique items.
    pub fn from_blob(
        blob: &BlobInventory,
        excluded: &HashSet<String>,
        stackable: &HashSet<String>,
    ) -> PlayerState {
        let mut items: HashMap<ItemId, OwnedItem> = HashMap::new();
        fn owned<'a>(items: &'a mut HashMap<ItemId, OwnedItem>, path: &str) -> &'a mut OwnedItem {
            items.entry(ItemId::from_path(path)).or_default()
        }

        // Currencies have virtual paths that no catalogue holds.
        owned(&mut items, "/_currency/Credits").amount = blob.credits;
        owned(&mut items, "/_currency/Endo").amount = blob.endo;
        owned(&mut items, "/_currency/Platinum").amount = blob.platinum - blob.free_platinum;
        owned(&mut items, "/_currency/PlatinumGift").amount = blob.free_platinum;

        for entry in &blob.unique_items {
            // A modular build is keyed by its component, which is checked
            // against `excluded` instead of the generic wrapper type: the
            // wrapper types are excluded while the components are not.
            if let Some(component) = modular_component_path(entry) {
                if excluded.contains(&component) {
                    continue;
                }
                let item = owned(&mut items, &component);
                item.amount += 1;
                if entry.item_name.is_some() {
                    let rank =
                        hexdesk_blob::xp_to_rank(entry.xp, &entry.item_type).min(MAX_ITEM_RANK);
                    item.mastery_rank = item.mastery_rank.max(rank);
                }
                continue;
            }
            if excluded.contains(&entry.item_type) {
                continue;
            }
            if stackable.contains(&entry.item_type) {
                let item = owned(&mut items, &entry.item_type);
                item.amount += 1;
                item.is_stackable = true;
                continue;
            }
            let item = owned(&mut items, &entry.item_type);
            item.amount = 1;
            item.archon_shards = entry.archon_shards.clone();
            if entry.polarized > 0 {
                item.forma_count = Some(entry.polarized);
            }
            item.modular_parts = entry
                .modular_parts
                .iter()
                .map(|p| ModularPart {
                    path: ItemId::from_path(p),
                })
                .collect();
        }

        for path in &blob.consumed_suits {
            if !excluded.contains(path) {
                owned(&mut items, path).subsumed = true;
            }
        }

        // Resources, relics, blueprints, ayatan and decorations.
        for entry in &blob.stackable_items {
            if excluded.contains(&entry.item_type) || entry.item_count <= 0 {
                continue;
            }
            // A modular build keyed by this component above stays as it is.
            if items.contains_key(&ItemId::from_path(&entry.item_type)) {
                continue;
            }
            let item = owned(&mut items, &entry.item_type);
            item.amount = entry.item_count;
            item.is_stackable = true;
        }

        for (path, mc) in &blob.mods {
            if !excluded.contains(path) {
                set_ranks(owned(&mut items, path), mc);
            }
        }

        // Rivens are kept as mods too, grouped by type, so a start from the
        // stored state knows their counts and does not report them as new.
        let mut riven_counts: HashMap<String, ModCount> = HashMap::new();
        for riven in &blob.rivens {
            let mc = riven_counts.entry(riven.item_type.clone()).or_default();
            mc.total += riven.count as i64;
            *mc.by_rank.entry(riven.mod_rank).or_insert(0) += riven.count as i64;
        }
        for (path, mc) in &riven_counts {
            if !excluded.contains(path) {
                set_ranks(owned(&mut items, path), mc);
            }
        }

        // Glyphs, palettes, emotes and ship skins (FlavourItems) and sigils
        // (WeaponSkins): the number of occurrences is the amount owned.
        for (path, &count) in blob.flavour_items.iter().chain(blob.weapon_skins.iter()) {
            if excluded.contains(path) {
                continue;
            }
            let item = owned(&mut items, path);
            item.amount = count;
            item.is_flavour = true;
            item.is_stackable = true;
        }

        for (path, &rank) in &blob.mastery_data {
            if rank > 0 {
                owned(&mut items, path).mastery_rank = rank.min(MAX_ITEM_RANK);
            }
        }

        for path in excluded {
            items.remove(&ItemId::from_path(path));
        }

        PlayerState {
            items,
            mastery_rank: (blob.mastery_level > 0).then_some(blob.mastery_level),
            rivens: blob.rivens.clone(),
            standing: Standing {
                syndicates: blob
                    .standing
                    .iter()
                    .map(|s| {
                        let standing = SyndicateStanding {
                            standing: s.standing,
                            rank: s.rank,
                        };
                        (s.tag.clone(), standing)
                    })
                    .collect(),
                read_at: None,
                daily_left: blob
                    .daily_standing
                    .iter()
                    .map(|(pool, &left)| (pool.clone(), left))
                    .collect(),
                daily_read_at: None,
            },
            circuit: blob
                .circuit
                .iter()
                .map(|track| CircuitRun {
                    steel_path: track.steel_path,
                    choices: track.choices.clone(),
                    earned: track.earned,
                    expiry_ms: track.expiry_ms,
                    tiers: track
                        .tiers
                        .iter()
                        .map(|tier| CircuitRunTier {
                            progress: tier.progress,
                            rewards: tier
                                .rewards
                                .iter()
                                .map(|(path, count)| (ItemId::from_path(path), *count))
                                .collect(),
                        })
                        .collect(),
                })
                .collect(),
            // The section also counts credits, play time and other challenges;
            // the names of Nightwave challenges begin with `Season`.
            nightwave_progress: blob
                .challenge_progress
                .iter()
                .filter(|(name, _)| name.starts_with("Season"))
                .map(|(name, &n)| (name.clone(), u32::try_from(n).unwrap_or(u32::MAX)))
                .collect(),
        }
    }

    /// Sets when the standing in this state was read: the time `scan` last
    /// read `Affiliations`, and the latest time it read a daily pool.
    pub fn stamp_standing(&mut self, scan: &crate::ScanState) {
        self.standing.read_at = SECTIONS
            .iter()
            .find(|s| s.kind == SectionKind::Affiliations)
            .and_then(|s| scan.read_at(s.name));
        self.standing.daily_read_at = SECTIONS
            .iter()
            .filter(|s| s.kind == SectionKind::Scalar(Scalar::DailyStanding))
            .filter_map(|s| scan.read_at(s.name))
            .max();
    }
}

fn set_ranks(item: &mut OwnedItem, mc: &ModCount) {
    item.amount = mc.total;
    item.mod_ranks = Some(
        mc.by_rank
            .iter()
            .map(|(&r, &c)| (r.to_string(), c))
            .collect(),
    );
}

/// True for the paths of unique items: warframes, weapons, companions,
/// archwings, sentinels and necramechs, owned once each. Glyphs and sigils
/// are not among them; they are counted like resources.
pub fn is_unique_path(p: &str) -> bool {
    p.starts_with("/Lotus/Powersuits/")
        || p.starts_with("/Lotus/Weapons/")
        || p.starts_with("/Lotus/Archwing/")
        || p.starts_with("/Lotus/Types/Sentinels/SentinelPowersuits/")
        || p.starts_with("/Lotus/Types/Sentinels/SentinelWeapons/")
        || p.starts_with("/Lotus/Types/Friendly/")
        || (p.starts_with("/Lotus/Types/Game/CatbrowPet/") && !p.contains("/Colors/"))
        || (p.starts_with("/Lotus/Types/Game/KubrowPet/") && !p.contains("/Colors/"))
        || p.starts_with("/Lotus/Types/Game/CrewShip/")
        || p.starts_with("/Lotus/Types/Enemies/")
}

/// The component path a modular weapon is keyed by, or `None` for anything that
/// is not modular. Amps, zaws and kitguns all share one generic `item_type` per
/// weapon class, so keying by it would collapse every owned copy onto one path
/// that is not in the catalogue. The component identifies the build instead:
/// the prism (Barrel) for amps, the tip for zaws, the barrel for kitguns.
///
/// The stored state and the change detection must key these the same way.
/// When they disagree, the stored state seeds a quantity the first scanned
/// blob cannot reproduce, and the difference is reported as a real change.
pub fn modular_component_path(entry: &BlobUniqueEntry) -> Option<String> {
    let marker = match entry.section.as_str() {
        "OperatorAmps" => "Barrel",
        "Melee" if entry.item_type.contains("LotusModularWeapon") => "/Tip",
        "Pistols" if entry.item_type.contains("LotusModularSecondary") => "Barrel",
        _ => return None,
    };
    Some(
        entry
            .modular_parts
            .iter()
            .find(|p| p.contains(marker))
            .cloned()
            .unwrap_or_else(|| entry.item_type.clone()),
    )
}
