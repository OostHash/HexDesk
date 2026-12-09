//! Store commands: the syndicate stores, dojo research labs and vendors,
//! built by `hexdesk-data` from the catalogue, what the player owns, the
//! player's standing and the trader offers the worldstate gave.

use hexdesk_data::{RotatingOffer, RotatingStock, Store, VendorStore, VendorVisit};
use hexdesk_worldstate::{Names, Trader, TraderMemory, TraderSchedule};
use tauri::State;

use crate::app::state::AppState;

#[tauri::command]
pub(crate) fn get_syndicate_stores(state: State<AppState>) -> Vec<Store> {
    let holdings = crate::commands::items::holdings(&state);
    let player = state.inventory.player();
    hexdesk_data::syndicate_stores(
        &state.catalogue.current(),
        &holdings,
        &player.standing,
        jiff::Timestamp::now().as_millisecond(),
    )
}

#[tauri::command]
pub(crate) fn get_research_lab_stores(state: State<AppState>) -> Vec<Store> {
    let holdings = crate::commands::items::holdings(&state);
    hexdesk_data::research_lab_stores(&state.catalogue.current(), &holdings)
}

#[tauri::command]
pub(crate) fn get_vendor_stores(state: State<AppState>) -> Vec<VendorStore> {
    let holdings = crate::commands::items::holdings(&state);
    let player = state.inventory.player();
    let raw = state.worldstate.raw();
    let schedule = |trader| {
        raw.as_deref()
            .and_then(|raw| hexdesk_worldstate::schedule(raw, trader))
    };
    let now = jiff::Timestamp::now().as_millisecond();
    hexdesk_data::vendor_stores(
        &state.catalogue.current(),
        &holdings,
        &player.standing,
        now,
        rotating_stock(
            &state.worldstate.traders(),
            schedule,
            &state.worldstate.names(),
        ),
        raw.as_deref()
            .and_then(|raw| hexdesk_worldstate::active_nightwave_tag(raw, now)),
    )
}

/// The remembered trader offers, with the visit the live worldstate lists.
/// Before the first worldstate, the remembered visit's own dates are used.
fn rotating_stock(
    memory: &TraderMemory,
    schedule: impl Fn(Trader) -> Option<TraderSchedule>,
    names: &Names,
) -> Vec<RotatingStock> {
    [
        (Trader::Baro, "baro", "Baro Ki'Teer"),
        (Trader::Varzia, "varzia", "Varzia"),
    ]
    .into_iter()
    .filter_map(|(trader, id, name)| {
        let remembered = memory.get(trader);
        let now = schedule(trader).or_else(|| {
            remembered.map(|visit| TraderSchedule {
                activation_ms: visit.activation_ms,
                expiry_ms: visit.expiry_ms,
                node: visit.node.clone(),
            })
        })?;
        Some(RotatingStock {
            id: id.to_string(),
            name: name.to_string(),
            visit: VendorVisit {
                activation_ms: now.activation_ms,
                expiry_ms: now.expiry_ms,
                location: if trader == Trader::Varzia && now.node == "TradeHUB1" {
                    "Maroo's Bazaar (Mars)".to_string()
                } else {
                    names.node_name(&now.node)
                },
                offers_seen: remembered.map(|visit| visit.seen),
                offers_current: remembered
                    .is_some_and(|visit| visit.activation_ms == now.activation_ms),
            },
            offers: remembered
                .into_iter()
                .flat_map(|visit| &visit.offers)
                .map(|offer| RotatingOffer {
                    unique_name: offer.unique_name.clone(),
                    prices: offer
                        .prices
                        .iter()
                        .map(|price| (price.currency.clone(), price.amount))
                        .collect(),
                })
                .collect(),
        })
    })
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use hexdesk_worldstate::{TraderOffer, TraderPrice, TraderVisit};

    fn memory() -> TraderMemory {
        TraderMemory {
            baro: Some(TraderVisit {
                trader: Trader::Baro,
                activation_ms: 1_000,
                expiry_ms: 2_000,
                node: "MercuryHUB".into(),
                offers: vec![TraderOffer {
                    unique_name: "/Lotus/A".into(),
                    prices: vec![TraderPrice {
                        currency: hexdesk_worldstate::DUCATS.into(),
                        amount: 300,
                    }],
                }],
                seen: 7,
            }),
            varzia: None,
        }
    }

    #[test]
    fn remembered_offers_carry_the_next_visit_of_the_live_worldstate() {
        let next = TraderSchedule {
            activation_ms: 5_000,
            expiry_ms: 6_000,
            node: "EarthHUB".into(),
        };
        let stock = rotating_stock(
            &memory(),
            |trader| (trader == Trader::Baro).then(|| next.clone()),
            &Names::default(),
        );
        assert_eq!(stock.len(), 1, "Varzia has nothing remembered");
        let visit = &stock[0].visit;
        assert_eq!((visit.activation_ms, visit.expiry_ms), (5_000, 6_000));
        assert!(!visit.offers_current, "the offers are from the last visit");
        assert_eq!(visit.offers_seen, Some(7));
        assert_eq!(
            stock[0].offers[0].prices,
            [(hexdesk_worldstate::DUCATS.to_string(), 300)]
        );
    }

    #[test]
    fn varzias_location_is_available_before_her_stock_is_known() {
        let schedule = TraderSchedule {
            activation_ms: 5_000,
            expiry_ms: 6_000,
            node: "TradeHUB1".into(),
        };
        let shops = rotating_stock(
            &TraderMemory::default(),
            |trader| (trader == Trader::Varzia).then(|| schedule.clone()),
            &Names::default(),
        );
        let varzia = &shops[0];
        assert_eq!(varzia.visit.location, "Maroo's Bazaar (Mars)");
        assert_eq!(varzia.visit.offers_seen, None);
        assert!(varzia.offers.is_empty());
    }

    #[test]
    fn without_a_worldstate_the_remembered_visit_is_shown() {
        let stock = rotating_stock(&memory(), |_| None, &Names::default());
        let visit = &stock[0].visit;
        assert_eq!((visit.activation_ms, visit.expiry_ms), (1_000, 2_000));
        assert!(visit.offers_current);
    }
}
