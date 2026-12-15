//! The invasions, grouped the way the game lists them: one fight per planet
//! with its nodes.

use serde_json::{json, Value};

use crate::parse::{reward_paths, ws_faction, ws_ms};
use crate::Names;

/// How far one node is.
struct Fight {
    /// The part of the attacker, 0 to 1.
    share: f64,
    /// How much the fight takes in all.
    goal: f64,
}

/// `None` for an entry without a goal, which says nothing about the fight.
fn fight(invasion: &Value) -> Option<Fight> {
    let goal = invasion["Goal"].as_i64().filter(|goal| *goal > 0)? as f64;
    // Above 0 the attacker leads, below it the defender.
    let count = invasion["Count"].as_i64()? as f64 / goal;
    let share = if invasion["Faction"].as_str() == Some("FC_INFESTATION") {
        // Nobody fights for the Infestation: it starts with all and loses.
        1.0 + count
    } else {
        0.5 + 0.5 * count
    };
    Some(Fight {
        share: share.clamp(0.0, 1.0),
        goal,
    })
}

/// A share as a percentage with one decimal, as the game shows it.
fn percent(share: f64) -> f64 {
    (share * 1000.0).round() / 10.0
}

/// Whether a fight is over.
fn is_decided(invasion: &Value) -> bool {
    invasion["Completed"].as_bool().unwrap_or(false)
}

/// The part of a node's name in brackets: "Jupiter" of "Thebe (Jupiter)".
fn planet(node: &str) -> &str {
    node.rsplit_once('(')
        .and_then(|(_, planet)| planet.strip_suffix(')'))
        .unwrap_or(node)
}

/// The fights that still run, the one the attacker leads most first. The
/// worldstate links the nodes of one fight by their `ChainID`. A node that is
/// decided is left out, and a fight without other nodes with it.
pub(crate) fn invasions(raw: &Value, names: &Names) -> Vec<Value> {
    let mut chains: Vec<(&str, Vec<&Value>)> = Vec::new();
    for invasion in raw["Invasions"].as_array().into_iter().flatten() {
        let Some(id) = invasion["ChainID"]["$oid"]
            .as_str()
            .or_else(|| invasion["_id"]["$oid"].as_str())
        else {
            continue;
        };
        match chains.iter_mut().find(|(chain, _)| *chain == id) {
            Some((_, nodes)) => nodes.push(invasion),
            None => chains.push((id, vec![invasion])),
        }
    }
    let mut fights: Vec<(f64, Value)> = chains
        .into_iter()
        .filter_map(|(id, mut entries)| {
            // The first node names the whole; later ones can have a name of
            // their own, such as Phorid Manifestation.
            entries.sort_by_key(|invasion| ws_ms(&invasion["Activation"]));
            let first = *entries.first()?;
            let running: Vec<(&Value, Fight)> = entries
                .iter()
                .filter(|invasion| !is_decided(invasion))
                .filter_map(|invasion| Some((*invasion, fight(invasion)?)))
                .collect();
            let goal: f64 = running.iter().map(|(_, fight)| fight.goal).sum();
            if running.is_empty() {
                return None;
            }
            let share = running.iter().map(|(_, f)| f.share * f.goal).sum::<f64>() / goal;
            let name = |invasion: &Value| names.text(invasion["LocTag"].as_str().unwrap_or(""));
            let nodes: Vec<Value> = running
                .iter()
                .map(|(invasion, fight)| {
                    json!({
                        "id": invasion["_id"]["$oid"].as_str().unwrap_or(""),
                        "node": names.node_name(invasion["Node"].as_str().unwrap_or("")),
                        "name": name(invasion),
                        "share": percent(fight.share),
                    })
                })
                .collect();
            let node = names.node_name(first["Node"].as_str().unwrap_or(""));
            Some((
                share,
                json!({
                    "id": id,
                    "planet": planet(&node),
                    "name": name(first),
                    "attacker": ws_faction(first["Faction"].as_str().unwrap_or("")),
                    "defender": ws_faction(first["DefenderFaction"].as_str().unwrap_or("")),
                    "share": percent(share),
                    "nodes": nodes,
                }),
            ))
        })
        .collect();
    fights.sort_by(|a, b| b.0.total_cmp(&a.0));
    fights.into_iter().map(|(_, fight)| fight).collect()
}

/// The item path and amount of everything a reward gives.
type GivenItems = Vec<(String, u32)>;

/// What each node that still runs gives: the id of the node, with the item path
/// and amount of every reward of the attacker and of the defender.
pub fn invasion_rewards(raw: &Value) -> Vec<(String, GivenItems, GivenItems)> {
    raw["Invasions"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|invasion| !is_decided(invasion))
        .filter_map(|invasion| {
            Some((
                invasion["_id"]["$oid"].as_str()?.to_string(),
                reward_paths(&invasion["AttackerReward"]),
                reward_paths(&invasion["DefenderReward"]),
            ))
        })
        .collect()
}

/// How far the Balor Fomorian of the Grineer and the Razorback Armada of the
/// Corpus are built, 0 to 100. Null when the worldstate does not say.
pub(crate) fn construction(raw: &Value) -> Value {
    let built = |index: usize| {
        raw["ProjectPct"][index]
            .as_f64()
            .filter(|built| (0.0..=100.0).contains(built))
            .map(|built| percent(built / 100.0))
    };
    match (built(0), built(1)) {
        (Some(fomorian), Some(razorback)) => {
            json!({ "fomorian": fomorian, "razorback": razorback })
        }
        _ => Value::Null,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn invasion(id: &str, chain: &str, faction: &str, count: i64, goal: i64) -> Value {
        json!({
            "_id": { "$oid": id }, "ChainID": { "$oid": chain }, "Node": id,
            "Faction": faction, "DefenderFaction": "FC_CORPUS",
            "Count": count, "Goal": goal, "Completed": false,
            "LocTag": "/Lotus/Language/Menu/InfestedInvasionGeneric",
            "Activation": { "$date": { "$numberLong": "1000" } },
            "AttackerReward": [], "DefenderReward": {},
        })
    }

    fn listed(entries: Vec<Value>) -> Vec<Value> {
        let names = Names::new(
            &json!({
                "/Lotus/Language/Menu/InfestedInvasionGeneric": { "value": "Infested Outbreak" },
                "/Lotus/Language/Menu/InfestedInvasionBoss": { "value": "Phorid Manifestation" },
            }),
            &json!({
                "Thebe": { "value": "Thebe (Jupiter)" }, "Carpo": { "value": "Carpo (Jupiter)" },
                "Bode": { "value": "Bode (Ceres)" },
            }),
        );
        invasions(&json!({ "Invasions": entries }), &names)
    }

    fn share(faction: &str, count: i64, goal: i64) -> Value {
        listed(vec![invasion("Bode", "c", faction, count, goal)])[0]["share"].clone()
    }

    #[test]
    fn an_even_fight_is_at_half_and_the_infestation_starts_with_all() {
        assert_eq!(share("FC_CORPUS", 0, 41_000), 50.0);
        assert_eq!(share("FC_CORPUS", 3_518, 41_000), 54.3);
        assert_eq!(share("FC_GRINEER", -1_312, 48_000), 48.6);
        assert_eq!(share("FC_INFESTATION", 0, 36_000), 100.0);
        assert_eq!(share("FC_INFESTATION", -25_174, 36_000), 30.1);
        // The count can pass the goal shortly before the fight is closed.
        assert_eq!(share("FC_INFESTATION", -32_070, 32_000), 0.0);
        assert_eq!(share("FC_CORPUS", 50_000, 48_000), 100.0);
    }

    #[test]
    fn the_nodes_of_a_planet_are_one_fight() {
        let mut boss = invasion("Carpo", "jupiter", "FC_INFESTATION", -30_000, 30_000);
        boss["LocTag"] = "/Lotus/Language/Menu/InfestedInvasionBoss".into();
        boss["Activation"]["$date"]["$numberLong"] = "2000".into();
        let mut done = invasion("Decided", "jupiter", "FC_INFESTATION", -5, 5);
        done["Completed"] = true.into();
        let mut ended = invasion("Ended", "sedna", "FC_CORPUS", 5, 5);
        ended["Completed"] = true.into();
        let fights = listed(vec![
            boss,
            invasion("Thebe", "jupiter", "FC_INFESTATION", 0, 10_000),
            invasion("Bode", "ceres", "FC_CORPUS", 0, 41_000),
            done,
            ended,
        ]);
        let summary: Vec<_> = fights
            .iter()
            .map(|f| (f["planet"].clone(), f["name"].clone(), f["share"].clone()))
            .collect();
        assert_eq!(
            summary,
            [
                (json!("Ceres"), json!("Infested Outbreak"), json!(50.0)),
                // 10,000 of the 40,000 both nodes take.
                (json!("Jupiter"), json!("Infested Outbreak"), json!(25.0)),
            ]
        );
        let nodes: Vec<&Value> = fights[1]["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|node| &node["name"])
            .collect();
        assert_eq!(nodes, ["Infested Outbreak", "Phorid Manifestation"]);
    }

    #[test]
    fn the_rewards_of_both_sides_are_given_for_nodes_that_still_run() {
        let mut node = invasion("a", "c", "FC_GRINEER", 0, 10);
        node["AttackerReward"] =
            json!({ "countedItems": [{ "ItemType": "/Lotus/ChemComponent", "ItemCount": 3 }] });
        let mut decided = invasion("b", "c", "FC_GRINEER", 10, 10);
        decided["Completed"] = true.into();
        assert_eq!(
            invasion_rewards(&json!({ "Invasions": [node, decided] })),
            [(
                "a".to_string(),
                vec![("/Lotus/ChemComponent".to_string(), 3)],
                vec![]
            )]
        );
    }

    #[test]
    fn the_construction_needs_both_percentages() {
        let built = |values: Value| construction(&json!({ "ProjectPct": values }));
        assert_eq!(
            built(json!([57.42758302344119, 6.819779870815701, 0])),
            json!({ "fomorian": 57.4, "razorback": 6.8 })
        );
        for wrong in [
            json!([57.4]),
            json!([120, 5]),
            json!([-1, 5]),
            json!("57"),
            Value::Null,
        ] {
            assert_eq!(built(wrong.clone()), Value::Null, "{wrong}");
        }
    }

    #[test]
    fn an_entry_without_a_goal_is_left_out() {
        assert!(listed(vec![invasion("Bode", "c", "FC_CORPUS", 5, 0)]).is_empty());
        assert!(listed(vec![json!({ "Node": "Bode" })]).is_empty());
    }
}
