//! The upstream files the catalogue is built from, and one parser module per
//! source.

pub(crate) mod challenges;
mod check;
pub mod drops;
pub(crate) mod ducats;
pub(crate) mod export_plus;
mod fetch;
pub(crate) mod nightwave;
pub(crate) mod relics;
pub(crate) mod rewards;
mod shop_metadata;
pub(crate) mod syndicates;
pub(crate) mod vendors;
pub(crate) mod wfcd_items;
pub mod wiki;

pub use check::{BodyError, Shape};
pub use fetch::{fetch_sources, BodyStore, FetchFn};
use hexdesk_model::Bounds;

/// warframe-items does not publish a combined `All.json` (it outgrew what the
/// repository would carry), so the catalogue is built from the per-category
/// files.
///
/// `Enemy`, `Node` and `Quests` are deliberately left out: nothing in them can
/// be owned, and node entries are discarded downstream in any case.
const CATEGORY_BASE: &str =
    "https://raw.githubusercontent.com/WFCD/warframe-items/master/data/json/";

/// The WFCD item categories, each one source named after its file.
pub const CATEGORIES: [&str; 21] = [
    "Arcanes",
    "Arch-Gun",
    "Arch-Melee",
    "Archwing",
    "Fish",
    "Gear",
    "Glyphs",
    "Melee",
    "Misc",
    "Mods",
    "Pets",
    "Primary",
    "Railjack",
    "Relics",
    "Resources",
    "Secondary",
    "Sentinels",
    "SentinelWeapons",
    "Sigils",
    "Skins",
    "Warframes",
];
const RECIPES_URLS: [&str; 2] = [
    "https://raw.githubusercontent.com/calamity-inc/warframe-public-export-plus/master/ExportRecipes.json",
    "https://raw.githubusercontent.com/calamity-inc/warframe-public-export-plus/HEAD/ExportRecipes.json",
];
/// DE's own name table: `ExportResources.json` maps a uniqueName to a language
/// key, and `dict.en.json` maps that key to the English display text.
const RESOURCES_URLS: [&str; 2] = [
    "https://raw.githubusercontent.com/calamity-inc/warframe-public-export-plus/master/ExportResources.json",
    "https://raw.githubusercontent.com/calamity-inc/warframe-public-export-plus/HEAD/ExportResources.json",
];
const DICT_EN_URLS: [&str; 2] = [
    "https://raw.githubusercontent.com/calamity-inc/warframe-public-export-plus/master/dict.en.json",
    "https://raw.githubusercontent.com/calamity-inc/warframe-public-export-plus/HEAD/dict.en.json",
];
/// What the in-game vendors sell, by vendor manifest. Which vendors HexDesk
/// shows is decided in [`vendors`].
const VENDORS_URLS: [&str; 2] = [
    "https://raw.githubusercontent.com/calamity-inc/warframe-public-export-plus/master/ExportVendors.json",
    "https://raw.githubusercontent.com/calamity-inc/warframe-public-export-plus/HEAD/ExportVendors.json",
];
/// Extra names used by shop listings. The key export also contains internal
/// names, which the catalogue ignores unless the dictionary translates them.
pub(super) const VENDOR_NAME_TABLES: &[(&str, &str, Shape, usize)] = &[
    ("ExportFlavour", "https://raw.githubusercontent.com/calamity-inc/warframe-public-export-plus/master/ExportFlavour.json", Shape::Flavour, 2630),
    ("ExportBoosterPacks", "https://raw.githubusercontent.com/calamity-inc/warframe-public-export-plus/master/ExportBoosterPacks.json", Shape::Resources, 38),
    ("ExportKeys", "https://raw.githubusercontent.com/calamity-inc/warframe-public-export-plus/master/ExportKeys.json", Shape::Keys, 578),
    (EXPORT_CREDIT_BUNDLES, "https://raw.githubusercontent.com/calamity-inc/warframe-public-export-plus/master/ExportCreditBundles.json", Shape::Resources, 26),
    ("ExportArcanes", "https://raw.githubusercontent.com/calamity-inc/warframe-public-export-plus/master/ExportArcanes.json", Shape::Resources, 177),
];
const EXPORT_BUNDLES_URL: &str =
    "https://raw.githubusercontent.com/calamity-inc/warframe-public-export-plus/master/ExportBundles.json";
const EXPORT_SYNDICATES_URL: &str =
    "https://raw.githubusercontent.com/calamity-inc/warframe-public-export-plus/master/ExportSyndicates.json";
/// The Nightwave challenges the worldstate refers to by path.
const EXPORT_NIGHTWAVE_URL: &str =
    "https://raw.githubusercontent.com/calamity-inc/warframe-public-export-plus/master/ExportNightwave.json";
/// The challenges the bounty cycle refers to by path.
const EXPORT_CHALLENGES_URL: &str =
    "https://raw.githubusercontent.com/calamity-inc/warframe-public-export-plus/master/ExportChallenges.json";
/// The reward tables of every mission, with the chance of each reward.
const EXPORT_REWARDS_URL: &str =
    "https://raw.githubusercontent.com/calamity-inc/warframe-public-export-plus/master/ExportRewards.json";
/// The official drop tables of activities without a mission node.
const DROP_TABLES_URL: &str =
    "https://raw.githubusercontent.com/WFCD/warframe-drop-data/gh-pages/data/transientRewards.json";
const SYNDICATES_URL: &str =
    "https://raw.githubusercontent.com/WFCD/warframe-drop-data/gh-pages/data/syndicates.json";
/// HexDesk's own mirror, so the ducat exceptions table can be corrected
/// between app releases instead of requiring a new build for every entry.
const DUCAT_EXCEPTIONS_URL: &str =
    "https://raw.githubusercontent.com/OostHash/HexDeskPricing/main/ducat_exceptions.json";

/// Names of the sources that are not a WFCD item category.
/// Where the catalogue sources may come from and how much each may send. The
/// largest file, the WFCD `Mods.json`, is about 6 MB.
pub fn source_policies() -> Vec<hexdesk_model::SourcePolicy> {
    use hexdesk_model::{SourcePolicy, MIB};
    const RAW: &str = "raw.githubusercontent.com";
    vec![
        SourcePolicy::new(
            "WFCD warframe-items",
            RAW,
            Some("/WFCD/warframe-items/"),
            32 * MIB,
        ),
        SourcePolicy::new(
            "WFCD drop data",
            RAW,
            Some("/WFCD/warframe-drop-data/"),
            8 * MIB,
        ),
        // About 95 KB.
        SourcePolicy::new(
            "WFCD transient rewards",
            RAW,
            Some("/WFCD/warframe-drop-data/gh-pages/data/transientRewards.json"),
            MIB,
        ),
        SourcePolicy::new(
            "Public Export Plus",
            RAW,
            Some("/calamity-inc/warframe-public-export-plus/"),
            32 * MIB,
        ),
        // About 0.2 MB.
        SourcePolicy::new(
            "Public Export Plus Nightwave",
            RAW,
            Some("/calamity-inc/warframe-public-export-plus/master/ExportNightwave.json"),
            2 * MIB,
        ),
        // About 0.25 MB.
        SourcePolicy::new(
            "Public Export Plus challenges",
            RAW,
            Some("/calamity-inc/warframe-public-export-plus/master/ExportChallenges.json"),
            2 * MIB,
        ),
        // About 2.4 MB.
        SourcePolicy::new(
            "Public Export Plus rewards",
            RAW,
            Some("/calamity-inc/warframe-public-export-plus/master/ExportRewards.json"),
            10 * MIB,
        ),
        SourcePolicy::new(
            "HexDeskPricing ducat exceptions",
            RAW,
            Some("/OostHash/HexDeskPricing/main/ducat_exceptions.json"),
            MIB,
        ),
        SourcePolicy::new(
            "Warframe Wiki",
            "wiki.warframe.com",
            Some("/api.php"),
            16 * MIB,
        ),
    ]
}

pub const EXPORT_RECIPES: &str = "ExportRecipes";
pub const EXPORT_RESOURCES: &str = "ExportResources";
pub const DICT_EN: &str = "dict_en";
pub const EXPORT_VENDORS: &str = "ExportVendors";
pub const EXPORT_BUNDLES: &str = "ExportBundles";
pub const EXPORT_SYNDICATES: &str = "ExportSyndicates";
pub const EXPORT_NIGHTWAVE: &str = "ExportNightwave";
pub const EXPORT_CREDIT_BUNDLES: &str = "ExportCreditBundles";
pub const EXPORT_CHALLENGES: &str = "ExportChallenges";
pub const EXPORT_REWARDS: &str = "ExportRewards";
pub const DROP_TABLES: &str = "transientRewards";
pub const SYNDICATES: &str = "syndicates";
pub const DUCAT_EXCEPTIONS: &str = "DucatExceptions";

/// One upstream file, and what its absence costs.
#[derive(Clone, Debug)]
pub struct Source {
    /// Names both the stored body and the stored ETag.
    pub name: String,
    /// Mirrors, tried in order.
    pub urls: Vec<String>,
    /// A source the catalogue cannot be built without. The extras degrade to
    /// their empty defaults so a syndicate outage does not cost a new user the
    /// item list.
    pub required: bool,
    /// What a body must look like, and how many records it may hold.
    pub shape: Shape,
    pub bounds: Bounds,
}

/// How many items each WFCD category normally lists.
fn typical_items(category: &str) -> usize {
    match category {
        "Arcanes" => 172,
        "Arch-Gun" => 20,
        "Arch-Melee" => 8,
        "Archwing" => 5,
        "Fish" => 126,
        "Gear" => 184,
        "Glyphs" => 1723,
        "Melee" => 270,
        "Misc" => 1265,
        "Mods" => 1809,
        "Pets" => 66,
        "Primary" => 197,
        "Railjack" => 143,
        "Relics" => 3208,
        "Resources" => 242,
        "Secondary" => 149,
        "SentinelWeapons" => 24,
        "Sentinels" => 17,
        "Sigils" => 337,
        "Skins" => 6678,
        "Warframes" => 123,
        other => unreachable!("{other} is not a category"),
    }
}

/// Every JSON source a catalogue build reads. The wiki answers are separate:
/// see [`wiki`].
pub fn sources() -> Vec<Source> {
    let mut specs: Vec<Source> = CATEGORIES
        .iter()
        .map(|name| Source {
            name: (*name).to_string(),
            urls: vec![format!("{CATEGORY_BASE}{name}.json")],
            // Arcanes.json occasionally returns HTTP 400 from the upstream repo;
            // don't let one optional category abort the whole catalogue build.
            required: *name != "Arcanes",
            shape: Shape::Items,
            bounds: Bounds::around(typical_items(name)),
        })
        .collect();
    let extra = |name: &str, urls: &[&str], shape, bounds| Source {
        name: name.to_string(),
        urls: urls.iter().map(|u| u.to_string()).collect(),
        required: false,
        shape,
        bounds,
    };
    specs.push(extra(
        EXPORT_RECIPES,
        &RECIPES_URLS,
        Shape::Recipes,
        Bounds::around(2005),
    ));
    specs.push(extra(
        EXPORT_RESOURCES,
        &RESOURCES_URLS,
        Shape::Resources,
        Bounds::around(3524),
    ));
    specs.push(extra(
        DICT_EN,
        &DICT_EN_URLS,
        Shape::Dictionary,
        Bounds::around(36_182),
    ));
    specs.push(extra(
        EXPORT_VENDORS,
        &VENDORS_URLS,
        Shape::Vendors,
        Bounds::around(96),
    ));
    specs.extend(
        VENDOR_NAME_TABLES
            .iter()
            .map(|&(name, url, shape, count)| extra(name, &[url], shape, Bounds::around(count))),
    );
    specs.push(extra(
        EXPORT_BUNDLES,
        &[EXPORT_BUNDLES_URL],
        Shape::Bundles,
        Bounds::around(1164),
    ));
    specs.push(extra(
        EXPORT_SYNDICATES,
        &[EXPORT_SYNDICATES_URL],
        Shape::ExportSyndicates,
        Bounds::new(36, 200),
    ));
    specs.push(extra(
        EXPORT_NIGHTWAVE,
        &[EXPORT_NIGHTWAVE_URL],
        Shape::Nightwave,
        Bounds::around(226),
    ));
    specs.push(extra(
        EXPORT_CHALLENGES,
        &[EXPORT_CHALLENGES_URL],
        Shape::Challenges,
        Bounds::around(631),
    ));
    specs.push(extra(
        EXPORT_REWARDS,
        &[EXPORT_REWARDS_URL],
        Shape::Rewards,
        Bounds::around(1133),
    ));
    specs.push(extra(
        DROP_TABLES,
        &[DROP_TABLES_URL],
        Shape::DropTables,
        Bounds::around(53),
    ));
    specs.push(extra(
        SYNDICATES,
        &[SYNDICATES_URL],
        Shape::Syndicates,
        Bounds::around(18),
    ));
    specs.push(extra(
        DUCAT_EXCEPTIONS,
        &[DUCAT_EXCEPTIONS_URL],
        Shape::DucatExceptions,
        Bounds::new(1, 500),
    ));
    specs
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_category_has_bounds() {
        for source in sources() {
            assert!(source.bounds.min >= 1, "{}", source.name);
        }
    }

    #[test]
    fn every_catalogue_url_has_a_source_policy() {
        let policies = source_policies();
        let mut urls: Vec<String> = CATEGORIES
            .iter()
            .map(|name| format!("{CATEGORY_BASE}{name}.json"))
            .collect();
        urls.extend(RECIPES_URLS.iter().map(|url| url.to_string()));
        urls.extend(RESOURCES_URLS.iter().map(|url| url.to_string()));
        urls.extend(DICT_EN_URLS.iter().map(|url| url.to_string()));
        urls.extend(VENDORS_URLS.iter().map(|url| url.to_string()));
        urls.extend(
            VENDOR_NAME_TABLES
                .iter()
                .map(|&(_, url, _, _)| url.to_string()),
        );
        urls.push(EXPORT_BUNDLES_URL.to_string());
        urls.push(EXPORT_SYNDICATES_URL.to_string());
        urls.push(EXPORT_NIGHTWAVE_URL.to_string());
        urls.push(EXPORT_CHALLENGES_URL.to_string());
        urls.push(EXPORT_REWARDS_URL.to_string());
        urls.push(DROP_TABLES_URL.to_string());
        urls.push(SYNDICATES_URL.to_string());
        urls.push(DUCAT_EXCEPTIONS_URL.to_string());
        urls.push(wiki::VOID_MODULE_URL.to_string());
        urls.push(wiki::BY_RELIC_URL.to_string());
        for url in urls {
            assert!(policies.iter().any(|p| p.covers(&url)), "{url}");
        }
    }
}
