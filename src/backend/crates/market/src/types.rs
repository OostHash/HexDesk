//! The market's value types.

/// One tradeable item on warframe.market.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct WfmItem {
    pub id: String,
    pub item_name: String,
    pub url_name: String,
}

/// One riven attribute of an auction, as warframe.market names it.
#[derive(Debug, Clone, PartialEq, serde::Deserialize)]
pub struct RivenAttribute {
    pub url_name: String,
    pub positive: bool,
    pub value: f64,
}

/// One entry of the most traded items.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct WfmTopItem {
    pub name: String,
    pub url_name: String,
    /// The catalogue item whose icon the entry shows: the arcane, or a set's
    /// main item.
    #[serde(default)]
    pub unique_name: Option<String>,
    /// Median sell price (plat).
    pub unit_price: u32,
    /// Average trades per day over the last 7 days.
    pub daily_volume: f64,
    /// `unit_price` × the total volume of the last 7 days.
    pub total_value_7d: u64,
}
