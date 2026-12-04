//! Which Relic Reward card the overlay marks as the one to pick, and what
//! each card's set is worth in platinum, from the prices known so far.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::sets::RewardCard;

/// What the player wants most from a relic reward.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RewardPriority {
    /// The part the player still needs most.
    Completion,
    /// The most platinum still missing from the reward's set.
    SetPlat,
    /// The most platinum for the reward itself.
    Plat,
    /// The most ducats.
    Ducat,
}

/// Platinum of a reward's set, from the part prices known so far.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct SetPlatinum {
    /// The parts the player does not have enough of yet.
    pub missing: u32,
    /// Every part the set needs.
    pub total: u32,
}

/// The pick and each card's set platinum.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RewardPick {
    /// The card to pick, by index; `None` when no card scores above 0.
    pub best: Option<usize>,
    /// Per card, its set's platinum; `None` for a card that is not part of
    /// a set.
    pub sets: Vec<Option<SetPlatinum>>,
}

/// The set platinum of `card`, counting only parts with a known price.
pub fn set_platinum(card: &RewardCard, prices: &HashMap<String, u32>) -> Option<SetPlatinum> {
    card.set_name.as_ref()?;
    let parts = card.parts.as_ref()?;
    let mut sum = SetPlatinum::default();
    for part in parts {
        let Some(&plat) = prices.get(&part.name) else {
            continue;
        };
        sum.total += plat * part.needed;
        let owned = u32::try_from(part.owned.total.max(0)).unwrap_or(u32::MAX);
        sum.missing += plat * part.needed.saturating_sub(owned);
    }
    Some(sum)
}

/// "Rhino Prime Chassis Blueprint" in set "Rhino Prime" is "Chassis
/// Blueprint".
fn short_name<'a>(name: &'a str, set_name: &str) -> &'a str {
    name.strip_prefix(set_name)
        .and_then(|rest| rest.strip_prefix(' '))
        .unwrap_or(name)
}

/// How much `card` is worth picking for `priority`; the highest score above
/// 0 wins, and a part the player has enough of scores below 0.
fn score(
    card: &RewardCard,
    set: Option<SetPlatinum>,
    prices: &HashMap<String, u32>,
    priority: RewardPriority,
) -> i64 {
    let plat = prices.get(&card.name).copied();
    let plat_score = i64::from(plat.unwrap_or(0));
    match priority {
        RewardPriority::Plat => plat_score,
        RewardPriority::Ducat => i64::from(card.ducats.unwrap_or(0)),
        RewardPriority::SetPlat => set.map_or(plat_score, |s| i64::from(s.missing)),
        RewardPriority::Completion => {
            let (Some(parts), Some(set_name)) = (&card.parts, &card.set_name) else {
                return plat_score;
            };
            let own = short_name(&card.name, set_name);
            let Some(this) = parts.iter().find(|p| short_name(&p.name, set_name) == own) else {
                return 0;
            };
            let short = |p: &crate::sets::SetPart| (i64::from(p.needed) - p.owned.total).max(0);
            let still_need = i64::from(this.needed) - this.owned.total;
            if still_need <= 0 {
                return -1;
            }
            still_need * 100 - parts.iter().map(short).sum::<i64>()
        }
    }
}

/// The card to pick for `priority` and each card's set platinum. Of equal
/// scores the first card wins.
pub fn reward_pick(
    cards: &[RewardCard],
    prices: &HashMap<String, u32>,
    priority: RewardPriority,
) -> RewardPick {
    let sets: Vec<Option<SetPlatinum>> = cards.iter().map(|c| set_platinum(c, prices)).collect();
    let mut best = None;
    let mut best_score = 0;
    for (i, card) in cards.iter().enumerate() {
        let s = score(card, sets[i], prices, priority);
        if s > best_score {
            best = Some(i);
            best_score = s;
        }
    }
    RewardPick { best, sets }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inventory::Count;
    use crate::sets::SetPart;

    fn part(name: &str, needed: u32, owned: i64) -> SetPart {
        SetPart {
            path: format!("/{name}"),
            name: name.into(),
            needed,
            owned: Count {
                total: owned,
                from: Vec::new(),
            },
            complete: owned >= i64::from(needed),
            ducats: None,
        }
    }

    fn card(name: &str, ducats: u32, set: Option<(&str, Vec<SetPart>)>) -> RewardCard {
        let (set_name, parts) = match set {
            Some((set_name, parts)) => (Some(set_name.to_string()), Some(parts)),
            None => (None, None),
        };
        RewardCard {
            path: format!("/{name}"),
            name: name.into(),
            unknown: false,
            category: None,
            vaulted: None,
            ducats: Some(ducats),
            set_name,
            parts,
            built: None,
            complete_sets: None,
            complete_parts: None,
        }
    }

    fn prices(list: &[(&str, u32)]) -> HashMap<String, u32> {
        list.iter().map(|(n, p)| ((*n).to_string(), *p)).collect()
    }

    /// The example of Settings → Overlays → Show.
    fn preview() -> (Vec<RewardCard>, HashMap<String, u32>) {
        let rhino = vec![
            part("Rhino Prime Blueprint", 1, 0),
            part("Rhino Prime Chassis Blueprint", 1, 1),
            part("Rhino Prime Neuroptics Blueprint", 1, 0),
            part("Rhino Prime Systems Blueprint", 1, 1),
        ];
        let nyx = vec![
            part("Nyx Prime Blueprint", 1, 1),
            part("Nyx Prime Chassis Blueprint", 1, 1),
            part("Nyx Prime Neuroptics Blueprint", 1, 1),
            part("Nyx Prime Systems Blueprint", 1, 1),
        ];
        let glaive = vec![
            part("Glaive Prime Blueprint", 1, 1),
            part("Glaive Prime Blade", 1, 0),
            part("Glaive Prime Disc", 2, 1),
        ];
        let cards = vec![
            card("Rhino Prime Blueprint", 100, Some(("Rhino Prime", rhino))),
            card(
                "Nyx Prime Neuroptics Blueprint",
                100,
                Some(("Nyx Prime", nyx)),
            ),
            card("Glaive Prime Disc", 45, Some(("Glaive Prime", glaive))),
            card("Spira Prime Pouch", 100, None),
        ];
        let prices = prices(&[
            ("Rhino Prime Blueprint", 20),
            ("Rhino Prime Chassis Blueprint", 9),
            ("Rhino Prime Neuroptics Blueprint", 12),
            ("Rhino Prime Systems Blueprint", 7),
            ("Nyx Prime Blueprint", 9),
            ("Nyx Prime Chassis Blueprint", 9),
            ("Nyx Prime Neuroptics Blueprint", 30),
            ("Nyx Prime Systems Blueprint", 8),
            ("Glaive Prime Blueprint", 6),
            ("Glaive Prime Blade", 12),
            ("Glaive Prime Disc", 9),
            ("Spira Prime Pouch", 35),
        ]);
        (cards, prices)
    }

    #[test]
    fn set_platinum_counts_known_prices_only() {
        let c = card(
            "A",
            0,
            Some(("Set", vec![part("A", 2, 1), part("B", 1, 0)])),
        );
        assert_eq!(
            set_platinum(&c, &prices(&[("A", 10)])),
            Some(SetPlatinum {
                missing: 10,
                total: 20
            })
        );
        assert_eq!(set_platinum(&card("Lone", 0, None), &HashMap::new()), None);
    }

    #[test]
    fn the_pick_follows_the_priority() {
        let (cards, prices) = preview();
        let best = |priority| reward_pick(&cards, &prices, priority).best;
        assert_eq!(best(RewardPriority::Completion), Some(0));
        assert_eq!(best(RewardPriority::SetPlat), Some(3));
        assert_eq!(best(RewardPriority::Plat), Some(3));
        assert_eq!(
            best(RewardPriority::Ducat),
            Some(0),
            "the first of equal ducats"
        );
        let sets = reward_pick(&cards, &prices, RewardPriority::Plat).sets;
        assert_eq!(
            sets[0],
            Some(SetPlatinum {
                missing: 32,
                total: 48
            })
        );
        assert_eq!(sets[1].map(|s| s.missing), Some(0));
        assert_eq!(
            sets[2],
            Some(SetPlatinum {
                missing: 21,
                total: 36
            })
        );
        assert_eq!(sets[3], None);
    }

    #[test]
    fn completion_skips_a_part_the_player_has_enough_of() {
        let (cards, prices) = preview();
        let only_nyx = &cards[1..2];
        assert_eq!(
            reward_pick(only_nyx, &prices, RewardPriority::Completion).best,
            None
        );
    }

    #[test]
    fn nothing_is_picked_when_no_card_scores_above_zero() {
        let cards = [card("X", 0, None), card("Y", 0, None)];
        assert_eq!(
            reward_pick(&cards, &prices(&[("Y", 0)]), RewardPriority::Plat).best,
            None
        );
    }
}
