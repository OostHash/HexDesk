//! The trade report of the Statistics screen and the figures of a tracked
//! item's quantity over time.

use std::collections::HashMap;

use serde::Serialize;

/// One row of the trade log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TradeRecord {
    pub id: i64,
    /// RFC 3339, as stored.
    pub timestamp: String,
    /// The timestamp in Unix milliseconds; 0 when it could not be read.
    pub at: i64,
    pub with_player: String,
    /// "sold", "bought", "traded-out" or "traded-in".
    pub direction: String,
    pub item_name: String,
    pub quantity: i64,
    pub platinum: i64,
    /// Rows of one in-game trade share it; empty for older rows.
    pub session_id: String,
    pub trade_type: String,
}

/// Platinum in and out.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct Totals {
    pub revenue: i64,
    pub expenses: i64,
    pub profit: i64,
}

/// Totals of one item category.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CategoryStat {
    pub category: &'static str,
    #[serde(flatten)]
    pub totals: Totals,
}

/// One item's trades added up.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ItemStat {
    pub item_name: String,
    pub quantity: i64,
    pub total_plat: i64,
}

/// One item that changed hands in a trade.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TradedItem {
    pub name: String,
    pub qty: i64,
}

/// One in-game trade, both sides.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TradeSession {
    pub session_id: String,
    pub with_player: String,
    /// "sale", "purchase" or "trade".
    pub trade_type: &'static str,
    pub given_items: Vec<TradedItem>,
    pub given_plat: i64,
    pub received_items: Vec<TradedItem>,
    pub received_plat: i64,
    pub timestamp: String,
}

/// The trade report of one period.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TradeReport {
    /// Rows of the trade log in the period.
    pub count: usize,
    /// Rows of the trade log in all.
    pub all_count: usize,
    pub totals: Totals,
    /// Most profit first.
    pub categories: Vec<CategoryStat>,
    pub top_sold: Vec<ItemStat>,
    pub top_bought: Vec<ItemStat>,
    /// By value, then by quantity, so trades without platinum count too.
    pub top_traded: Vec<ItemStat>,
    /// Newest first.
    pub sessions: Vec<TradeSession>,
}

/// How many items the top lists hold.
const TOP_N: usize = 7;

/// An item name as the report shows it: Warframe's rank stars, which are
/// private-use characters, become "(R3)", and control characters go.
pub fn display_item_name(name: &str) -> String {
    let private = |c: char| ('\u{E000}'..='\u{F8FF}').contains(&c);
    let rank = name.chars().filter(|c| private(*c)).count();
    let clean: String = name
        .chars()
        .filter(|c| !private(*c) && !c.is_control())
        .collect();
    let clean = clean.trim();
    if rank > 0 {
        format!("{clean} (R{rank})")
    } else {
        clean.to_string()
    }
}

/// The item category a trade counts under, from the item's name.
pub fn trade_category(name: &str) -> &'static str {
    let n = name.to_lowercase();
    if n.contains("riven") {
        "Riven"
    } else if n.contains("arcane") {
        "Arcane"
    } else if n.contains("relic") {
        "Relic"
    } else if n.contains("prime") {
        "Prime"
    } else if n.ends_with(" set") {
        "Set"
    } else if n.split(|c: char| !c.is_alphanumeric()).any(|w| w == "mod") {
        "Mod"
    } else {
        "Other"
    }
}

/// Platinum leaves with what is sold or traded away.
fn is_out(t: &TradeRecord) -> bool {
    t.direction == "sold" || t.direction == "traded-out"
}

fn value(t: &TradeRecord) -> i64 {
    t.platinum * t.quantity
}

fn totals(trades: &[&TradeRecord]) -> Totals {
    let revenue = trades.iter().filter(|t| is_out(t)).map(|t| value(t)).sum();
    let expenses = trades.iter().filter(|t| !is_out(t)).map(|t| value(t)).sum();
    Totals {
        revenue,
        expenses,
        profit: revenue - expenses,
    }
}

fn aggregate<'a>(trades: impl Iterator<Item = &'a &'a TradeRecord>) -> Vec<ItemStat> {
    let mut stats: Vec<ItemStat> = Vec::new();
    for t in trades {
        match stats.iter_mut().find(|s| s.item_name == t.item_name) {
            Some(stat) => {
                stat.quantity += t.quantity;
                stat.total_plat += value(t);
            }
            None => stats.push(ItemStat {
                item_name: t.item_name.clone(),
                quantity: t.quantity,
                total_plat: value(t),
            }),
        }
    }
    stats
}

fn top(mut stats: Vec<ItemStat>, by_quantity_too: bool) -> Vec<ItemStat> {
    stats.sort_by(|a, b| {
        let order = b.total_plat.cmp(&a.total_plat);
        if by_quantity_too {
            order.then(b.quantity.cmp(&a.quantity))
        } else {
            order
        }
    });
    stats.truncate(TOP_N);
    stats
}

/// The report of the trades at or after `since` (Unix milliseconds), or of
/// every trade without it. Item names are cleaned first, so an item counts
/// as one whatever rank stars it was logged with.
pub fn trade_report(records: &[TradeRecord], since: Option<i64>) -> TradeReport {
    let cleaned: Vec<TradeRecord> = records
        .iter()
        .filter(|t| since.is_none_or(|since| t.at >= since))
        .map(|t| TradeRecord {
            item_name: display_item_name(&t.item_name),
            ..t.clone()
        })
        .collect();
    let rows: Vec<&TradeRecord> = cleaned.iter().collect();

    let mut categories: Vec<CategoryStat> = Vec::new();
    for t in &rows {
        let category = trade_category(&t.item_name);
        let index = match categories.iter().position(|c| c.category == category) {
            Some(i) => i,
            None => {
                categories.push(CategoryStat {
                    category,
                    totals: Totals::default(),
                });
                categories.len() - 1
            }
        };
        let stat = &mut categories[index].totals;
        if is_out(t) {
            stat.revenue += value(t);
        } else {
            stat.expenses += value(t);
        }
        stat.profit = stat.revenue - stat.expenses;
    }
    categories.sort_by_key(|c| std::cmp::Reverse(c.totals.profit));

    TradeReport {
        count: rows.len(),
        all_count: records.len(),
        totals: totals(&rows),
        categories,
        top_sold: top(aggregate(rows.iter().filter(|t| is_out(t))), false),
        top_bought: top(aggregate(rows.iter().filter(|t| !is_out(t))), false),
        top_traded: top(aggregate(rows.iter()), true),
        sessions: sessions(&rows),
    }
}

/// One session per in-game trade; an older row without a session is a trade
/// of its own. Newest first.
fn sessions(rows: &[&TradeRecord]) -> Vec<TradeSession> {
    let item = |t: &TradeRecord| TradedItem {
        name: t.item_name.clone(),
        qty: t.quantity,
    };
    let mut out: Vec<(i64, TradeSession)> = Vec::new();
    let mut grouped: Vec<(String, Vec<&TradeRecord>)> = Vec::new();
    let mut index: HashMap<&str, usize> = HashMap::new();
    for t in rows {
        if t.session_id.is_empty() {
            let sold = t.direction == "sold";
            let bought = t.direction == "bought";
            out.push((
                t.at,
                TradeSession {
                    session_id: t.id.to_string(),
                    with_player: t.with_player.clone(),
                    trade_type: if bought { "purchase" } else { "sale" },
                    given_items: if sold { vec![item(t)] } else { Vec::new() },
                    given_plat: if bought { t.platinum } else { 0 },
                    received_items: if bought { vec![item(t)] } else { Vec::new() },
                    received_plat: if sold { t.platinum } else { 0 },
                    timestamp: t.timestamp.clone(),
                },
            ));
        } else if let Some(&i) = index.get(t.session_id.as_str()) {
            grouped[i].1.push(t);
        } else {
            index.insert(t.session_id.as_str(), grouped.len());
            grouped.push((t.session_id.clone(), vec![t]));
        }
    }
    for (session_id, rows) in grouped {
        let first = rows[0];
        let items = |directions: [&str; 2]| {
            rows.iter()
                .filter(|r| directions.contains(&r.direction.as_str()))
                .map(|r| item(r))
                .collect()
        };
        let plat = |direction: &str| {
            rows.iter()
                .filter(|r| r.direction == direction)
                .map(|r| r.platinum)
                .sum()
        };
        out.push((
            first.at,
            TradeSession {
                session_id,
                with_player: first.with_player.clone(),
                trade_type: match first.trade_type.as_str() {
                    "purchase" => "purchase",
                    "trade" => "trade",
                    _ => "sale",
                },
                given_items: items(["sold", "traded-out"]),
                received_items: items(["bought", "traded-in"]),
                received_plat: plat("sold"),
                given_plat: plat("bought"),
                timestamp: first.timestamp.clone(),
            },
        ));
    }
    out.sort_by_key(|(at, _)| std::cmp::Reverse(*at));
    out.into_iter().map(|(_, session)| session).collect()
}

/// One day's quantity of a tracked item.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Snapshot {
    /// YYYY-MM-DD.
    pub date: String,
    pub quantity: i64,
    /// Against the day before.
    pub change: i64,
}

/// A tracked item's quantity over a timeframe, with its figures.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SnapshotReport {
    pub points: Vec<Snapshot>,
    /// The latest quantity; `None` without snapshots.
    pub current: Option<i64>,
    /// The change per day, rounded; `None` with fewer than two snapshots.
    pub avg_per_day: Option<i64>,
    /// The change from the first snapshot to the last; `None` with fewer
    /// than two snapshots.
    pub total: Option<i64>,
}

/// The figures of `points`, oldest first. The first point's change lies
/// before the timeframe, so it does not count.
pub fn snapshot_report(points: Vec<Snapshot>) -> SnapshotReport {
    let current = points.last().map(|p| p.quantity);
    let (avg_per_day, total) = if points.len() < 2 {
        (None, None)
    } else {
        let total: i64 = points[1..].iter().map(|p| p.change).sum();
        let days = (points.len() - 1) as f64;
        // Halves round up, also below zero: -0.5 is 0, not -1.
        (
            Some((total as f64 / days + 0.5).floor() as i64),
            Some(total),
        )
    };
    SnapshotReport {
        points,
        current,
        avg_per_day,
        total,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[allow(clippy::too_many_arguments)]
    fn trade(
        id: i64,
        at: i64,
        direction: &str,
        item: &str,
        qty: i64,
        plat: i64,
        session: &str,
        kind: &str,
    ) -> TradeRecord {
        TradeRecord {
            id,
            timestamp: format!("t{at}"),
            at,
            with_player: "Tenno".into(),
            direction: direction.into(),
            item_name: item.into(),
            quantity: qty,
            platinum: plat,
            session_id: session.into(),
            trade_type: kind.into(),
        }
    }

    #[test]
    fn rank_stars_become_a_rank() {
        assert_eq!(
            display_item_name("Serration\u{E000}\u{E000}\u{E000}"),
            "Serration (R3)"
        );
        assert_eq!(display_item_name(" Lex Prime Set\u{7} "), "Lex Prime Set");
    }

    #[test]
    fn categories_come_from_the_name() {
        let cases = [
            ("Soma Riven Mod", "Riven"),
            ("Arcane Energize", "Arcane"),
            ("Lith A1 Relic", "Relic"),
            ("Lex Prime Barrel", "Prime"),
            ("Kavasa Kubrow Collar Set", "Set"),
            ("Serration Mod", "Mod"),
            ("Mod-tier Item", "Mod"),
            ("Modulator", "Other"),
        ];
        for (name, category) in cases {
            assert_eq!(trade_category(name), category, "{name}");
        }
    }

    #[test]
    fn the_report_adds_up_the_period() {
        let records = [
            trade(1, 100, "sold", "Lex Prime Set", 1, 60, "s1", "sale"),
            trade(
                2,
                200,
                "bought",
                "Serration\u{E000}",
                2,
                10,
                "s2",
                "purchase",
            ),
            trade(3, 300, "sold", "Serration", 1, 15, "", ""),
            trade(4, 10, "sold", "Old Item", 1, 999, "", ""),
        ];
        let report = trade_report(&records, Some(100));
        assert_eq!((report.count, report.all_count), (3, 4));
        assert_eq!(
            report.totals,
            Totals {
                revenue: 75,
                expenses: 20,
                profit: 55
            }
        );
        let categories: Vec<_> = report
            .categories
            .iter()
            .map(|c| (c.category, c.totals.profit))
            .collect();
        assert_eq!(categories, vec![("Prime", 60), ("Other", -5)]);
        assert_eq!(report.top_sold[0].item_name, "Lex Prime Set");
        assert_eq!(report.top_bought[0].item_name, "Serration (R1)");
        let traded: Vec<_> = report
            .top_traded
            .iter()
            .map(|s| (s.item_name.as_str(), s.total_plat))
            .collect();
        assert_eq!(
            traded,
            vec![
                ("Lex Prime Set", 60),
                ("Serration (R1)", 20),
                ("Serration", 15)
            ]
        );
        assert_eq!(trade_report(&records, None).totals.revenue, 75 + 999);
    }

    #[test]
    fn sessions_group_one_trade_and_keep_old_rows_apart() {
        let records = [
            trade(1, 100, "traded-out", "A", 1, 0, "s1", "trade"),
            trade(2, 100, "traded-in", "B", 2, 0, "s1", "trade"),
            trade(3, 300, "sold", "C", 1, 40, "s2", "sale"),
            trade(4, 200, "bought", "D", 1, 12, "", ""),
        ];
        let sessions = trade_report(&records, None).sessions;
        let ids: Vec<_> = sessions.iter().map(|s| s.session_id.as_str()).collect();
        assert_eq!(ids, vec!["s2", "4", "s1"]);
        assert_eq!(sessions[0].received_plat, 40);
        assert_eq!(sessions[1].trade_type, "purchase");
        assert_eq!(sessions[1].given_plat, 12);
        assert_eq!(sessions[2].trade_type, "trade");
        assert_eq!(sessions[2].given_items[0].name, "A");
        assert_eq!(sessions[2].received_items[0].qty, 2);
    }

    #[test]
    fn snapshot_figures_skip_the_first_change() {
        let point = |date: &str, quantity, change| Snapshot {
            date: date.into(),
            quantity,
            change,
        };
        let report = snapshot_report(vec![
            point("2026-11-01", 10, 4),
            point("2026-11-02", 13, 3),
            point("2026-11-03", 12, -1),
        ]);
        assert_eq!(
            (report.current, report.avg_per_day, report.total),
            (Some(12), Some(1), Some(2))
        );
        let single = snapshot_report(vec![point("2026-11-01", 10, 4)]);
        assert_eq!(
            (single.current, single.avg_per_day, single.total),
            (Some(10), None, None)
        );
        assert_eq!(snapshot_report(Vec::new()).current, None);
        let week = snapshot_report(vec![
            point("a", 90, -10),
            point("b", 95, 5),
            point("c", 95, 0),
        ]);
        assert_eq!(
            (week.current, week.avg_per_day, week.total),
            (Some(95), Some(3), Some(5))
        );
        let down = snapshot_report(vec![point("a", 5, 0), point("b", 4, -1), point("c", 4, 0)]);
        assert_eq!(down.avg_per_day, Some(0));
    }
}
