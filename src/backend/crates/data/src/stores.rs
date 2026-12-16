//! The syndicate stores and dojo research labs with what the player owns of
//! each offer, without any I/O.

use std::collections::HashMap;

use hexdesk_catalogue::{
    Catalogue, RecipeComponent, ShopAvailability, SyndicateOffer, WfcdItem,
    UNIDENTIFIED_ITEM_PREFIX, UNIDENTIFIED_SYNDICATE_PREFIX,
};
use hexdesk_model::{Standing, SyndicateStanding};
use serde::Serialize;

use crate::holdings::{offer_status, Holdings, OfferStatus};
use crate::vendors::is_npc_store;

/// The syndicates in the order the stores show them.
pub const SYNDICATE_ORDER: &[&str] = &[
    "Steel Meridian",
    "Arbiters of Hexis",
    "Cephalon Suda",
    "The Perrin Sequence",
    "Red Veil",
    "New Loka",
    "Ostron",
    "Solaris United",
    "Entrati",
    "Necraloid",
    "The Holdfasts",
    "Kahl's Garrison",
    "Cavia",
    "The Hex",
    "Nightcap",
    "The Quills",
    "Vox Solaris",
    "Ventkids",
    "Cephalon Simaris",
    "Conclave",
    "Operational Supply",
];

/// Each dojo research lab and the names of what it offers, without the
/// " Blueprint" suffix.
pub const LABS: &[(&str, &[&str])] = &[
    (
        "Bio Lab",
        &[
            // Resources
            "Infested Catalyst",
            "Mutagen Mass",
            // Consumables
            "Squad Health Restore (Medium)",
            "Squad Health Restore (Large)",
            // Weapons / Companions
            "Acrid",
            "Bubonico",
            "Caustacyst",
            "Catabolyst",
            "Cerata",
            "Djinn",
            "Dual Ichor",
            "Dual Toxocyst",
            "Embolist",
            "Hema",
            "Mios",
            "Mutalist Quanta",
            "Paracyst",
            "Phage",
            "Pox",
            "Pupacyst",
            "Scoliac",
            "Synapse",
            "Torid",
        ],
    ),
    (
        "Chem Lab",
        &[
            // Resources
            "Detonite Injector",
            // Consumables
            "Squad Ammo Restore (Medium)",
            "Squad Ammo Restore (Large)",
            // Weapons
            "Ack & Brunt",
            "Argonak",
            "Buzlok",
            "Grinlok",
            "Grattler",
            "Ignis",
            "Ignis Wraith",
            "Javlok",
            "Jat Kittag",
            "Jat Kusar",
            "Kesheg",
            "Knux",
            "Kohmak",
            "Marelok",
            "Nukor",
            "Ogris",
            "Sydon",
            "Twin Krohkur",
        ],
    ),
    (
        "Energy Lab",
        &[
            // Resources
            "Fieldron",
            "Antiserum Injector",
            // Consumables
            "Squad Shield Restore (Medium)",
            "Squad Shield Restore (Large)",
            "Squad Energy Restore (Medium)",
            "Squad Energy Restore (Large)",
            // Weapons / Companions
            "Amprex",
            "Arca Plasmor",
            "Arca Scisco",
            "Battacor",
            "Convectrix",
            "Cycron",
            "Cyanex",
            "Dera",
            "Dual Cestra",
            "Falcor",
            "Ferrox",
            "Flux Rifle",
            "Glaxion",
            "Helios",
            "Komorex",
            "Kreska",
            "Lanka",
            "Lenz",
            "Ocucor",
            "Opticor",
            "Prova",
            "Quanta",
            "Serro",
            "Spectra",
            "Staticor",
            "Supra",
        ],
    ),
    (
        "Tenno Lab",
        &[
            // Misc / consumables
            "Air Support Charges",
            "Cipher",
            "Synthula",
            "Loc-Pin",
            "Gravimag",
            "Calcifin Stim",
            "Adrenal Stim",
            "Refract Stim",
            "Clotra Stim",
            // Segments
            "Kavat Incubator Upgrade Segment",
            "Landing Craft Foundry Segment",
            "Nutrio Incubator Upgrade Segment",
            // Weapons
            "Akstiletto",
            "Anku",
            "Attica",
            "Baza",
            "Cassowar",
            "Castanas",
            "Daikyu",
            "Dark Split-Sword",
            "Dual Raza",
            "Endura",
            "Fluctus",
            "Gazal Machete",
            "Guandao",
            "Gunsen",
            "Lacera",
            "Larkspur",
            "Masseter",
            "Nami Skyla",
            "Nikana",
            "Okina",
            "Pyrana",
            "Scourge",
            "Shaku",
            "Silva & Aegis",
            "Sybaris",
            "Talons",
            "Tenora",
            "Tonbo",
            "Veldt",
            "Velocitus",
            "Venato",
            "Venka",
            "Zakti",
            // Warframes + components
            "Banshee",
            "Banshee Chassis",
            "Banshee Neuroptics",
            "Banshee Systems",
            "Nezha",
            "Nezha Chassis",
            "Nezha Neuroptics",
            "Nezha Systems",
            "Volt",
            "Volt Chassis",
            "Volt Neuroptics",
            "Volt Systems",
            "Wukong",
            "Wukong Chassis",
            "Wukong Neuroptics",
            "Wukong Systems",
            "Zephyr",
            "Zephyr Chassis",
            "Zephyr Neuroptics",
            "Zephyr Systems",
            // Archwings + components
            "Amesha",
            "Amesha Harness",
            "Amesha Systems",
            "Amesha Wings",
            "Elytron",
            "Elytron Harness",
            "Elytron Systems",
            "Elytron Wings",
            "Itzal",
            "Itzal Harness",
            "Itzal Systems",
            "Itzal Wings",
        ],
    ),
    (
        "Orokin Lab",
        &[
            "Bleeding Dragon Key",
            "Decaying Dragon Key",
            "Extinguished Dragon Key",
            "Hobbled Dragon Key",
        ],
    ),
    (
        "Ventkids Bash Lab",
        &[
            // Yareli components (base blueprint from Waverider quest, not dojo)
            "Yareli Neuroptics",
            "Yareli Chassis",
            "Yareli Systems",
            // Ghoulsaw + components
            "Ghoulsaw",
            "Ghoulsaw Blade",
            "Ghoulsaw Chassis",
            "Ghoulsaw Engine",
            "Ghoulsaw Grip",
            // Emotes / cosmetics
            "Greedy Milk",
            "Hang Tenno",
            "Puppeteer",
            "Ostron Explorer",
            "Ostron Gatherer",
            "Ostron Relaxed",
            "Ostron Trader Woman",
            "Solaris Foreman",
            "Solaris Hazard Worker",
            "Solaris Rig Jockey",
        ],
    ),
    (
        "Dry Docks",
        &[
            // Railjack weapons (Mk I/II/III — WFCD uses lowercase roman numerals but lookup is case-insensitive)
            "Apoc Mk I",
            "Apoc Mk II",
            "Apoc Mk III",
            "Carcinnox Mk I",
            "Carcinnox Mk II",
            "Carcinnox Mk III",
            "Cryophon Mk I",
            "Cryophon Mk II",
            "Cryophon Mk III",
            "Galvarc Mk I",
            "Galvarc Mk II",
            "Galvarc Mk III",
            "Glazio Mk I",
            "Glazio Mk II",
            "Glazio Mk III",
            "Laith Mk I",
            "Laith Mk II",
            "Laith Mk III",
            "Milati Mk I",
            "Milati Mk II",
            "Milati Mk III",
            "Photor Mk I",
            "Photor Mk II",
            "Photor Mk III",
            "Pulsar Mk I",
            "Pulsar Mk II",
            "Pulsar Mk III",
            "Talyn Mk I",
            "Talyn Mk II",
            "Talyn Mk III",
            "Tycho Seeker Mk I",
            "Tycho Seeker Mk II",
            "Tycho Seeker Mk III",
            "Vort Mk I",
            "Vort Mk II",
            "Vort Mk III",
            // Railjack components
            "Engines Mk I",
            "Engines Mk II",
            "Engines Mk III",
            "Plating Mk I",
            "Plating Mk II",
            "Plating Mk III",
            "Reactor Mk I",
            "Reactor Mk II",
            "Reactor Mk III",
            "Shield Array Mk I",
            "Shield Array Mk II",
            "Shield Array Mk III",
        ],
    ),
    (
        "Dagath's Hollow",
        &[
            // Dagath warframe + components
            "Dagath",
            "Dagath Chassis",
            "Dagath Neuroptics",
            "Dagath Systems",
            // Dorrclave weapon + components (components are raw blueprints in WFCD)
            "Dorrclave",
            "Dorrclave Blade",
            "Dorrclave Hilt",
            "Dorrclave Hook",
            "Dorrclave String",
        ],
    ),
];

/// One item a store offers, with what the player owns of it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct StoreItem {
    pub unique_name: String,
    pub name: String,
    pub category: String,
    pub tier: String,
    pub ducats: Option<u32>,
    /// Quantity of the item or blueprint itself.
    pub owned: u32,
    /// For a blueprint: the unique name of what it builds, or of the item
    /// that part is built into.
    pub result_unique: Option<String>,
    /// For a blueprint: the quantity of `result_unique`.
    pub result_owned: u32,
    /// Whether the player has it.
    pub status: OfferStatus,
    /// The open-world merchant that sells it, from a tier such as
    /// "(Hok), Neutral"; `None` for other stores.
    pub merchant: Option<String>,
    /// The standing rank or, in a research lab, the category it is sold
    /// under: the tier without its merchant.
    pub rank: String,
    /// Where `rank` comes in the store's ranks, lowest first; `None` for a
    /// rank the store's list does not have.
    pub rank_order: Option<u32>,
    /// The in-game standing rank `rank` needs; `None` in a research lab and
    /// for an unknown rank.
    pub rank_number: Option<u32>,
    /// The standing one purchase costs; `None` in a research lab and when
    /// the source gives no valid price.
    pub standing: Option<u32>,
    pub credits: Option<u32>,
    /// How many one purchase gives; 1 in a research lab.
    pub quantity: u32,
    /// Whether the player's rank and standing allow buying it now; `None`
    /// when that is not known: no standing for the store, no price, or a
    /// rank the store's list does not have.
    pub can_buy: Option<bool>,
}

/// Each store's ranks, lowest first. A list that starts at "Neutral" counts
/// from standing rank 0; the main syndicates' lists start at rank 1. A
/// research lab lists its categories in the order it shows them.
const STORE_RANKS: &[(&str, &[&str])] = &[
    (
        "Steel Meridian",
        &["Brave", "Valiant", "Defender", "Protector", "General"],
    ),
    (
        "Arbiters of Hexis",
        &["Principled", "Authentic", "Lawful", "Crusader", "Maxim"],
    ),
    (
        "Cephalon Suda",
        &["Competent", "Intriguing", "Intelligent", "Wise", "Genius"],
    ),
    (
        "The Perrin Sequence",
        &[
            "Associate",
            "Senior Associate",
            "Executive",
            "Senior Executive",
            "Partner",
        ],
    ),
    (
        "Red Veil",
        &["Respected", "Honored", "Esteemed", "Revered", "Exalted"],
    ),
    (
        "New Loka",
        &["Humane", "Bountiful", "Benevolent", "Pure", "Flawless"],
    ),
    (
        "Ostron",
        &[
            "Neutral",
            "Offworlder",
            "Visitor",
            "Trusted",
            "Surah",
            "Kin",
        ],
    ),
    (
        "Solaris United",
        &[
            "Neutral",
            "Outworlder",
            "Rapscallion",
            "Doer",
            "Cove",
            "Old Mate",
        ],
    ),
    (
        "Entrati",
        &[
            "Neutral",
            "Stranger",
            "Acquaintance",
            "Associate",
            "Friend",
            "Family",
        ],
    ),
    (
        "Necraloid",
        &["Clearance Agnesis", "Clearance Modus", "Clearance Odima"],
    ),
    (
        "The Holdfasts",
        &[
            "Neutral", "Fallen", "Watcher", "Guardian", "Seraph", "Angel",
        ],
    ),
    (
        "Kahl's Garrison",
        &["Shelter", "Encampment", "Fort", "Settlement", "Home"],
    ),
    (
        "The Quills",
        &[
            "Neutral",
            "Mote",
            "Observer",
            "Adherent",
            "Instrument",
            "Architect",
        ],
    ),
    (
        "Vox Solaris",
        &[
            "Neutral",
            "Operative",
            "Agent",
            "Hand",
            "Instrument",
            "Shadow",
        ],
    ),
    (
        "Ventkids",
        &[
            "Neutral",
            "Glinty",
            "Whozit",
            "Proper Felon",
            "Primo",
            "Logical",
        ],
    ),
    (
        "Conclave",
        &["Mistral", "Whirlwind", "Tempest", "Hurricane", "Typhoon"],
    ),
    (
        "Cavia",
        &[
            "Neutral",
            "Assistant",
            "Researcher",
            "Colleague",
            "Scholar",
            "Illuminate",
        ],
    ),
    (
        "The Hex",
        &[
            "Neutral",
            "Leftovers",
            "Fresh Slice",
            "2-for-1",
            "Hot & Fresh",
            "Pizza Party",
        ],
    ),
    (
        "Nightcap",
        &[
            "Neutral",
            "Unknowing",
            "Curious",
            "Seeker",
            "Gardener",
            "Steward",
        ],
    ),
    (
        "Operational Supply",
        &["Neutral", "Collaborator", "Defender", "Champion"],
    ),
    (
        "Bio Lab",
        &[
            "Primary",
            "Secondary",
            "Melee",
            "Companions",
            "Resources",
            "Misc",
        ],
    ),
    (
        "Chem Lab",
        &["Primary", "Secondary", "Melee", "Resources", "Misc"],
    ),
    (
        "Energy Lab",
        &[
            "Primary",
            "Secondary",
            "Melee",
            "Companions",
            "Resources",
            "Misc",
        ],
    ),
    (
        "Tenno Lab",
        &[
            "Warframes",
            "Archwing",
            "Parts",
            "Primary",
            "Secondary",
            "Melee",
            "Resources",
            "Misc",
            "Blueprints",
        ],
    ),
    ("Orokin Lab", &["Misc"]),
    (
        "Ventkids Bash Lab",
        &["Warframes", "Parts", "Melee", "Blueprints", "Misc"],
    ),
    ("Dry Docks", &["Misc"]),
    (
        "Dagath's Hollow",
        &["Warframes", "Parts", "Melee", "Blueprints"],
    ),
];

/// Tiers the catalogue names wrong, per store: (store, catalogue tier, rank).
/// New Loka's Spellbound Harvest comes through as Red Veil's rank 5 name.
const TIER_ALIASES: &[(&str, &str, &str)] = &[("New Loka", "Exalted", "Flawless")];

/// An open-world tier reads "(Hok), Neutral": the merchant, then the rank.
/// Other tiers have no merchant.
fn split_tier(tier: &str) -> (Option<String>, String) {
    if let Some(rest) = tier.strip_prefix('(') {
        if let Some((merchant, rank)) = rest.split_once("),") {
            let rank = rank.trim();
            if !merchant.is_empty() {
                return (Some(merchant.to_string()), rank.to_string());
            }
        }
    }
    (None, tier.to_string())
}

/// Fills in each item's merchant and rank, with the catalogue's wrong tiers
/// corrected. `lab` stores sell by category, so their items have no standing
/// rank number.
fn with_ranks(mut stores: Vec<Store>, lab: bool) -> Vec<Store> {
    for store in &mut stores {
        let ranks = STORE_RANKS
            .iter()
            .find(|(name, _)| *name == store.name)
            .map_or(&[][..], |(_, ranks)| *ranks);
        for item in &mut store.items {
            if let Some((_, _, rank)) = TIER_ALIASES
                .iter()
                .find(|(name, tier, _)| *name == store.name && *tier == item.tier)
            {
                item.tier = (*rank).to_string();
            }
            let (merchant, rank) = split_tier(&item.tier);
            let order = ranks
                .iter()
                .position(|r| r.eq_ignore_ascii_case(&rank))
                .map(|i| i as u32);
            let from_zero = ranks.first() == Some(&"Neutral");
            item.rank_number = item.rank_number.or_else(|| {
                order
                    .filter(|_| !lab)
                    .map(|i| if from_zero { i } else { i + 1 })
            });
            if lab {
                item.rank_number = None;
            }
            item.rank_order = order.or(item.rank_number);
            item.merchant = merchant.or_else(|| store.npc.map(str::to_string));
            item.rank = order.map_or(rank, |i| ranks[i as usize].to_string());
        }
    }
    stores
}

/// A syndicate store or a dojo research lab with its items.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Store {
    pub name: String,
    pub npc: Option<&'static str>,
    pub location: Option<&'static str>,
    pub availability: ShopAvailability,
    pub items: Vec<StoreItem>,
    /// Items with [`OfferStatus::Complete`].
    pub complete: u32,
    /// Every item of the store.
    pub total: u32,
    /// Progress per open-world merchant, in the order the store lists them;
    /// empty for a store without merchants.
    pub merchants: Vec<Progress>,
    /// Progress per rank, lowest rank first and unknown ranks last. The
    /// entries without a merchant count every item of the store; an
    /// open-world store also has entries for each merchant.
    pub ranks: Vec<RankProgress>,
    /// The player's standing with the syndicate; `None` for a research lab
    /// and while no scan has read it.
    pub standing: Option<StoreStanding>,
}

/// The player's standing with the syndicate of a store.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct StoreStanding {
    /// Negative with a syndicate that opposes the player.
    pub standing: i64,
    /// Negative below neutral.
    pub rank: i32,
    /// The rank's name, such as "Kin"; `None` for a rank below neutral and
    /// for a store without a list of ranks.
    pub rank_title: Option<String>,
    /// Standing that can still be earned today; `None` for a store without
    /// a daily pool and while no scan read the pool today.
    pub daily_left: Option<i64>,
    /// When the scan that read the standing was taken, in milliseconds since
    /// the Unix epoch.
    pub read_at: Option<i64>,
}

/// Complete and total items under one merchant.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Progress {
    pub key: String,
    pub complete: u32,
    pub total: u32,
}

/// Complete and total items of one rank, for one merchant or for the whole
/// store.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RankProgress {
    /// The merchant these items come from; `None` counts every merchant.
    pub merchant: Option<String>,
    pub rank: String,
    /// The in-game standing rank it needs; `None` in a research lab and for
    /// an unknown rank.
    pub rank_number: Option<u32>,
    pub complete: u32,
    pub total: u32,
}

/// Every syndicate store: the known syndicates in [`SYNDICATE_ORDER`], then
/// any other syndicate the catalogue lists. Each store has the player's
/// standing as of `now`, in milliseconds since the Unix epoch, and each item
/// whether it can be bought now. Syndicates whose store is sold by NPCs in a
/// hub are left out: the vendors show them (see [`crate::vendor_stores`]).
pub fn syndicate_stores(
    catalogue: &Catalogue,
    holdings: &Holdings,
    standing: &Standing,
    now: i64,
) -> Vec<Store> {
    let mut stores = with_standing(
        syndicates(&catalogue.syndicate_catalog, holdings),
        holdings,
        standing,
        now,
    );
    stores.retain(|store| !is_npc_store(&store.name) && store.name != "Kahl's Garrison");
    stores
}

/// The syndicate stores [`syndicate_stores`] leaves out, as it would build
/// them.
pub(crate) fn npc_syndicate_stores(
    catalogue: &Catalogue,
    holdings: &Holdings,
    standing: &Standing,
    now: i64,
) -> Vec<Store> {
    let mut stores = with_standing(
        syndicates(&catalogue.syndicate_catalog, holdings),
        holdings,
        standing,
        now,
    );
    stores.retain(|store| is_npc_store(&store.name));
    stores
}

/// Each store's syndicate tag in the account blob, and the daily pool its
/// standing counts against. Operational Supply has no daily pool.
const STORE_TAGS: &[(&str, &str, Option<&str>)] = &[
    (
        "Steel Meridian",
        "SteelMeridianSyndicate",
        Some("DailyAffiliation"),
    ),
    (
        "Arbiters of Hexis",
        "ArbitersSyndicate",
        Some("DailyAffiliation"),
    ),
    (
        "Cephalon Suda",
        "CephalonSudaSyndicate",
        Some("DailyAffiliation"),
    ),
    (
        "The Perrin Sequence",
        "PerrinSyndicate",
        Some("DailyAffiliation"),
    ),
    ("Red Veil", "RedVeilSyndicate", Some("DailyAffiliation")),
    ("New Loka", "NewLokaSyndicate", Some("DailyAffiliation")),
    ("Ostron", "CetusSyndicate", Some("DailyAffiliationCetus")),
    (
        "Solaris United",
        "SolarisSyndicate",
        Some("DailyAffiliationSolaris"),
    ),
    (
        "Entrati",
        "EntratiSyndicate",
        Some("DailyAffiliationEntrati"),
    ),
    (
        "Necraloid",
        "NecraloidSyndicate",
        Some("DailyAffiliationNecraloid"),
    ),
    (
        "The Holdfasts",
        "ZarimanSyndicate",
        Some("DailyAffiliationZariman"),
    ),
    (
        "Kahl's Garrison",
        "KahlSyndicate",
        Some("DailyAffiliationKahl"),
    ),
    (
        "Cavia",
        "EntratiLabSyndicate",
        Some("DailyAffiliationCavia"),
    ),
    (
        "The Quills",
        "QuillsSyndicate",
        Some("DailyAffiliationQuills"),
    ),
    ("Vox Solaris", "VoxSyndicate", Some("DailyAffiliationVox")),
    (
        "Ventkids",
        "VentKidsSyndicate",
        Some("DailyAffiliationVentkids"),
    ),
    (
        "Cephalon Simaris",
        "LibrarySyndicate",
        Some("DailyAffiliationLibrary"),
    ),
    ("Conclave", "ConclaveSyndicate", Some("DailyAffiliationPvp")),
    ("The Hex", "HexSyndicate", Some("DailyAffiliationHex")),
    ("Nightcap", "NightcapJournalSyndicate", None),
    ("Operational Supply", "EventSyndicate", None),
];

/// The store whose standing an account blob keeps under `tag`; `None` for a
/// tag no store uses, such as Nightwave's.
pub fn store_for_tag(tag: &str) -> Option<&'static str> {
    STORE_TAGS
        .iter()
        .find(|(_, t, _)| *t == tag)
        .map(|(store, ..)| *store)
}

/// Daily pools reset at 00:00 UTC.
const DAY_MS: i64 = 86_400_000;

/// Fills in each store's standing and each item's `can_buy`.
fn with_standing(
    mut stores: Vec<Store>,
    holdings: &Holdings,
    standing: &Standing,
    now: i64,
) -> Vec<Store> {
    for store in &mut stores {
        store.standing = standing_for(&store.name, standing, now);
        for item in &mut store.items {
            if matches!(
                store.availability,
                ShopAvailability::EventOnly | ShopAvailability::Unavailable
            ) {
                continue;
            }
            item.can_buy = store
                .standing
                .as_ref()
                .and_then(|own| can_buy(item, own.standing, own.rank));
            if item.credits.is_some() && item.can_buy != Some(false) {
                let credits = (!holdings.quantities.is_empty())
                    .then(|| holdings.quantity("/_currency/Credits"));
                let can_pay = credits
                    .zip(item.credits)
                    .map(|(held, price)| held >= i64::from(price));
                item.can_buy = match (item.can_buy, can_pay) {
                    (_, Some(false)) => Some(false),
                    (Some(true), Some(true)) => Some(true),
                    _ => None,
                };
            }
        }
    }
    stores
}

pub(crate) fn standing_for(store: &str, standing: &Standing, now: i64) -> Option<StoreStanding> {
    let (_, tag, pool) = STORE_TAGS.iter().find(|(name, ..)| *name == store)?;
    let own = standing.syndicates.get(*tag).copied().or_else(|| {
        standing.read_at.map(|_| SyndicateStanding {
            standing: 0,
            rank: 0,
        })
    })?;
    let daily_left = pool
        .filter(|_| {
            standing
                .daily_read_at
                .is_some_and(|at| at.div_euclid(DAY_MS) == now.div_euclid(DAY_MS))
        })
        .and_then(|pool| standing.daily_left.get(pool).copied());
    Some(StoreStanding {
        standing: own.standing,
        rank: own.rank,
        rank_title: rank_title(store, own.rank),
        daily_left,
        read_at: standing.read_at,
    })
}

/// The player's rank and standing in the Nightwave season with the tag
/// `season`, such as `RadioLegionIntermission16Syndicate`, as the scans last
/// read it. A scan that read the standing without the season means rank 0;
/// without such a scan it is `None`. Nightwave has no daily pool and no rank
/// names.
pub fn nightwave_standing(standing: &Standing, season: &str) -> Option<StoreStanding> {
    let own = standing.syndicates.get(season).copied().or_else(|| {
        standing.read_at.map(|_| SyndicateStanding {
            standing: 0,
            rank: 0,
        })
    })?;
    Some(StoreStanding {
        standing: own.standing,
        rank: own.rank,
        rank_title: None,
        daily_left: None,
        read_at: standing.read_at,
    })
}

/// The name of standing rank `rank` in a store. Rank 0 is "Neutral" in
/// every store with ranks.
pub(crate) fn rank_title(store: &str, rank: i32) -> Option<String> {
    let (_, ranks) = STORE_RANKS.iter().find(|(name, _)| *name == store)?;
    let index = if ranks.first() == Some(&"Neutral") {
        rank
    } else if rank == 0 {
        return Some("Neutral".to_string());
    } else {
        rank - 1
    };
    usize::try_from(index)
        .ok()
        .and_then(|i| ranks.get(i))
        .map(|title| (*title).to_string())
}

/// Whether a player with `standing` at `rank` can buy `item` now. An item
/// without a rank, such as at Cephalon Simaris, needs only the standing.
fn can_buy(item: &StoreItem, standing: i64, rank: i32) -> Option<bool> {
    let price = i64::from(item.standing.or_else(|| item.credits.map(|_| 0))?);
    let rank_ok = if item.rank.is_empty() && item.rank_number.is_none() {
        true
    } else {
        rank >= i32::try_from(item.rank_number?).ok()?
    };
    Some(rank_ok && standing >= price)
}

/// Every dojo research lab in [`LABS`]. Each listed name is looked up in the
/// catalogue: with a "<name> Blueprint" entry the blueprint is tracked and the
/// built item is its result, otherwise the built item itself. Names the
/// catalogue does not have are left out.
pub fn research_lab_stores(catalogue: &Catalogue, holdings: &Holdings) -> Vec<Store> {
    labs(&catalogue.items, &catalogue.recipes, holdings)
}

/// NPC and location for the standing shops. The export only identifies the faction.
fn syndicate_shop(name: &str) -> (Option<&'static str>, Option<&'static str>, ShopAvailability) {
    use ShopAvailability::{EventOnly, Permanent, Unknown};
    match name {
        "Steel Meridian"
        | "Arbiters of Hexis"
        | "Cephalon Suda"
        | "The Perrin Sequence"
        | "Red Veil"
        | "New Loka" => (None, Some("Relays · syndicate enclave"), Permanent),
        "The Quills" => (
            Some("Quill Onkko"),
            Some("Cetus, Earth · Quills’ cave"),
            Permanent,
        ),
        "Vox Solaris" => (
            Some("Little Duck"),
            Some("Fortuna, Venus · back room"),
            Permanent,
        ),
        "Ventkids" => (
            Some("Roky"),
            Some("Fortuna, Venus · Ventkids’ hideout"),
            Permanent,
        ),
        "Cavia" => (Some("Bird 3"), Some("Sanctum Anatomica, Deimos"), Permanent),
        "The Hex" => (None, Some("Höllvania Central Mall"), Permanent),
        "Cephalon Simaris" => (
            Some("Cephalon Simaris"),
            Some("Relays · Sanctuary"),
            Permanent,
        ),
        "Conclave" => (Some("Teshin"), Some("Relays · Conclave enclave"), Permanent),
        "Operational Supply" => (
            Some("Nakak"),
            Some("Cetus, Earth · Operation: Plague Star"),
            EventOnly,
        ),
        _ => (None, None, Unknown),
    }
}

fn syndicates(catalog: &HashMap<String, Vec<SyndicateOffer>>, holdings: &Holdings) -> Vec<Store> {
    let store = |name: &str, offers: &[SyndicateOffer]| {
        let (npc, location, availability) = syndicate_shop(name);
        Store {
            name: name.to_string(),
            npc,
            location,
            availability,
            items: offers
                .iter()
                .filter(|offer| !offer.name.starts_with(UNIDENTIFIED_ITEM_PREFIX))
                .map(|offer| StoreItem {
                    unique_name: offer.unique_name.clone(),
                    name: offer.name.clone(),
                    category: offer.category.clone(),
                    tier: offer.tier.clone(),
                    ducats: offer.ducats,
                    owned: count(holdings, &offer.unique_name),
                    result_unique: offer.result_unique.clone(),
                    result_owned: offer
                        .result_unique
                        .as_deref()
                        .map_or(0, |result| count(holdings, result)),
                    status: OfferStatus::None,
                    merchant: None,
                    rank: String::new(),
                    rank_order: None,
                    rank_number: offer.rank_number,
                    standing: offer.standing,
                    credits: offer.credits,
                    quantity: offer.quantity,
                    can_buy: None,
                })
                .collect(),
            complete: 0,
            total: 0,
            merchants: Vec::new(),
            ranks: Vec::new(),
            standing: None,
        }
    };
    let mut stores: Vec<Store> = SYNDICATE_ORDER
        .iter()
        .filter_map(|&name| catalog.get(name).map(|offers| store(name, offers)))
        .collect();
    for (name, offers) in catalog {
        if !SYNDICATE_ORDER.contains(&name.as_str()) {
            stores.push(store(name, offers));
        }
    }
    stores.retain(|store| {
        !store.name.starts_with(UNIDENTIFIED_SYNDICATE_PREFIX) && !store.items.is_empty()
    });
    with_status(with_ranks(stores, false), holdings)
}

fn labs(
    items: &[WfcdItem],
    recipes: &HashMap<String, Vec<RecipeComponent>>,
    holdings: &Holdings,
) -> Vec<Store> {
    // Each recipe ingredient and the item it is built into.
    let parent_of: HashMap<&str, &str> = recipes
        .iter()
        .flat_map(|(parent, components)| {
            components
                .iter()
                .map(move |component| (component.unique_name.as_str(), parent.as_str()))
        })
        .collect();
    let by_name: HashMap<String, &WfcdItem> = items
        .iter()
        .map(|item| (item.name.to_lowercase(), item))
        .collect();

    let stores = LABS
        .iter()
        .map(|(lab, names)| {
            let mut lab_items: Vec<StoreItem> = names
                .iter()
                .filter_map(|&name| lab_item(name, &by_name, holdings))
                .collect();
            link_consumed_parts(&mut lab_items, &parent_of, holdings);
            lab_items.sort_by(|a, b| a.tier.cmp(&b.tier).then(a.name.cmp(&b.name)));
            Store {
                name: lab.to_string(),
                npc: None,
                location: None,
                availability: ShopAvailability::Permanent,
                items: lab_items,
                complete: 0,
                total: 0,
                merchants: Vec::new(),
                ranks: Vec::new(),
                standing: None,
            }
        })
        .collect();
    with_status(with_ranks(stores, true), holdings)
}

/// The lab entry for `name`: its blueprint paired with the built item when
/// the catalogue has a blueprint, otherwise the built item alone.
fn lab_item(
    name: &str,
    by_name: &HashMap<String, &WfcdItem>,
    holdings: &Holdings,
) -> Option<StoreItem> {
    let built = by_name.get(&name.to_lowercase()).copied();
    let blueprint = by_name
        .get(&format!("{} blueprint", name.to_lowercase()))
        .copied();
    let (tracked, result) = match (blueprint, built) {
        (Some(blueprint), built) => (blueprint, built),
        (None, Some(built)) => (built, None),
        (None, None) => return None,
    };
    // A blueprint takes the category and image of what it builds.
    let shown = result.unwrap_or(tracked);
    Some(StoreItem {
        unique_name: tracked.unique_name.clone(),
        name: name.to_string(),
        category: shown.category.clone(),
        tier: shown.category.clone(),
        ducats: None,
        owned: count(holdings, &tracked.unique_name),
        result_unique: result.map(|item| item.unique_name.clone()),
        result_owned: result.map_or(0, |item| count(holdings, &item.unique_name)),
        status: OfferStatus::None,
        merchant: None,
        rank: String::new(),
        rank_order: None,
        rank_number: None,
        standing: None,
        credits: None,
        quantity: 1,
        can_buy: None,
    })
}

/// Parts are used up when their item is built, so an owned item would show
/// its parts as missing. Points each part at the item it is built into: by
/// recipe where the catalogue has one, otherwise by name prefix within the
/// lab ("Dorrclave Blade" belongs to "Dorrclave"). The result is set even
/// while its count is 0, so the frontend's live inventory decides once a
/// scan has run.
fn link_consumed_parts(
    items: &mut [StoreItem],
    parent_of: &HashMap<&str, &str>,
    holdings: &Holdings,
) {
    let result_by_name: HashMap<String, String> = items
        .iter()
        .filter_map(|item| {
            item.result_unique
                .as_ref()
                .map(|result| (item.name.clone(), result.clone()))
        })
        .collect();

    for item in items.iter_mut().filter(|item| item.result_owned == 0) {
        let point_at = |item: &mut StoreItem, parent: &str| {
            item.result_unique = Some(parent.to_string());
            let owned = count(holdings, parent);
            if owned > 0 {
                item.result_owned = owned;
            }
        };
        match item.result_unique.clone() {
            // Only warframe and archwing parts: a weapon that is an
            // ingredient of another weapon (Kohmak in Twin Kohmak) is not
            // used up.
            Some(built) if item.tier == "Parts" => {
                if let Some(parent) = parent_of.get(built.as_str()) {
                    point_at(item, parent);
                }
            }
            Some(_) => {}
            None => {
                if let Some(parent) = parent_of.get(item.unique_name.as_str()) {
                    point_at(item, parent);
                } else if let Some(result) = result_by_name.iter().find_map(|(owner, result)| {
                    item.name
                        .strip_prefix(owner.as_str())
                        .is_some_and(|rest| rest.starts_with(' '))
                        .then_some(result)
                }) {
                    // The count stays 0: the status reads the result's own count.
                    item.result_unique = Some(result.clone());
                }
            }
        }
    }
}

/// The owned count of `unique_name`, as the stores show it.
fn count(holdings: &Holdings, unique_name: &str) -> u32 {
    holdings.quantity(unique_name) as u32
}

/// The stores with each item's status from what the player owns.
/// Fills in each item's status and each store's progress.
fn with_status(mut stores: Vec<Store>, holdings: &Holdings) -> Vec<Store> {
    for store in &mut stores {
        for item in &mut store.items {
            item.status = offer_status(
                holdings,
                &item.unique_name,
                item.result_unique.as_deref(),
                i64::from(item.result_owned),
            );
        }
        store.complete = store
            .items
            .iter()
            .filter(|item| item.status == OfferStatus::Complete)
            .count() as u32;
        store.total = store.items.len() as u32;
        store.merchants = merchant_progress(&store.items);
        store.ranks = std::iter::once(None)
            .chain(store.merchants.iter().map(|m| Some(m.key.as_str())))
            .flat_map(|merchant| rank_progress(&store.items, merchant))
            .collect();
    }
    stores
}

/// Groups items by `key` in first-seen order: the first item of each group
/// with its complete and total count.
fn tally<'a>(
    items: impl Iterator<Item = &'a StoreItem>,
    key: impl Fn(&'a StoreItem) -> &'a str,
) -> Vec<(&'a StoreItem, u32, u32)> {
    let mut groups: Vec<(&str, &StoreItem, u32, u32)> = Vec::new();
    for item in items {
        let k = key(item);
        let done = u32::from(item.status == OfferStatus::Complete);
        match groups.iter_mut().find(|(g, ..)| *g == k) {
            Some((_, _, complete, total)) => {
                *complete += done;
                *total += 1;
            }
            None => groups.push((k, item, done, 1)),
        }
    }
    groups
        .into_iter()
        .map(|(_, first, complete, total)| (first, complete, total))
        .collect()
}

fn merchant_progress(items: &[StoreItem]) -> Vec<Progress> {
    tally(items.iter().filter(|i| i.merchant.is_some()), |i| {
        i.merchant.as_deref().unwrap_or_default()
    })
    .into_iter()
    .map(|(first, complete, total)| Progress {
        key: first.merchant.clone().unwrap_or_default(),
        complete,
        total,
    })
    .collect()
}

/// The ranks of one merchant's items, or of every item for `None`.
fn rank_progress(items: &[StoreItem], merchant: Option<&str>) -> Vec<RankProgress> {
    let mut ranks = tally(
        items
            .iter()
            .filter(|i| merchant.is_none() || i.merchant.as_deref() == merchant),
        |i| i.rank.as_str(),
    );
    // Stable, so ranks the store's list does not have keep the order they
    // were first seen in.
    ranks.sort_by_key(|(first, ..)| first.rank_order.unwrap_or(u32::MAX));
    ranks
        .into_iter()
        .map(|(first, complete, total)| RankProgress {
            merchant: merchant.map(str::to_string),
            rank: first.rank.clone(),
            rank_number: first.rank_number,
            complete,
            total,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(name: &str, unique_name: &str, category: &str) -> WfcdItem {
        WfcdItem {
            name: name.to_string(),
            unique_name: unique_name.to_string(),
            category: category.to_string(),
            item_type: String::new(),
            product_category: String::new(),
            image_name: None,
            vaulted: None,
            ducats: None,
            mastery_req: None,
            omega_attenuation: None,
            fusion_limit: None,
            max_level_cap: None,
            tradable: None,
            masterable: None,
        }
    }

    fn component(unique_name: &str) -> RecipeComponent {
        RecipeComponent {
            unique_name: unique_name.to_string(),
            name: String::new(),
            count: 1,
            result_count: 1,
            components: Vec::new(),
        }
    }

    fn holdings(counts: &[(&str, i64)]) -> Holdings {
        Holdings {
            quantities: counts
                .iter()
                .map(|(path, n)| (path.to_string(), *n))
                .collect(),
            ..Holdings::default()
        }
    }

    fn lab<'a>(stores: &'a [Store], name: &str) -> &'a Store {
        stores.iter().find(|store| store.name == name).unwrap()
    }

    fn entry<'a>(store: &'a Store, name: &str) -> &'a StoreItem {
        store.items.iter().find(|item| item.name == name).unwrap()
    }

    #[test]
    fn unidentified_standing_offers_and_empty_stores_do_not_count_toward_progress() {
        let known = priced("/Lotus/Named", "Brave", Some(100));
        let mut unknown = priced("/Lotus/Unidentified", "Brave", Some(250));
        unknown.name = format!("{UNIDENTIFIED_ITEM_PREFIX}{}", unknown.unique_name);
        let catalog = HashMap::from([
            (
                "Steel Meridian".into(),
                vec![known.clone(), unknown.clone()],
            ),
            ("Cephalon Suda".into(), vec![unknown]),
            (
                format!("{UNIDENTIFIED_SYNDICATE_PREFIX}NewSyndicate"),
                vec![known],
            ),
        ]);

        let stores = syndicates(&catalog, &Holdings::default());
        assert_eq!(stores.len(), 1);
        assert_eq!(stores[0].name, "Steel Meridian");
        assert_eq!(stores[0].total, 1);
        assert_eq!(stores[0].items[0].unique_name, "/Lotus/Named");
        assert_eq!(stores[0].ranks[0].total, 1);
    }

    #[test]
    fn known_syndicates_come_first_in_their_order() {
        let offer = |unique_name: &str| SyndicateOffer {
            unique_name: unique_name.to_string(),
            name: unique_name.to_string(),
            category: "Mods".to_string(),
            image_name: None,
            tier: "Rank 1".to_string(),
            ducats: None,
            result_unique: None,
            standing: None,
            credits: None,
            rank_number: None,
            quantity: 1,
        };
        let catalog = HashMap::from([
            ("A New Syndicate".to_string(), vec![offer("/New")]),
            ("Red Veil".to_string(), vec![offer("/Veil")]),
            ("Steel Meridian".to_string(), vec![offer("/Steel")]),
        ]);

        let stores = syndicates(&catalog, &holdings(&[("/Veil", 2)]));

        let names: Vec<&str> = stores.iter().map(|store| store.name.as_str()).collect();
        assert_eq!(names, ["Steel Meridian", "Red Veil", "A New Syndicate"]);
        let veil = &stores[1].items[0];
        assert_eq!(veil.owned, 2);
        assert_eq!(veil.status, OfferStatus::Complete);
        assert_eq!((stores[1].complete, stores[1].total), (1, 1));
        assert_eq!((stores[0].complete, stores[0].total), (0, 1));
    }

    #[test]
    fn a_lab_tracks_the_blueprint_with_the_built_item_as_its_result() {
        let items = [
            item("Dera Blueprint", "/Dera/Blueprint", "Misc"),
            item("Dera", "/Dera", "Primary"),
        ];

        let stores = labs(
            &items,
            &HashMap::new(),
            &holdings(&[("/Dera/Blueprint", 1)]),
        );

        let dera = entry(lab(&stores, "Energy Lab"), "Dera");
        assert_eq!(dera.unique_name, "/Dera/Blueprint");
        assert_eq!(dera.category, "Primary");
        assert_eq!(dera.result_unique.as_deref(), Some("/Dera"));
        assert_eq!(dera.status, OfferStatus::Blueprint);
    }

    #[test]
    fn a_built_warframe_completes_its_used_up_parts() {
        let items = [
            item("Volt Chassis Blueprint", "/Volt/ChassisBlueprint", "Misc"),
            item("Volt Chassis", "/Volt/Chassis", "Parts"),
        ];
        let recipes = HashMap::from([("/Volt".to_string(), vec![component("/Volt/Chassis")])]);

        let stores = labs(&items, &recipes, &holdings(&[("/Volt", 1)]));

        let chassis = entry(lab(&stores, "Tenno Lab"), "Volt Chassis");
        assert_eq!(chassis.result_unique.as_deref(), Some("/Volt"));
        assert_eq!(chassis.result_owned, 1);
        assert_eq!(chassis.status, OfferStatus::Complete);
    }

    #[test]
    fn a_weapon_built_into_another_weapon_is_not_used_up() {
        let items = [
            item("Kohmak Blueprint", "/Kohmak/Blueprint", "Misc"),
            item("Kohmak", "/Kohmak", "Secondary"),
        ];
        let recipes = HashMap::from([("/TwinKohmak".to_string(), vec![component("/Kohmak")])]);

        let stores = labs(&items, &recipes, &holdings(&[("/TwinKohmak", 1)]));

        let kohmak = entry(lab(&stores, "Chem Lab"), "Kohmak");
        assert_eq!(kohmak.result_unique.as_deref(), Some("/Kohmak"));
        assert_eq!(kohmak.status, OfferStatus::None);
    }

    #[test]
    fn a_part_without_a_recipe_belongs_to_the_item_its_name_starts_with() {
        let items = [
            item("Dorrclave Blueprint", "/Dorrclave/Blueprint", "Misc"),
            item("Dorrclave", "/Dorrclave", "Melee"),
            item("Dorrclave Blade", "/Dorrclave/Blade", "Misc"),
        ];

        let stores = labs(&items, &HashMap::new(), &holdings(&[]));

        let blade = entry(lab(&stores, "Dagath's Hollow"), "Dorrclave Blade");
        assert_eq!(blade.result_unique.as_deref(), Some("/Dorrclave"));
        assert_eq!(blade.result_owned, 0);
    }

    #[test]
    fn names_missing_from_the_catalogue_are_left_out() {
        let stores = labs(&[], &HashMap::new(), &holdings(&[]));

        assert_eq!(stores.len(), LABS.len());
        assert!(stores.iter().all(|store| store.items.is_empty()));
    }

    fn ranked(store: &str, tiers: &[&str], lab: bool) -> Vec<StoreItem> {
        let offer = |tier: &&str| SyndicateOffer {
            unique_name: format!("/{tier}"),
            name: (*tier).to_string(),
            category: "Mods".to_string(),
            image_name: None,
            tier: (*tier).to_string(),
            ducats: None,
            result_unique: None,
            standing: None,
            credits: None,
            rank_number: None,
            quantity: 1,
        };
        let catalog = HashMap::from([(store.to_string(), tiers.iter().map(offer).collect())]);
        let stores = syndicates(&catalog, &Holdings::default());
        let mut stores = with_ranks(stores, lab);
        stores.remove(0).items
    }

    #[test]
    fn open_world_tiers_split_into_merchant_and_rank() {
        let items = ranked(
            "Ostron",
            &["(Old Man Suumbaat), Offworlder", "Neutral"],
            false,
        );
        assert_eq!(items[0].merchant.as_deref(), Some("Old Man Suumbaat"));
        assert_eq!(items[0].rank, "Offworlder");
        assert_eq!(items[1].merchant, None);
        assert_eq!(items[1].rank, "Neutral");
    }

    #[test]
    fn rank_numbers_count_from_neutral_or_from_one() {
        let ostron = ranked("Ostron", &["Neutral", "Kin"], false);
        assert_eq!(ostron[0].rank_number, Some(0));
        assert_eq!(ostron[1].rank_number, Some(5));
        let meridian = ranked("Steel Meridian", &["Brave", "General", "Mystery"], false);
        assert_eq!(meridian[0].rank_number, Some(1));
        assert_eq!(meridian[1].rank_number, Some(5));
        assert_eq!(meridian[2].rank_number, None, "unknown rank");
        assert_eq!(meridian[2].rank_order, None);
        assert_eq!(meridian[1].rank_order, Some(4));
    }

    #[test]
    fn a_lab_orders_its_categories_without_rank_numbers() {
        let lab = ranked("Tenno Lab", &["Warframes", "Melee"], true);
        assert_eq!(lab[0].rank_order, Some(0));
        assert_eq!(lab[1].rank_order, Some(5));
        assert_eq!(lab[0].rank_number, None);
    }

    #[test]
    fn a_wrong_catalogue_tier_is_corrected() {
        let loka = ranked("New Loka", &["Exalted"], false);
        assert_eq!(loka[0].tier, "Flawless");
        assert_eq!(loka[0].rank, "Flawless");
        assert_eq!(loka[0].rank_number, Some(5));
        let veil = ranked("Red Veil", &["Exalted"], false);
        assert_eq!(veil[0].rank, "Exalted", "only New Loka's tier is wrong");
    }

    #[test]
    fn progress_counts_every_item_of_a_merchant_and_a_rank() {
        let offer = |unique_name: &str, tier: &str| SyndicateOffer {
            unique_name: unique_name.to_string(),
            name: unique_name.to_string(),
            category: "Mods".to_string(),
            image_name: None,
            tier: tier.to_string(),
            ducats: None,
            result_unique: None,
            standing: None,
            credits: None,
            rank_number: None,
            quantity: 1,
        };
        let catalog = HashMap::from([(
            "Ostron".to_string(),
            vec![
                offer("/HokTrusted", "(Hok), Trusted"),
                offer("/HaiLukNeutral", "(Fisher Hai-Luk), Neutral"),
                offer("/HokNeutral", "(Hok), Neutral"),
                offer("/HokNeutral2", "(Hok), Neutral"),
            ],
        )]);

        let stores = syndicates(
            &catalog,
            &holdings(&[("/HokNeutral", 1), ("/HaiLukNeutral", 1)]),
        );
        let ostron = &stores[0];

        let merchants: Vec<_> = ostron
            .merchants
            .iter()
            .map(|m| (m.key.as_str(), m.complete, m.total))
            .collect();
        assert_eq!(merchants, [("Hok", 1, 3), ("Fisher Hai-Luk", 1, 1)]);
        let ranks: Vec<_> = ostron
            .ranks
            .iter()
            .map(|r| {
                (
                    r.merchant.as_deref(),
                    r.rank.as_str(),
                    r.rank_number,
                    r.complete,
                    r.total,
                )
            })
            .collect();
        assert_eq!(
            ranks,
            [
                (None, "Neutral", Some(0), 2, 3),
                (None, "Trusted", Some(3), 0, 1),
                (Some("Hok"), "Neutral", Some(0), 1, 2),
                (Some("Hok"), "Trusted", Some(3), 0, 1),
                (Some("Fisher Hai-Luk"), "Neutral", Some(0), 1, 1),
            ]
        );
    }

    #[test]
    fn a_store_without_merchants_counts_its_ranks_once() {
        let stores = labs(
            &[
                item("Dera Blueprint", "/Dera/Blueprint", "Misc"),
                item("Dera", "/Dera", "Primary"),
            ],
            &HashMap::new(),
            &holdings(&[("/Dera", 1)]),
        );
        let energy = lab(&stores, "Energy Lab");

        assert!(energy.merchants.is_empty());
        assert_eq!(
            energy.ranks,
            [RankProgress {
                merchant: None,
                rank: "Primary".to_string(),
                rank_number: None,
                complete: 1,
                total: 1,
            }]
        );
    }

    fn priced(unique_name: &str, tier: &str, standing: Option<u32>) -> SyndicateOffer {
        SyndicateOffer {
            unique_name: unique_name.to_string(),
            name: unique_name.to_string(),
            category: "Mods".to_string(),
            image_name: None,
            tier: tier.to_string(),
            ducats: None,
            result_unique: None,
            standing,
            credits: None,
            rank_number: None,
            quantity: 1,
        }
    }

    /// Standing read at `read_at` with the given syndicates and daily pools.
    fn player_standing(
        syndicates: &[(&str, i64, i32)],
        daily: &[(&str, i64)],
        read_at: i64,
    ) -> Standing {
        Standing {
            syndicates: syndicates
                .iter()
                .map(|&(tag, standing, rank)| {
                    let own = hexdesk_model::SyndicateStanding { standing, rank };
                    (tag.to_string(), own)
                })
                .collect(),
            read_at: Some(read_at),
            daily_left: daily
                .iter()
                .map(|&(pool, left)| (pool.to_string(), left))
                .collect(),
            daily_read_at: Some(read_at),
        }
    }

    /// Noon UTC on some day, in milliseconds since the Unix epoch.
    const NOON: i64 = 20_000 * DAY_MS + DAY_MS / 2;

    fn stores_with(standing: &Standing, now: i64) -> Vec<Store> {
        let catalog = HashMap::from([
            (
                "Ostron".to_string(),
                vec![
                    priced("/Trusted", "(Hok), Trusted", Some(10_000)),
                    priced("/Kin", "(Hok), Kin", Some(30_000)),
                    priced("/Pricey", "(Hok), Visitor", Some(20_000)),
                    priced("/Free", "(Hok), Neutral", None),
                    priced("/Odd", "(Hok), Mystery", Some(1)),
                ],
            ),
            (
                "Red Veil".to_string(),
                vec![priced("/Veil", "Revered", Some(5_000))],
            ),
            (
                "Cephalon Simaris".to_string(),
                vec![priced("/Scan", "", Some(50_000))],
            ),
            (
                "Steel Meridian".to_string(),
                vec![priced("/Steel", "Brave", Some(1_000))],
            ),
            (
                "Operational Supply".to_string(),
                vec![priced("/Event", "Neutral", Some(100))],
            ),
        ]);
        with_standing(
            syndicates(&catalog, &Holdings::default()),
            &Holdings::default(),
            standing,
            now,
        )
    }

    fn sample_standing(read_at: i64) -> Standing {
        player_standing(
            &[
                ("CetusSyndicate", 12_000, 3),
                ("RedVeilSyndicate", -100, -1),
                ("LibrarySyndicate", 60_000, 0),
                ("EventSyndicate", 500, 0),
                ("RadioLegionSyndicate", 90_000, 30),
            ],
            &[
                ("DailyAffiliationCetus", 8_000),
                ("DailyAffiliation", 20_000),
            ],
            read_at,
        )
    }

    #[test]
    fn each_item_says_whether_rank_and_standing_allow_buying_it() {
        let stores = stores_with(&sample_standing(NOON), NOON);
        let ostron = lab(&stores, "Ostron");
        assert_eq!(entry(ostron, "/Trusted").can_buy, Some(true));
        // The rank is too low.
        assert_eq!(entry(ostron, "/Kin").can_buy, Some(false));
        // The rank is high enough, the standing is not.
        assert_eq!(entry(ostron, "/Pricey").can_buy, Some(false));
        // No price, or a rank the store's list does not have.
        assert_eq!(entry(ostron, "/Free").can_buy, None);
        assert_eq!(entry(ostron, "/Odd").can_buy, None);
        // Below neutral with negative standing.
        assert_eq!(
            entry(lab(&stores, "Red Veil"), "/Veil").can_buy,
            Some(false)
        );
        // Cephalon Simaris has no ranks; only the standing counts.
        assert_eq!(
            entry(lab(&stores, "Cephalon Simaris"), "/Scan").can_buy,
            Some(true)
        );
    }

    #[test]
    fn a_store_the_scan_does_not_list_is_neutral() {
        let stores = stores_with(&sample_standing(NOON), NOON);
        let steel = lab(&stores, "Steel Meridian");
        let own = steel.standing.clone().unwrap();
        assert_eq!((own.standing, own.rank), (0, 0));
        assert_eq!(own.rank_title, Some("Neutral".to_string()));
        assert_eq!(entry(steel, "/Steel").can_buy, Some(false));
    }

    #[test]
    fn without_a_scan_the_stores_say_nothing_about_standing() {
        let stores = stores_with(&Standing::default(), NOON);
        assert!(stores.iter().all(|store| store.standing.is_none()));
        assert!(stores
            .iter()
            .flat_map(|store| &store.items)
            .all(|item| item.can_buy.is_none()));
    }

    #[test]
    fn each_store_has_the_players_rank_and_standing() {
        let stores = stores_with(&sample_standing(NOON), NOON);
        assert_eq!(
            lab(&stores, "Ostron").standing,
            Some(StoreStanding {
                standing: 12_000,
                rank: 3,
                rank_title: Some("Trusted".to_string()),
                daily_left: Some(8_000),
                read_at: Some(NOON),
            })
        );
        let veil = lab(&stores, "Red Veil").standing.clone().unwrap();
        assert_eq!(
            (veil.standing, veil.rank, veil.rank_title),
            (-100, -1, None)
        );
        assert_eq!(veil.daily_left, Some(20_000));
        let simaris = lab(&stores, "Cephalon Simaris").standing.clone().unwrap();
        assert_eq!(simaris.rank_title, None);
        let event = lab(&stores, "Operational Supply").standing.clone().unwrap();
        assert_eq!(event.rank_title, Some("Neutral".to_string()));
        assert_eq!(event.daily_left, None);
    }

    #[test]
    fn rank_titles_follow_each_stores_list() {
        assert_eq!(rank_title("Red Veil", 0), Some("Neutral".to_string()));
        assert_eq!(rank_title("Red Veil", 1), Some("Respected".to_string()));
        assert_eq!(rank_title("Red Veil", 5), Some("Exalted".to_string()));
        assert_eq!(rank_title("Red Veil", 6), None);
        assert_eq!(rank_title("Red Veil", -2), None);
        assert_eq!(rank_title("Ostron", 0), Some("Neutral".to_string()));
        assert_eq!(rank_title("Ostron", 5), Some("Kin".to_string()));
        assert_eq!(rank_title("Cephalon Simaris", 0), None);
    }

    #[test]
    fn a_daily_pool_read_before_the_reset_is_not_shown() {
        let yesterday = NOON - DAY_MS;
        let stores = stores_with(&sample_standing(yesterday), NOON);
        let ostron = lab(&stores, "Ostron").standing.clone().unwrap();
        assert_eq!(ostron.daily_left, None);
        assert_eq!(ostron.standing, 12_000);

        // Read one minute before midnight UTC, looked at one minute after.
        let midnight = 20_001 * DAY_MS;
        let stores = stores_with(&sample_standing(midnight - 60_000), midnight + 60_000);
        assert_eq!(
            lab(&stores, "Ostron").standing.clone().unwrap().daily_left,
            None
        );
    }

    #[test]
    fn tags_map_to_their_store() {
        assert_eq!(store_for_tag("CetusSyndicate"), Some("Ostron"));
        assert_eq!(store_for_tag("LibrarySyndicate"), Some("Cephalon Simaris"));
        assert_eq!(store_for_tag("RadioLegionSyndicate"), None);
        // Every store with standing is in the store order.
        assert!(STORE_TAGS
            .iter()
            .all(|(store, ..)| SYNDICATE_ORDER.contains(store)));
    }

    #[test]
    fn nightwave_standing_is_that_of_the_season() {
        const SEASON: &str = "RadioLegionIntermission16Syndicate";
        let read = |syndicates: &[(&str, i64, i32)]| Standing {
            syndicates: syndicates
                .iter()
                .map(|&(tag, standing, rank)| {
                    (tag.to_string(), SyndicateStanding { standing, rank })
                })
                .collect(),
            read_at: Some(1_000),
            ..Standing::default()
        };
        let own = nightwave_standing(
            &read(&[
                ("RadioLegionIntermission15Syndicate", 90_000, 30),
                (SEASON, 4_500, 12),
            ]),
            SEASON,
        )
        .unwrap();
        assert_eq!(
            (own.standing, own.rank, own.read_at),
            (4_500, 12, Some(1_000))
        );
        // A scan without the season: nothing earned in it yet.
        let none = nightwave_standing(&read(&[("CetusSyndicate", 1, 1)]), SEASON).unwrap();
        assert_eq!((none.standing, none.rank), (0, 0));
        assert_eq!(nightwave_standing(&Standing::default(), SEASON), None);
    }
}
