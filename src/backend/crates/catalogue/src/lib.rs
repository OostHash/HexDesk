//! HexDesk catalogue: what exists in the game, built from the catalogue
//! sources without any I/O.
//!
//! The app fetches the bodies [`sources`] lists and hands them to
//! [`Catalogue::build`], which returns one snapshot: the items and the lists
//! the screens show, recipes, relic drops and rewards, blueprint names,
//! syndicate offerings, vendor offerings, riven dispositions and item details.
//!
//! - [`sources`]: the upstream files, and one module per source that parses
//!   it: WFCD items and relics, Public Export Plus, syndicates, vendors, the wiki
//!   reward names and the ducat exceptions. [`sources::fetch_sources`] probes
//!   them with I/O injected and resolves the bodies into one build.
//! - [`build`]: the rules that join the sources into one catalogue.
//! - [`rules`] and [`corrections`]: display categories, name patches, known
//!   aliases and the curated per-path overrides.
//! - [`Catalogue`]: the snapshot, and the lists built from it.

mod build;
pub mod corrections;
mod list;
mod names;
mod recipes;
mod relic_list;
pub mod rules;
mod sets;
mod snapshot;
pub mod sources;
mod types;

pub use build::{build, Bodies};
pub use corrections::{merge_corrections, CorrectionEntry};
pub use list::{
    build_list, craftable_list, owned_blueprints, owned_named_items, weapon_list, CatalogItem,
    NamedItem,
};
pub use relic_list::{drop_rate, relic_list, Relic, Reward};
pub use rules::{fix_category, patch_items};
pub use sets::{prime_sets, PrimeSet};
pub use snapshot::{details_index, Catalogue, DETAIL_CATEGORIES};
pub use sources::wfcd_items::fallback_items;
pub use types::{
    CurrencyBundle, FetchResult, RecipeComponent, RelicReward, ShopAvailability, SyndicateOffer,
    TableReward, Vendor, VendorOffer, VendorPrice, WfcdItem, UNIDENTIFIED_ITEM_PREFIX,
    UNIDENTIFIED_SHOP_PREFIX, UNIDENTIFIED_SYNDICATE_PREFIX,
};
