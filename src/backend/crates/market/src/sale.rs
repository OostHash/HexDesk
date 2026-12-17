//! What a finished in-game sale does to the player's warframe.market sell
//! orders, and how to undo it.

use serde::{Deserialize, Serialize};

pub use crate::orders::{MyOrder, OrderDetails};

/// A sell order a finished sale touches.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaleMatch {
    pub order: MyOrder,
    pub sold: u32,
    /// The item as the trade or whisper named it.
    pub item_name: String,
}

/// Which of the player's sell orders a finished sale touches. EE.log lists a
/// full set as its parts, so the set the buyer whispered for wins, one copy
/// of it. Otherwise each item traded away lowers the one order that sells
/// exactly that item at that rank. An item no order sells, or more than one
/// does, changes nothing: a listing left as it was is easy to correct, one
/// removed by mistake is not.
pub fn match_sale(
    sell_orders: &[MyOrder],
    whispered: Option<&str>,
    offered: &[(String, i64)],
) -> Vec<SaleMatch> {
    if let Some(sale) = whispered.and_then(|item| whispered_set(sell_orders, item, offered)) {
        return vec![sale];
    }
    offered
        .iter()
        .filter_map(|(item, qty)| {
            Some(SaleMatch {
                order: order_for(sell_orders, item)?.clone(),
                sold: u32::try_from(*qty).unwrap_or(0),
                item_name: item.clone(),
            })
        })
        .collect()
}

/// The sale of the set the buyer whispered for, when the player sells it and
/// parts of it changed hands.
fn whispered_set(
    sell_orders: &[MyOrder],
    whispered: &str,
    offered: &[(String, i64)],
) -> Option<SaleMatch> {
    let wanted = whispered.trim().to_lowercase();
    let first_word = wanted.strip_suffix(" set")?.split_whitespace().next()?;
    let has_parts = offered.iter().any(|(item, _)| {
        item.to_lowercase()
            .split_whitespace()
            .next()
            .is_some_and(|word| word == first_word)
    });
    let order = order_for(sell_orders, whispered).filter(|_| has_parts)?;
    Some(SaleMatch {
        order: order.clone(),
        sold: 1,
        item_name: whispered.trim().to_string(),
    })
}

/// The one order that sells `item`; `None` when there is none or several.
fn order_for<'a>(sell_orders: &'a [MyOrder], item: &str) -> Option<&'a MyOrder> {
    let item = TradedItem::read(item);
    let mut matches = sell_orders.iter().filter(|order| item.is_sold_by(order));
    matches.next().filter(|_| matches.next().is_none())
}

/// An item as a trade or whisper names it, taken apart.
struct TradedItem {
    /// Lower case, without rank, refinement or note.
    name: String,
    rank: Option<u32>,
    /// A relic's refinement, "intact" when the name gives none.
    refinement: String,
}

impl TradedItem {
    /// Reads "Primed Continuity (R10)" and "Axi A1 Relic [RADIANT]".
    fn read(text: &str) -> TradedItem {
        let mut name = text.trim().to_lowercase();
        let mut refinement = "intact".to_string();
        if let Some((base, bracket)) = name.strip_suffix(']').and_then(|n| n.rsplit_once(" [")) {
            refinement = bracket.to_string();
            name = base.trim().to_string();
        }
        let rank = name
            .strip_suffix(')')
            .and_then(|n| n.rsplit_once(" (r"))
            .and_then(|(_, rank)| rank.parse().ok());
        TradedItem {
            name: without_note(&name).to_string(),
            rank,
            refinement,
        }
    }

    /// Whether `order` sells this item at this rank and refinement. The game
    /// and warframe.market do not always agree on "Blueprint" in a name.
    fn is_sold_by(&self, order: &MyOrder) -> bool {
        let listed = order.name.trim().to_lowercase();
        let listed = without_note(&listed);
        let blueprint = |name: &str| name.strip_suffix(" blueprint").unwrap_or(name).to_string();
        blueprint(&self.name) == blueprint(listed)
            && (order.details.rank.is_none() || order.details.rank == self.rank)
            && order
                .details
                .refinement()
                .is_none_or(|refinement| refinement == self.refinement)
    }
}

/// `name` without a note at its end, such as "(Veiled)".
fn without_note(name: &str) -> &str {
    name.strip_suffix(')')
        .and_then(|n| n.rsplit_once(" ("))
        .map_or(name, |(base, _)| base.trim())
}

/// What to undo an automatic order change with.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RevertInfo {
    pub order_id: String,
    pub item_id: String,
    pub platinum: u32,
    pub original_qty: u32,
    pub new_qty: u32,
    pub visible: bool,
    #[serde(flatten)]
    pub details: OrderDetails,
}

/// One change to send to warframe.market.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OrderChange {
    /// Record the sale on the order; warframe.market lowers or removes it.
    Close {
        order_id: String,
        quantity: u32,
    },
    Update {
        order_id: String,
        platinum: u32,
        quantity: u32,
        visible: bool,
    },
    Delete {
        order_id: String,
    },
    Create {
        item_id: String,
        platinum: u32,
        quantity: u32,
        visible: bool,
        details: OrderDetails,
    },
}

/// What a matched sale does to its order, the quantity left, and how to
/// undo it. With `record_sales` the sale is recorded on warframe.market,
/// which keeps it in the player's history and cannot be undone here;
/// otherwise the order is lowered, or deleted when nothing is left.
pub fn sale_change(sale: &SaleMatch, record_sales: bool) -> (OrderChange, u32, Option<RevertInfo>) {
    let order = &sale.order;
    let closed = order.quantity.min(sale.sold);
    let left = order.quantity - closed;
    if record_sales {
        let change = OrderChange::Close {
            order_id: order.id.clone(),
            quantity: closed,
        };
        return (change, left, None);
    }
    let revert = RevertInfo {
        order_id: order.id.clone(),
        item_id: order.item_id.clone(),
        platinum: order.platinum,
        original_qty: order.quantity,
        new_qty: left,
        visible: order.visible,
        details: order.details.clone(),
    };
    let change = if left > 0 {
        OrderChange::Update {
            order_id: order.id.clone(),
            platinum: order.platinum,
            quantity: left,
            visible: order.visible,
        }
    } else {
        OrderChange::Delete {
            order_id: order.id.clone(),
        }
    };
    (change, left, Some(revert))
}

/// The change that undoes an automatic one: the quantity put back, or the
/// deleted order made again.
pub fn revert_change(revert: &RevertInfo) -> OrderChange {
    if revert.new_qty > 0 {
        OrderChange::Update {
            order_id: revert.order_id.clone(),
            platinum: revert.platinum,
            quantity: revert.original_qty,
            visible: revert.visible,
        }
    } else {
        OrderChange::Create {
            item_id: revert.item_id.clone(),
            platinum: revert.platinum,
            quantity: revert.original_qty,
            visible: revert.visible,
            details: revert.details.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::orders::Side;

    fn order(id: &str, name: &str, quantity: u32) -> MyOrder {
        MyOrder {
            id: id.into(),
            item_id: format!("item-{id}"),
            side: Side::Sell,
            platinum: 20,
            quantity,
            details: OrderDetails::default(),
            visible: true,
            name: name.into(),
            slug: None,
            riven: false,
        }
    }

    #[test]
    fn a_whispered_set_wins_one_copy() {
        let orders = [
            order("set", "Lex Prime Set", 2),
            order("bp", "Lex Prime Blueprint", 1),
        ];
        let offered = [
            ("Lex Prime Blueprint".to_string(), 1),
            ("Lex Prime Barrel".to_string(), 1),
        ];
        let matches = match_sale(&orders, Some("lex prime set"), &offered);
        assert_eq!(matches.len(), 1);
        assert_eq!((matches[0].order.id.as_str(), matches[0].sold), ("set", 1));

        // The buyer took something else than the set they asked for.
        let other = [("Serration (R0)".to_string(), 1)];
        assert!(match_sale(&orders, Some("Lex Prime Set"), &other).is_empty());
    }

    fn with_rank(order: MyOrder, rank: u32) -> MyOrder {
        let details = OrderDetails {
            rank: Some(rank),
            ..OrderDetails::default()
        };
        MyOrder { details, ..order }
    }

    /// The ids of the orders a sale of one `item` changes.
    fn changed(orders: &[MyOrder], item: &str) -> Vec<String> {
        match_sale(orders, None, &[(item.to_string(), 1)])
            .into_iter()
            .map(|m| m.order.id)
            .collect()
    }

    #[test]
    fn an_item_with_a_longer_or_shorter_name_is_another_item() {
        let ranked = |id: &str, name: &str, rank| with_rank(order(id, name, 1), rank);
        let orders = [ranked("plain", "Continuity", 0)];
        assert!(changed(&orders, "Primed Continuity (R0)").is_empty());
        let orders = [
            ranked("plain", "Continuity", 0),
            ranked("primed", "Primed Continuity", 10),
        ];
        assert_eq!(changed(&orders, "Primed Continuity (R10)"), ["primed"]);
        assert_eq!(changed(&orders, "Continuity (R0)"), ["plain"]);
    }

    #[test]
    fn only_the_rank_that_was_sold_changes() {
        let orders = [(5, "r5"), (0, "r0")]
            .map(|(rank, id)| with_rank(order(id, "Arcane Energize", 1), rank));
        assert_eq!(changed(&orders, "Arcane Energize (R0)"), ["r0"]);
        assert_eq!(changed(&orders, "Arcane Energize (R5)"), ["r5"]);
        assert!(changed(&orders, "Arcane Energize (R3)").is_empty());
        // A name without a rank does not say which of the two it was.
        assert!(changed(&orders, "Arcane Energize").is_empty());
    }

    #[test]
    fn only_the_refinement_that_was_sold_changes() {
        let orders = ["intact", "radiant"].map(|refinement| MyOrder {
            details: OrderDetails {
                subtype: Some(refinement.to_string()),
                ..OrderDetails::default()
            },
            ..order(refinement, "Axi A1 Relic", 1)
        });
        assert_eq!(changed(&orders, "Axi A1 Relic"), ["intact"]);
        assert_eq!(changed(&orders, "Axi A1 Relic [RADIANT]"), ["radiant"]);
    }

    #[test]
    fn a_veiled_riven_matches_without_its_note() {
        let one = order("a", "Rifle Riven Mod (Veiled)", 2);
        assert_eq!(
            changed(std::slice::from_ref(&one), "Rifle Riven Mod"),
            ["a"]
        );
        // Two orders for the same item: neither is known to be the one sold.
        let two = [one, order("b", "Rifle Riven Mod (Veiled)", 1)];
        assert!(changed(&two, "Rifle Riven Mod").is_empty());
    }

    #[test]
    fn traded_items_match_by_name_with_or_without_blueprint() {
        let orders = [
            order("a", "Ash Prime Systems Blueprint", 3),
            order("b", "Serration", 1),
        ];
        let offered = [
            ("Ash Prime Systems".to_string(), 2),
            ("serration".to_string(), 1),
            ("Vitality".to_string(), 1),
        ];
        let matches = match_sale(&orders, Some("Nothing listed"), &offered);
        let found: Vec<_> = matches
            .iter()
            .map(|m| (m.order.id.as_str(), m.sold))
            .collect();
        assert_eq!(found, vec![("a", 2), ("b", 1)]);
    }

    #[test]
    fn a_sale_lowers_or_deletes_the_order_and_can_be_undone() {
        let sale = |quantity, sold| SaleMatch {
            order: order("a", "Serration", quantity),
            sold,
            item_name: "Serration".into(),
        };
        let (change, left, revert) = sale_change(&sale(3, 1), false);
        assert_eq!(left, 2);
        assert!(matches!(change, OrderChange::Update { quantity: 2, .. }));
        let revert = revert.unwrap();
        assert!(matches!(
            revert_change(&revert),
            OrderChange::Update { quantity: 3, .. }
        ));

        let (change, left, revert) = sale_change(&sale(1, 4), false);
        assert_eq!(left, 0);
        assert!(matches!(change, OrderChange::Delete { .. }));
        assert!(matches!(
            revert_change(&revert.unwrap()),
            OrderChange::Create { quantity: 1, ref item_id, .. } if item_id == "item-a"
        ));
    }

    #[test]
    fn recording_sales_closes_the_order_without_undo() {
        let sale = SaleMatch {
            order: order("a", "Serration", 3),
            sold: 5,
            item_name: "Serration".into(),
        };
        let (change, left, revert) = sale_change(&sale, true);
        assert_eq!(
            change,
            OrderChange::Close {
                order_id: "a".into(),
                quantity: 3
            }
        );
        assert_eq!((left, revert), (0, None));
    }

    #[test]
    fn revert_info_keeps_the_frontend_field_names() {
        let revert = RevertInfo {
            order_id: "a".into(),
            item_id: "i".into(),
            platinum: 20,
            original_qty: 3,
            new_qty: 2,
            visible: true,
            details: OrderDetails {
                per_trade: Some(6),
                ..OrderDetails::default()
            },
        };
        let json = serde_json::to_value(&revert).unwrap();
        assert_eq!(
            (&json["originalQty"], &json["perTrade"]),
            (&3.into(), &6.into())
        );
        assert_eq!(serde_json::from_value::<RevertInfo>(json).unwrap(), revert);
    }

    #[test]
    fn a_sold_out_order_is_made_again_with_everything_it_had() {
        let details = OrderDetails {
            subtype: Some("radiant".into()),
            per_trade: Some(1),
            ..OrderDetails::default()
        };
        let sale = SaleMatch {
            order: MyOrder {
                details: details.clone(),
                ..order("a", "Axi A1 Relic", 1)
            },
            sold: 1,
            item_name: "Axi A1 Relic [RADIANT]".into(),
        };
        let (_, _, revert) = sale_change(&sale, false);
        assert!(matches!(
            revert_change(&revert.unwrap()),
            OrderChange::Create { details: again, .. } if again == details
        ));
    }
}
