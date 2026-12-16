//! The catalogue's value types.

use std::collections::{HashMap, HashSet};

/// Diagnostic labels stored with offers whose localized name has not resolved.
pub const UNIDENTIFIED_ITEM_PREFIX: &str = "Unidentified item · ";
pub const UNIDENTIFIED_SHOP_PREFIX: &str = "Unidentified shop · ";
pub const UNIDENTIFIED_SYNDICATE_PREFIX: &str = "Unidentified syndicate · ";

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct WfcdItem {
    pub name: String,
    pub unique_name: String,
    pub category: String,
    /// WFCD `type` field — most granular discriminator (110 values). Always set.
    pub item_type: String,
    /// WFCD `productCategory` field — inventory slot type. Empty string when not set (~93% of items).
    pub product_category: String,
    pub image_name: Option<String>,
    /// Some(true) = vaulted, Some(false) = unvaulted, None = no vault status (non-prime)
    pub vaulted: Option<bool>,
    pub ducats: Option<u32>,
    pub mastery_req: Option<u32>,
    /// Riven disposition multiplier (omegaAttenuation). Present on weapons only.
    pub omega_attenuation: Option<f32>,
    /// Maximum rank a mod can be fused to (fusionLimit from WFCD). Present on mods only.
    pub fusion_limit: Option<u32>,
    /// Maximum level cap override (maxLevelCap from WFCD). Present on items with non-standard max levels.
    pub max_level_cap: Option<u32>,
    /// Whether the item can be traded between players (tradable from WFCD).
    pub tradable: Option<bool>,
    /// Whether levelling this item grants mastery XP (masterable from WFCD).
    pub masterable: Option<bool>,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct RecipeComponent {
    pub unique_name: String,
    pub name: String,
    pub count: u32,
    /// How many of this item you receive when crafted (usually 1, but some recipes produce multiple)
    #[serde(default = "default_one")]
    pub result_count: u32,
    pub components: Vec<RecipeComponent>,
}

fn default_one() -> u32 {
    1
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct RelicReward {
    pub unique_name: String,
    pub name: String,
    /// "Bronze" = Common, "Silver" = Uncommon, "Gold" = Rare
    pub rarity: String,
    pub image_name: Option<String>,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct SyndicateOffer {
    pub unique_name: String,
    pub name: String,
    pub category: String,
    pub image_name: Option<String>,
    pub tier: String,
    pub ducats: Option<u32>,
    /// For Blueprint items: the unique_name of the item crafted from this blueprint.
    /// None for mods, sigils, and other directly-owned items.
    #[serde(default)]
    pub result_unique: Option<String>,
    /// The standing one purchase costs; `None` when the source gives no
    /// valid price.
    #[serde(default)]
    pub standing: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub credits: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rank_number: Option<u32>,
    /// How many one purchase gives, such as 5 for "5x Roller Specter".
    #[serde(default = "one")]
    pub quantity: u32,
}

fn one() -> u32 {
    1
}

/// When the shop itself is available. An open shop can still rotate its stock.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShopAvailability {
    Permanent,
    Rotating,
    EventOnly,
    Unavailable,
    #[default]
    Unknown,
}

/// A shop and what it sells.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Vendor {
    /// Stable id, such as `teshin`.
    pub id: String,
    pub name: String,
    /// Sidebar group.
    pub group: String,
    #[serde(default)]
    pub npc: Option<String>,
    #[serde(default)]
    pub location: Option<String>,
    #[serde(default)]
    pub syndicate: Option<String>,
    #[serde(default)]
    pub availability: ShopAvailability,
    /// Affiliation tag used by the world state for Nightwave seasons.
    #[serde(default)]
    pub season: Option<String>,
    pub offers: Vec<VendorOffer>,
}

/// One item a vendor sells.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct VendorOffer {
    pub unique_name: String,
    pub name: String,
    pub category: String,
    pub image_name: Option<String>,
    /// For a blueprint: the unique_name of what it crafts.
    pub result_unique: Option<String>,
    /// How many one purchase gives.
    pub quantity: u32,
    /// What one purchase costs, all parts together. Empty when the price is
    /// random or the source gives no valid price.
    pub prices: Vec<VendorPrice>,
    /// The vendor picks the price from a pool each time the item is offered.
    pub random_price: bool,
    /// The item is offered only in some rotations.
    pub rotates: bool,
    /// How often the item can be bought per rotation.
    pub purchase_limit: Option<u32>,
    #[serde(default)]
    pub syndicate_tag: Option<String>,
    #[serde(default)]
    pub rank_number: Option<u32>,
}

/// One reward of a mission's reward table.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct TableReward {
    pub unique_name: String,
    pub name: String,
    /// The category of the catalogue item; `None` when the catalogue does not
    /// list it.
    pub category: Option<String>,
    pub count: u32,
    /// The chance of this reward, 0 to 1.
    pub chance: f64,
}

/// What a bundle of credits or Endo gives.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct CurrencyBundle {
    /// "Credits" or "Endo".
    pub currency: String,
    pub amount: u32,
}

/// One part of a price.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct VendorPrice {
    /// The item path of the currency, `/_currency/Credits` or
    /// `/_currency/Platinum`, or `/_focus/<School>` for focus.
    pub currency: String,
    /// The currency's display name; `None` when no name table knows it.
    pub name: Option<String>,
    /// The price, or the lowest it can be when the vendor varies it.
    pub min: u32,
    pub max: u32,
}

#[derive(serde::Serialize, serde::Deserialize)]
pub struct FetchResult {
    pub items: Vec<WfcdItem>,
    /// parent unique_name → list of components needed to craft it
    pub recipes: HashMap<String, Vec<RecipeComponent>>,
    /// component unique_name → list of relic unique_names that can drop it
    pub relic_drops: HashMap<String, Vec<String>>,
    /// relic unique_name → 6 rewards sorted Bronze×3, Silver×2, Gold×1
    pub relic_rewards: HashMap<String, Vec<RelicReward>>,
    /// blueprint_unique → (display name, ducats)
    /// Built from ExportRecipes × WFCD display_names. Used to enrich the frontend catalog.
    pub blueprint_names: HashMap<String, (String, Option<u32>)>,
    /// blueprint unique_name → the unique_name of what it crafts, from
    /// ExportRecipes.
    #[serde(default)]
    pub blueprint_results: HashMap<String, String>,
    /// Canonical relic reward display names from the Warframe Wiki Module:Void.
    /// Lower-cased. Used as a name-based whitelist for the overlay catalog so that
    /// path-mismatch issues between ExportRecipes and WFCD never exclude a valid reward.
    pub wiki_reward_names: HashSet<String>,
    /// syndicate name → items available for purchase from that syndicate's store
    pub syndicate_catalog: HashMap<String, Vec<SyndicateOffer>>,
    /// The vendors HexDesk shows, from ExportVendors.
    #[serde(default)]
    pub vendors: Vec<Vendor>,
    /// weapon unique_name → omegaAttenuation (riven disposition), from the
    /// WFCD item data.
    pub weapon_dispositions: HashMap<String, f32>,
    /// challenge path → its name, task and standing, from ExportNightwave.
    #[serde(default)]
    pub nightwave_challenges: HashMap<String, hexdesk_model::NightwaveChallenge>,
    /// reward table path → the rewards of each of its parts. The tables of
    /// The Descendia have the title of the official drop tables instead.
    /// From ExportRewards and the WFCD drop data.
    #[serde(default)]
    pub reward_tables: HashMap<String, Vec<Vec<TableReward>>>,
    /// bundle path → the credits or Endo it gives, from ExportCreditBundles and
    /// the WFCD item data.
    #[serde(default)]
    pub currency_bundles: HashMap<String, CurrencyBundle>,
    /// challenge path → its name and task, for the Zariman, Cavia and Hex
    /// bounties, from ExportChallenges.
    #[serde(default)]
    pub bounty_challenges: HashMap<String, hexdesk_model::BountyChallenge>,
}
