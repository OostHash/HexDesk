//! The relics the Relics screen lists, with their rewards resolved to
//! catalogue items by identity.

use std::collections::HashMap;

use crate::types::{RecipeComponent, RelicReward, WfcdItem};

/// Refinements in the order they end a relic's display name, Intact first.
const REFINEMENTS: [&str; 4] = ["Intact", "Exceptional", "Flawless", "Radiant"];

/// The chance of one reward of `rarity` at a refinement (0 Intact to 3
/// Radiant), as the game rolls relic rewards. The rarity is "Common",
/// "Uncommon" or "Rare", or the game's "Bronze", "Silver" or "Gold"; any
/// other rarity or refinement has no chance.
pub fn drop_rate(rarity: &str, refinement: usize) -> f64 {
    let rates: [f64; 4] = match rarity {
        "Common" | "Bronze" => [0.2533, 0.2333, 0.2, 0.1667],
        "Uncommon" | "Silver" => [0.11, 0.13, 0.17, 0.2],
        "Rare" | "Gold" => [0.02, 0.04, 0.06, 0.1],
        _ => return 0.0,
    };
    rates.get(refinement).copied().unwrap_or(0.0)
}

/// One relic with its unique names per refinement and its rewards.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Relic {
    /// The Intact relic's unique name.
    pub unique_name: String,
    /// "Lith", "Meso", "Neo", "Axi" or "Requiem".
    pub tier: String,
    /// The name after the tier: "A1".
    pub relic_name: String,
    /// "Lith A1".
    pub full_name: String,
    pub vaulted: Option<bool>,
    /// The unique name of each refinement, in [`REFINEMENTS`] order; `None`
    /// where the catalogue lacks one.
    pub refinements: [Option<String>; 4],
    /// The rewards, Common first, Rare last.
    pub rewards: Vec<Reward>,
}

/// One reward of a relic.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Reward {
    pub unique_name: String,
    /// The name the relic gives the reward ("2X Forma Blueprint").
    pub item_name: String,
    /// "Common", "Uncommon" or "Rare".
    pub rarity: &'static str,
    pub ducats: Option<u32>,
    /// For a blueprint: the unique name of what it crafts.
    pub builds: Option<String>,
    /// The prime item the reward is a part of, such as Braton Prime for
    /// Braton Prime Stock.
    pub parent: Option<String>,
}

/// Every relic the catalogue knows, by full name.
pub fn relic_list(
    items: &[WfcdItem],
    relic_rewards: &HashMap<String, Vec<RelicReward>>,
    recipes: &HashMap<String, Vec<RecipeComponent>>,
) -> Vec<Relic> {
    let by_unique: HashMap<&str, &WfcdItem> =
        items.iter().map(|i| (i.unique_name.as_str(), i)).collect();
    let relic_by_name: HashMap<&str, &WfcdItem> = items
        .iter()
        .filter(|i| i.category == "Relics")
        .map(|i| (i.name.as_str(), i))
        .collect();
    let links = RecipeLinks::new(recipes);

    let mut relics: Vec<Relic> = items
        .iter()
        .filter(|i| i.category == "Relics")
        .filter_map(|intact| {
            let full_name = intact.name.strip_suffix(" Intact")?;
            let (tier, relic_name) = full_name.split_once(' ')?;
            let rewards = relic_rewards
                .get(&intact.unique_name)
                .or_else(|| relic_rewards.get(&intact.name))?;
            let refinements = REFINEMENTS.map(|r| {
                relic_by_name
                    .get(format!("{full_name} {r}").as_str())
                    .map(|i| i.unique_name.clone())
            });
            Some(Relic {
                unique_name: intact.unique_name.clone(),
                tier: tier.to_string(),
                relic_name: relic_name.to_string(),
                full_name: full_name.to_string(),
                vaulted: intact.vaulted,
                refinements,
                rewards: rewards
                    .iter()
                    .map(|r| reward(r, &by_unique, &links))
                    .collect(),
            })
        })
        .collect();
    relics.sort_by(|a, b| a.full_name.cmp(&b.full_name));
    relics
}

fn reward(r: &RelicReward, by_unique: &HashMap<&str, &WfcdItem>, links: &RecipeLinks) -> Reward {
    let item = by_unique.get(r.unique_name.as_str());
    let parent = links
        .top
        .get(r.unique_name.as_str())
        .and_then(|p| by_unique.get(p))
        .filter(|p| p.name.contains(" Prime"));
    Reward {
        unique_name: r.unique_name.clone(),
        item_name: r.name.clone(),
        rarity: match r.rarity.as_str() {
            "Silver" => "Uncommon",
            "Gold" => "Rare",
            _ => "Common",
        },
        ducats: item.and_then(|i| i.ducats),
        builds: links
            .builds
            .get(r.unique_name.as_str())
            .map(|s| s.to_string()),
        parent: parent.map(|p| p.unique_name.clone()),
    }
}

/// What the recipe trees say about each unique name in them.
struct RecipeLinks<'a> {
    /// blueprint → what it crafts.
    builds: HashMap<&'a str, &'a str>,
    /// any node → the item at the top of its recipe tree.
    top: HashMap<&'a str, &'a str>,
}

impl<'a> RecipeLinks<'a> {
    fn new(recipes: &'a HashMap<String, Vec<RecipeComponent>>) -> Self {
        let mut links = RecipeLinks {
            builds: HashMap::new(),
            top: HashMap::new(),
        };
        // Sorted, so a part listed under two items always gets the same parent.
        let mut tops: Vec<(&String, &Vec<RecipeComponent>)> = recipes.iter().collect();
        tops.sort_by(|a, b| a.0.cmp(b.0));
        for (top, components) in tops {
            links.walk(top, top, components);
        }
        links
    }

    fn walk(&mut self, top: &'a str, node: &'a str, components: &'a [RecipeComponent]) {
        for c in components {
            self.top.entry(&c.unique_name).or_insert(top);
            if c.unique_name.ends_with("Blueprint") && c.components.is_empty() {
                self.builds.entry(&c.unique_name).or_insert(node);
            }
            self.walk(top, &c.unique_name, &c.components);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(unique: &str, name: &str, category: &str) -> WfcdItem {
        WfcdItem {
            name: name.into(),
            unique_name: unique.into(),
            category: category.into(),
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

    fn node(unique: &str, components: Vec<RecipeComponent>) -> RecipeComponent {
        RecipeComponent {
            unique_name: unique.into(),
            name: unique.into(),
            count: 1,
            result_count: 1,
            components,
        }
    }

    #[test]
    fn rewards_resolve_to_items_their_builds_and_their_prime_parent() {
        let mut stock_bp = item("/Bp/BratonPrimeStock", "Braton Prime Stock", "Parts");
        stock_bp.ducats = Some(15);
        let braton = item("/W/BratonPrime", "Braton Prime", "Primary");
        let items = vec![
            item("/R/LithB1Bronze", "Lith B1 Intact", "Relics"),
            item("/R/LithB1Platinum", "Lith B1 Radiant", "Relics"),
            stock_bp,
            braton,
            item(
                "/Bp/BratonPrimeBlueprint",
                "Braton Prime Blueprint",
                "Blueprints",
            ),
            item("/Bp/FormaBlueprint", "Forma Blueprint", "Blueprints"),
        ];
        let reward = |u: &str, n: &str, r: &str| RelicReward {
            unique_name: u.into(),
            name: n.into(),
            rarity: r.into(),
            image_name: None,
        };
        let rewards = HashMap::from([(
            "/R/LithB1Bronze".to_string(),
            vec![
                reward("/Bp/FormaBlueprint", "2X Forma Blueprint", "Bronze"),
                reward("/Bp/BratonPrimeStock", "Braton Prime Stock", "Silver"),
                reward("/Bp/BratonPrimeBlueprint", "Braton Prime Blueprint", "Gold"),
            ],
        )]);
        let recipes = HashMap::from([
            (
                "/W/BratonPrime".to_string(),
                vec![
                    node("/Bp/BratonPrimeBlueprint", vec![]),
                    node("/Bp/BratonPrimeStock", vec![]),
                ],
            ),
            (
                "/Forma".to_string(),
                vec![node("/Bp/FormaBlueprint", vec![])],
            ),
        ]);

        let relics = relic_list(&items, &rewards, &recipes);
        assert_eq!(relics.len(), 1);
        let lith = &relics[0];
        assert_eq!(
            (lith.tier.as_str(), lith.relic_name.as_str()),
            ("Lith", "B1")
        );
        assert_eq!(lith.refinements[0].as_deref(), Some("/R/LithB1Bronze"));
        assert_eq!(lith.refinements[1], None);
        assert_eq!(lith.refinements[3].as_deref(), Some("/R/LithB1Platinum"));

        let [forma, stock, blueprint] = &lith.rewards[..] else {
            panic!("three rewards")
        };
        assert_eq!(forma.rarity, "Common");
        assert_eq!(forma.parent, None, "Forma is no prime part");
        assert_eq!(forma.builds.as_deref(), Some("/Forma"));
        assert_eq!(stock.ducats, Some(15));
        assert_eq!(stock.parent.as_deref(), Some("/W/BratonPrime"));
        assert_eq!(blueprint.rarity, "Rare");
        assert_eq!(blueprint.builds.as_deref(), Some("/W/BratonPrime"));
    }
}
