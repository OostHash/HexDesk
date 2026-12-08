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
    hexdesk_data::vendor_stores(
        &state.catalogue.current(),
        &holdings,
        &player.standing,
        jiff::Timestamp::now().as_millisecond(),
        rotating_stock(
            &state.worldstate.traders(),
            schedule,
            &state.worldstate.names(),
        ),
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
        let remembered = memory.get(trader)?;
        let now = schedule(trader).unwrap_or_else(|| TraderSchedule {
            activation_ms: remembered.activation_ms,
            expiry_ms: remembered.expiry_ms,
            node: remembered.node.clone(),
        });
        Some(RotatingStock {
            id: id.to_string(),
            name: name.to_string(),
            visit: VendorVisit {
                activation_ms: now.activation_ms,
                expiry_ms: now.expiry_ms,
                location: names.node_name(&now.node),
                offers_seen: remembered.seen,
                offers_current: remembered.activation_ms == now.activation_ms,
            },
            offers: remembered
                .offers
                .iter()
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
        let stock = rotating_stock(&memory(), |_| Some(next.clone()), &Names::default());
        assert_eq!(stock.len(), 1, "Varzia has nothing remembered");
        let visit = &stock[0].visit;
        assert_eq!((visit.activation_ms, visit.expiry_ms), (5_000, 6_000));
        assert!(!visit.offers_current, "the offers are from the last visit");
        assert_eq!(visit.offers_seen, 7);
        assert_eq!(
            stock[0].offers[0].prices,
            [(hexdesk_worldstate::DUCATS.to_string(), 300)]
        );
    }

    #[test]
    fn without_a_worldstate_the_remembered_visit_is_shown() {
        let stock = rotating_stock(&memory(), |_| None, &Names::default());
        let visit = &stock[0].visit;
        assert_eq!((visit.activation_ms, visit.expiry_ms), (1_000, 2_000));
        assert!(visit.offers_current);
    }
}
