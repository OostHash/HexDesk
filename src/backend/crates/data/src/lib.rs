//! HexDesk data: what the screens show of an item, composed in one place
//! from the catalogue and what the player owns, without any I/O.
//!
//! The app hands in a catalogue snapshot and the player's [`Holdings`]; the
//! crate joins them, so every screen that shows an item shows the same
//! facts.
//!
//! - [`ItemView`]: one item with its details, copies, relics and parts.
//! - [`ItemSummary`]: every listed item with what the player owns, for the
//!   lists.
//! - [`CraftableItem`]: the Foundry's craftable items, which ones a job is
//!   building and how far each category is collected.
//! - [`Recipe`] and [`SetSummary`]: recipes and prime sets with what is
//!   owned of every part and the relics that drop it, and what a recipe
//!   still needs.
//! - [`RelicView`]: every relic with the refinements owned and what is
//!   owned of each reward, and [`RelicValue`]: what running it is worth.
//! - [`BountyRewards`]: what each stage of a bounty can give and which of it
//!   the player misses.
//! - [`CircuitTrack`]: what the tiers of The Circuit give and the progress
//!   they take.
//! - [`RewardGroup`]: what the other activities with a reset can give.
//! - [`GiftAlerts`]: what the alerts of Gift From The Lotus give.
//! - [`InvasionRewards`]: what the nodes of the invasions give.
//! - [`ChallengeProgress`]: how far the player is in the Nightwave challenges.
//! - [`FissureRelics`]: the relics the player can open per fissure tier.
//! - [`Store`]: the syndicate stores and dojo research labs with what is
//!   owned of each offer.
//! - [`VendorStore`]: the vendors and rotating traders with what is owned of
//!   each offer and whether the player holds the currency for it.
//! - [`SetValue`] and [`SellFrom`]: what prime parts and sets fetch, in
//!   platinum and in ducats.
//! - [`TradeReport`] and [`SnapshotReport`]: the Statistics screen's trade
//!   report and tracked item figures.
//! - [`CacheStatuses`]: the availability and freshness of each data source.
//! - [`Schedule`]: when each [`Task`] is refreshed, with backoff after
//!   failures.

mod bounty_rewards;
mod circuit;
mod crafting;
mod fissure_relics;
mod foundry;
mod gifts;
mod holdings;
mod invasions;
mod needs;
mod nightwave;
mod refresh;
mod relic_value;
mod relics;
mod status;
mod stores;
mod summary;
mod trade_report;
mod value;
mod vendors;
mod view;
mod weekly;

pub use bounty_rewards::{BountyReward, BountyRewards, BountyStage, PossibleReward};
pub use circuit::{circuit_tracks, CircuitProgress, CircuitTier, CircuitTrack};
pub use crafting::{
    recipe, set_counts, set_group, set_summaries, Recipe, RecipeNode, Relics, SetCounts, SetPart,
    SetSummary,
};
pub use fissure_relics::{fissure_relics, FissureRelics};
pub use foundry::{building_items, craftable_item, foundry_progress, CraftableItem, Progress};
pub use gifts::{gift_alerts, GiftAlerts};
pub use invasions::{invasion_rewards, InvasionRewards};
pub use needs::{Need, NodeStatus, PartStatus, TrackedStatus};
pub use nightwave::{challenge_progress, ChallengeProgress};

pub use hexdesk_model::Fetched;
pub use holdings::{offer_status, Copies, Holdings, OfferStatus};
pub use refresh::{Schedule, Task};
pub use relic_value::{drop_rates, relic_values, MetricValue, Refined, RelicValue, SquadValue};
pub use relics::{relic_counts, relic_views, RelicCounts, RelicOwned, RelicView, RewardView};
pub use status::{Availability, CacheStatus, CacheStatuses, Source};
pub use stores::{
    nightwave_standing, research_lab_stores, store_for_tag, syndicate_stores, Store, StoreItem,
    StoreStanding,
};
pub use summary::{
    ducats_per_plat, inventory_counts, item_summaries, listed, mod_group_counts, with_mod_info,
    with_prices, with_sources, InventoryCounts, ItemSummary, ModGroupCounts, ModInfo,
};
pub use trade_report::{
    display_item_name, snapshot_report, trade_category, trade_report, CategoryStat, ItemStat,
    Snapshot, SnapshotReport, Totals, TradeRecord, TradeReport, TradeSession, TradedItem,
};
pub use value::{
    better_deal, price_queue_order, set_values, Best, Deal, PartValue, SellFrom, SetValue,
    DUCAT_TIERS, SELL_FROM_RANGE,
};
pub use vendors::{
    vendor_stores, RotatingOffer, RotatingStock, VendorCost, VendorItem, VendorStore, VendorVisit,
    ROTATING,
};
pub use view::{item_view, relic_sources_of, ComponentView, ItemView, RelicSource, UseView};
pub use weekly::{activity_rewards, RewardGroup};
