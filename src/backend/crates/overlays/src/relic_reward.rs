//! Which rewards a Relic Reward card can be.
//!
//! EE.log names the relics loaded this mission; the catalogue knows what each
//! of them drops. That narrows the OCR candidates from thousands of items to
//! those rewards. When no relic is known, or when the catalogue was not
//! loaded yet, the caller uses the full reward list or a fallback built from
//! the item names.

use std::collections::HashMap;
use std::sync::Arc;

use hexdesk_catalogue::{RelicReward, WfcdItem};

/// The catalogue data the reward candidates are built from.
pub struct CatalogueView<'a> {
    pub items: &'a [WfcdItem],
    pub relic_rewards: &'a HashMap<String, Vec<RelicReward>>,
    pub blueprint_names: &'a HashMap<String, (String, Option<u32>)>,
}

/// The rewards a card can be, and why.
pub struct Candidates {
    /// (path, name) of every candidate reward.
    pub catalog: Arc<Vec<(String, String)>>,
    /// Where the candidates come from.
    pub from: &'static str,
    /// The relics the candidates were narrowed to, by name ("Neo R5
    /// Radiant"); empty when every reward is a candidate.
    pub relics: Vec<String>,
}

/// Narrows the rewards a card can be to those of the relics EE.log named this
/// mission; every reward when it named none or none of them is known.
pub fn candidates(
    catalogue: CatalogueView<'_>,
    session_relics: &[String],
    full_catalog: &Arc<Vec<(String, String)>>,
) -> Candidates {
    let every = |from| Candidates {
        catalog: Arc::clone(full_catalog),
        from,
        relics: Vec::new(),
    };
    if session_relics.is_empty() {
        return every("every reward: EE.log named no relic this mission");
    }
    let mut rewards: Vec<(String, String)> = session_relics
        .iter()
        .filter_map(|path| catalogue.relic_rewards.get(path.as_str()))
        .flat_map(|rewards| {
            rewards
                .iter()
                .map(|reward| (reward.unique_name.clone(), reward.name.clone()))
        })
        .filter(|(_, name)| !name.is_empty())
        .collect();
    if rewards.is_empty() {
        return every("every reward: no known rewards for the relics EE.log named");
    }
    rewards.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
    rewards.dedup_by(|a, b| !a.0.is_empty() && a.0 == b.0);
    let relics = session_relics
        .iter()
        .map(|path| {
            catalogue
                .items
                .iter()
                .find(|item| item.unique_name == *path)
                .map_or_else(|| path.clone(), |item| item.name.clone())
        })
        .collect();
    Candidates {
        catalog: Arc::new(rewards),
        from: "the relics EE.log named this mission",
        relics,
    }
}

/// A fallback OCR catalog for when the initial cache was empty at monitor
/// startup: every prime item and Forma, which are what relic rewards are.
pub fn fallback_catalog(catalogue: CatalogueView<'_>) -> Option<Arc<Vec<(String, String)>>> {
    let items = catalogue.items;
    if items.is_empty() {
        return None;
    }
    let blueprints = catalogue.blueprint_names;
    let excluded = [
        "Warframes",
        "Primary",
        "Secondary",
        "Melee",
        "Companion",
        "Sentinels",
        "Archwing",
        "Arch-Gun",
        "Arch-Melee",
        "Pets",
        "Robotic",
    ];
    let mut catalog: Vec<(String, String)> = items
        .iter()
        .filter(|item| {
            let name = item.name.to_lowercase();
            !excluded.contains(&item.category.as_str())
                && !name.ends_with("intact")
                && !name.ends_with("exceptional")
                && !name.ends_with("flawless")
                && !name.ends_with("radiant")
                && (name.contains("prime") || name.starts_with("forma"))
        })
        .map(|item| (item.unique_name.clone(), item.name.clone()))
        .collect();
    for (path, (name, _)) in blueprints.iter() {
        let lower = name.to_lowercase();
        if lower.contains("prime") || lower.starts_with("forma") {
            catalog.push((path.clone(), name.clone()));
        }
    }
    catalog.sort_by(|a, b| a.0.cmp(&b.0));
    catalog.dedup_by(|a, b| a.0 == b.0);
    (!catalog.is_empty()).then(|| Arc::new(catalog))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(name: &str, unique_name: &str, category: &str) -> WfcdItem {
        WfcdItem {
            name: name.to_string(),
            unique_name: unique_name.to_string(),
            category: category.to_string(),
            item_type: String::new(),
            product_category: String::new(),
            image_name: None,
            vaulted: None,
            ducats: None,
            mastery_req: None,
            omega_attenuation: None,
            fusion_limit: None,
            max_level_cap: None,
            tradable: None,
            masterable: None,
        }
    }

    #[test]
    fn no_session_relics_keeps_every_reward() {
        let full = Arc::new(vec![("a".to_string(), "A".to_string())]);
        let pick = candidates(
            CatalogueView {
                items: &[],
                relic_rewards: &HashMap::new(),
                blueprint_names: &HashMap::new(),
            },
            &[],
            &full,
        );
        assert_eq!(pick.catalog.len(), 1);
        assert_eq!(
            pick.from,
            "every reward: EE.log named no relic this mission"
        );
        assert!(pick.relics.is_empty());
    }

    #[test]
    fn the_named_relics_narrow_the_rewards_and_keep_their_names() {
        let relic = "/Lotus/Relic/A";
        let mut relic_rewards = HashMap::new();
        relic_rewards.insert(
            relic.to_string(),
            vec![
                RelicReward {
                    unique_name: "/Lotus/Reward/1".into(),
                    name: "Ash Prime Systems Blueprint".into(),
                    rarity: "Gold".into(),
                    image_name: None,
                },
                RelicReward {
                    unique_name: "/Lotus/Reward/2".into(),
                    name: "Forma Blueprint".into(),
                    rarity: "Silver".into(),
                    image_name: None,
                },
            ],
        );
        let items = [item("Neo R5", relic, "Relics")];
        let pick = candidates(
            CatalogueView {
                items: &items,
                relic_rewards: &relic_rewards,
                blueprint_names: &HashMap::new(),
            },
            &[relic.to_string()],
            &Arc::new(Vec::new()),
        );
        assert_eq!(pick.catalog.len(), 2);
        assert_eq!(pick.relics, ["Neo R5"]);
        assert_eq!(pick.from, "the relics EE.log named this mission");
    }

    #[test]
    fn the_fallback_keeps_prime_items_and_forma_only() {
        let items = [
            item("Ash Prime Systems Blueprint", "/a", "Prime"),
            item("Ash Prime", "/b", "Warframes"),
            item("Forma Blueprint", "/f", "Misc"),
            item("Neo R5 Intact", "/r", "Relics"),
            item("Orokin Catalyst", "/c", "Misc"),
        ];
        let catalog = fallback_catalog(CatalogueView {
            items: &items,
            relic_rewards: &HashMap::new(),
            blueprint_names: &HashMap::new(),
        })
        .unwrap();
        assert_eq!(
            catalog.as_slice(),
            &[
                ("/a".to_string(), "Ash Prime Systems Blueprint".to_string()),
                ("/f".to_string(), "Forma Blueprint".to_string()),
            ]
        );
    }
}
