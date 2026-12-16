use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Default)]
pub struct ModCount {
    /// Total copies owned (all ranks combined)
    pub total: i64,
    /// rank (0 = unranked) → count at that rank
    pub by_rank: HashMap<u8, i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct BlobRivenStat {
    pub tag: String,
    pub value: i64,
}

/// Which stage of unlocking a riven is at. Matches warframe.market terminology.
#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum RivenState {
    /// From RawUpgrades — only the weapon type (Rifle/Pistol/Melee…) is visible.
    Unrevealed,
    /// From Upgrades with a `challenge` fingerprint but no `compat` — challenge is visible
    /// but not yet completed; weapon has not been assigned.
    Revealed,
    /// From Upgrades with a `compat` — weapon assigned, stats fully visible.
    #[default]
    Unlocked,
}

/// One owned riven mod (unrevealed, revealed, or fully unlocked).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BlobRivenEntry {
    /// MongoDB ObjectId hex string (empty for unrevealed stacks).
    pub item_id: String,
    /// Lotus path, e.g. /Lotus/Upgrades/Mods/Randomized/LotusMeleeRandomModRare
    pub item_type: String,
    /// Which stage this riven is at (unrevealed / revealed / unlocked).
    /// Saved entries without this field read as Unlocked.
    #[serde(default)]
    pub riven_state: RivenState,
    /// Weapon unique_name from `compat` field. Only present for Unlocked rivens.
    pub compat: Option<String>,
    /// Challenge path from fingerprint. Only present for Revealed rivens.
    /// e.g. "/Lotus/Types/Challenges/HighExterminationUndetected"
    #[serde(default)]
    pub challenge_type: Option<String>,
    /// Complication path. e.g. "/Lotus/Types/Challenges/Complications/SoloPlayer"
    #[serde(default)]
    pub challenge_complication: Option<String>,
    /// MR required to equip.
    pub lvl_req: Option<u32>,
    /// Polarity slot (AP_ATTACK, AP_DEFENSE, etc.).
    pub polarity: Option<String>,
    pub buffs: Vec<BlobRivenStat>,
    pub curses: Vec<BlobRivenStat>,
    /// Current mod level (rank).
    pub mod_rank: u8,
    /// >1 for stacked unrevealed rivens of the same type.
    pub count: u32,
    /// Number of times this riven has been re-rolled (Kuva spent). 0 = never rolled.
    #[serde(default)]
    pub rerolls: u32,
    /// Generated riven mod name (e.g. "cronitron"). Computed from buffs at parse time.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub mod_name: String,
}

/// One Archon Shard socketed into a Warframe.
/// `upgrade_type` is the effect path (e.g. `.../ArchonCrystalUpgradeWarframeEnergyMax`).
/// `color` is the raw string value from the JSON (e.g. `"ACC_CRIMSON"`, `"ACC_AZURE_TAUFORGED"`).
#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
pub struct ArchonShard {
    pub upgrade_type: String,
    pub color: String,
}

// ─── Blob inventory types ─────────────────────────────────────────────────────

/// Parsed representation of an Actual_inventory_FULL_ACCOUNT blob.
/// Single authoritative source for all inventory data.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct BlobInventory {
    pub credits: i64,
    pub endo: i64,
    pub platinum: i64,
    pub free_platinum: i64,
    pub mastery_level: u32,
    pub unique_items: Vec<BlobUniqueEntry>,
    pub stackable_items: Vec<BlobStackableEntry>,
    /// Aggregated from RawUpgrades (unranked) + Upgrades (ranked).
    pub mods: HashMap<String, ModCount>,
    /// FlavourItems — glyphs, palettes, emotes, titles, ship skins. Path → occurrence count.
    pub flavour_items: HashMap<String, i64>,
    /// WeaponSkins — sigils and cosmetic weapon overlays. Path → occurrence count.
    pub weapon_skins: HashMap<String, i64>,
    /// Path → mastery rank derived from XPInfo.
    pub mastery_data: HashMap<String, u32>,
    pub pending_recipes: Vec<BlobPendingRecipe>,
    /// Warframe paths fed to Helminth (InfestedFoundry.ConsumedSuits).
    pub consumed_suits: Vec<String>,
    /// All owned riven mods (veiled and revealed).
    pub rivens: Vec<BlobRivenEntry>,
    /// Standing and rank per syndicate, from `Affiliations`.
    pub standing: Vec<BlobStanding>,
    /// Standing that can still be earned today, per daily pool such as
    /// `DailyAffiliationCetus`.
    pub daily_standing: HashMap<String, i64>,
    /// The player's tracks of The Circuit, from `EndlessXP`. Tracks of weeks
    /// that have ended can be among them.
    pub circuit: Vec<BlobCircuitTrack>,
    /// How far the player is in each challenge, by its name, such as
    /// `SeasonDailyArtist`, from `ChallengeProgress`.
    pub challenge_progress: HashMap<String, u64>,
}

/// A track of The Circuit the player made a choice for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlobCircuitTrack {
    /// Whether it is the Steel Path track, or else the Normal one.
    pub steel_path: bool,
    /// The chosen warframe or weapons, by the game's internal names.
    pub choices: Vec<String>,
    /// The progress made.
    pub earned: u32,
    /// When the week of the track ends, in milliseconds since the Unix epoch.
    pub expiry_ms: i64,
    pub tiers: Vec<BlobCircuitTier>,
}

/// What the player gets at a tier of The Circuit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlobCircuitTier {
    /// The progress the tier takes in all.
    pub progress: u32,
    /// Item path and amount per reward.
    pub rewards: Vec<(String, u32)>,
}

/// The player's standing with one syndicate.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlobStanding {
    /// The syndicate's tag, such as `CetusSyndicate`.
    pub tag: String,
    /// Standing; negative with a syndicate that opposes the player.
    pub standing: i64,
    /// Standing rank; negative below neutral.
    pub rank: i32,
}

/// An `Affiliations`, `EndlessXP` or `ChallengeProgress` entry that was left
/// out, and why.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LeftOutEntry {
    /// Where the entry stands in the section, from 0.
    pub index: usize,
    /// The entry's `Tag`, `Category` or `Name`, when it has a valid one.
    pub tag: Option<String>,
    pub reason: String,
}

/// One owned unique item (warframe, weapon, companion, archwing, amp, mech).
/// Multiple entries with the same item_type = multiple owned copies.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BlobUniqueEntry {
    pub item_type: String,
    pub section: String,
    pub polarized: u32,
    /// Raw XP from the blob — used to compute rank via `xp_to_rank`.
    /// For gilded modular items (Amps, Kitguns, Zaws) XP resets to 0 on gilding,
    /// so this reflects post-gild progress.
    pub xp: i64,
    /// Player-assigned name (set when an item is gilded in the Foundry).
    pub item_name: Option<String>,
    pub pet_name: Option<String>,
    pub focus_lens: Option<String>,
    pub archon_shards: Vec<ArchonShard>,
    /// Component paths for modular items (Amps, Kitguns, Zaws).
    /// Populated from the blob's `ModularParts` array.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub modular_parts: Vec<String>,
}

/// A stackable item: resource, blueprint, relic, Ayatan sculpture, etc.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BlobStackableEntry {
    pub item_type: String,
    pub item_count: i64,
    /// Ayatan sockets (FusionTreasures only).
    pub sockets: Option<i64>,
}

/// Active Foundry crafting job parsed from PendingRecipes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BlobPendingRecipe {
    pub item_type: String,
    pub completion_ms: i64,
}

/// Convert raw affinity XP to item rank.
/// Formula from Warframe wiki: cumulative XP to reach rank N is 1000×N² for
/// Warframes/Sentinels/companions, 500×N² for all weapon types.
/// Invert: rank = floor(sqrt(xp / base)).
/// No upper cap — some weapons (e.g. Paracesis) can exceed rank 30.
pub fn xp_to_rank(xp: i64, path: &str) -> u32 {
    let base = if path.contains("/Powersuits/")
        || path.contains("/SentinelPowersuits/")
        || path.contains("/Types/Friendly/")
        || path.contains("/Types/Game/KubrowPet/")
        || path.contains("/Types/Game/CatbrowPet/")
    {
        1000.0f64
    } else {
        500.0f64
    };
    (xp as f64 / base).sqrt().floor() as u32
}
