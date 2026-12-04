//! What a finished in-game sale does to the player's warframe.market sell
//! orders, and how to undo it.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// One of the player's own orders, as warframe.market lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MyOrder {
    pub id: String,
    /// warframe.market's item id; empty when the answer had none.
    pub item_id: String,
    pub rank: Option<u32>,
    pub sell: bool,
    pub platinum: u32,
    pub quantity: u32,
    pub visible: bool,
    /// The item's name as the player would know it.
    pub name: String,
}

/// The player's orders from the `data` of a warframe.market orders answer.
/// `names` gives the name of an item by warframe.market id, for orders that
/// carry no name of their own. Entries without an id are left out.
pub fn my_orders(data: &Value, names: &HashMap<String, String>) -> Vec<MyOrder> {
    let Some(list) = data.as_array() else {
        return Vec::new();
    };
    list.iter()
        .filter_map(|o| {
            let id = o["id"].as_str()?.to_string();
            let number = |key: &str| o[key].as_u64().and_then(|n| u32::try_from(n).ok());
            Some(MyOrder {
                item_id: o["itemId"].as_str().unwrap_or_default().to_string(),
                rank: number("rank"),
                sell: o["type"].as_str() == Some("sell"),
                platinum: number("platinum").unwrap_or(0),
                quantity: number("quantity").unwrap_or(0),
                visible: o["visible"].as_bool().unwrap_or(true),
                name: order_name(o, names),
                id,
            })
        })
        .collect()
}

/// "lex_prime_set" → "Lex Prime Set".
fn title_case(slug: &str) -> String {
    slug.split('_')
        .filter(|w| !w.is_empty())
        .map(|w| {
            let mut chars = w.chars();
            chars
                .next()
                .map(|c| c.to_uppercase().chain(chars).collect::<String>())
                .unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// The name from whichever field the answer filled, else the item's name
/// by id, else "—".
fn order_name(o: &Value, names: &HashMap<String, String>) -> String {
    let item = &o["item"];
    let text = |v: &Value| v.as_str().filter(|s| !s.is_empty()).map(str::to_string);
    text(&item["i18n"]["en"]["name"])
        .or_else(|| text(&item["en"]["item_name"]))
        .or_else(|| text(&item["urlName"]))
        .or_else(|| text(&item["url_name"]))
        .or_else(|| text(&item["slug"]).map(|s| title_case(&s)))
        .or_else(|| o["itemId"].as_str().and_then(|id| names.get(id)).cloned())
        .unwrap_or_else(|| "—".to_string())
}

/// A sell order a finished sale touches.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaleMatch {
    pub order: MyOrder,
    pub sold: u32,
    /// The item as the trade or whisper named it.
    pub item_name: String,
}

/// Which of the player's sell orders a finished sale touches. A full set
/// shows up in EE.log as its parts, so the item the buyer whispered for
/// wins, one copy of it. Otherwise each item traded away counts: an order
/// with the same name first, then one whose name contains it or is
/// contained in it.
pub fn match_sale(
    sell_orders: &[MyOrder],
    whispered: Option<&str>,
    offered: &[(String, i64)],
) -> Vec<SaleMatch> {
    let name = |o: &MyOrder| o.name.to_lowercase();
    if let Some(requested) = whispered.map(str::trim).filter(|s| !s.is_empty()) {
        let wanted = requested.to_lowercase();
        if let Some(order) = sell_orders.iter().find(|o| name(o) == wanted) {
            return vec![SaleMatch {
                order: order.clone(),
                sold: 1,
                item_name: requested.to_string(),
            }];
        }
    }
    offered
        .iter()
        .filter_map(|(item, qty)| {
            let lower = item.to_lowercase();
            let order = sell_orders.iter().find(|o| name(o) == lower).or_else(|| {
                sell_orders.iter().find(|o| {
                    let n = name(o);
                    n.contains(&lower) || lower.contains(&n)
                })
            })?;
            Some(SaleMatch {
                order: order.clone(),
                sold: u32::try_from(*qty).unwrap_or(0),
                item_name: item.clone(),
            })
        })
        .collect()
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mod_rank: Option<u32>,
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
        mod_rank: Option<u32>,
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
        mod_rank: order.rank,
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
            mod_rank: revert.mod_rank,
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn order(id: &str, name: &str, quantity: u32) -> MyOrder {
        MyOrder {
            id: id.into(),
            item_id: format!("item-{id}"),
            rank: None,
            sell: true,
            platinum: 20,
            quantity,
            visible: true,
            name: name.into(),
        }
    }

    #[test]
    fn orders_take_their_name_from_any_field() {
        let names = HashMap::from([("i3".to_string(), "Serration".to_string())]);
        let data = json!([
            {"id": "a", "itemId": "i1", "type": "sell", "platinum": 10, "quantity": 2, "visible": true,
             "item": {"i18n": {"en": {"name": "Lex Prime Set"}}}},
            {"id": "b", "itemId": "i2", "type": "buy", "platinum": 5, "quantity": 1, "visible": false, "rank": 3,
             "item": {"slug": "ash_prime_systems"}},
            {"id": "c", "itemId": "i3", "type": "sell", "platinum": 7, "quantity": 1},
            {"id": "d", "type": "sell"},
            {"itemId": "no-id"}
        ]);
        let orders = my_orders(&data, &names);
        let names: Vec<_> = orders.iter().map(|o| o.name.as_str()).collect();
        assert_eq!(
            names,
            vec!["Lex Prime Set", "Ash Prime Systems", "Serration", "—"]
        );
        assert!(!orders[1].sell);
        assert_eq!((orders[1].rank, orders[1].visible), (Some(3), false));
    }

    #[test]
    fn the_whispered_item_wins_one_copy() {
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
    }

    #[test]
    fn traded_items_match_by_name_then_by_part_of_it() {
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
            mod_rank: None,
        };
        let json = serde_json::to_value(&revert).unwrap();
        assert_eq!(json["originalQty"], 3);
        assert!(json.get("modRank").is_none());
    }
}
