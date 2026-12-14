//! What each stage of a bounty can give.

use std::collections::HashMap;

use hexdesk_catalogue::TableReward;
use serde::Serialize;

/// The parts of a bounty's reward table, named as in the official drop tables.
const STAGES: [&str; 4] = [
    "Stage 1",
    "Stage 2, Stage 3 of 4, and Stage 3 of 5",
    "Stage 4 of 5",
    "Final Stage",
];
/// The part that only a bounty with five stages reaches.
const FIVE_STAGES_ONLY: usize = 2;

/// The rewards of one part of a bounty's reward table.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BountyStage {
    pub name: String,
    pub rewards: Vec<TableReward>,
}

/// The rewards per stage of a bounty with the reward table `table` of `tables`
/// and `stages` stages, 0 when that is not known. `None` when the table is not
/// known.
pub fn bounty_rewards(
    tables: &HashMap<String, Vec<Vec<TableReward>>>,
    table: &str,
    stages: usize,
) -> Option<Vec<BountyStage>> {
    let parts = tables.get(table)?;
    let named = parts.len() == STAGES.len();
    let rewards = parts
        .iter()
        .enumerate()
        .filter(|(index, _)| !named || *index != FIVE_STAGES_ONLY || stages == 0 || stages >= 5)
        .map(|(index, rewards)| BountyStage {
            name: if named {
                STAGES[index].to_string()
            } else {
                format!("Stage {}", index + 1)
            },
            rewards: rewards.clone(),
        })
        .collect();
    Some(rewards)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reward(name: &str) -> TableReward {
        TableReward {
            unique_name: format!("/{name}"),
            name: name.to_string(),
            category: None,
            count: 1,
            chance: 1.0,
        }
    }

    /// The stages of a bounty whose table has these parts, by name.
    fn stages(parts: &[&str], count: usize) -> Vec<(String, String)> {
        let parts = parts.iter().map(|name| vec![reward(name)]).collect();
        let tables = HashMap::from([("/Table".to_string(), parts)]);
        bounty_rewards(&tables, "/Table", count)
            .expect("the table is known")
            .into_iter()
            .map(|stage| (stage.name, stage.rewards[0].name.clone()))
            .collect()
    }

    #[test]
    fn stages_are_named_as_in_the_official_drop_tables() {
        let parts = ["a", "b", "c", "d"];
        let all = stages(&parts, 5);
        assert_eq!(
            all,
            [
                ("Stage 1".into(), "a".into()),
                ("Stage 2, Stage 3 of 4, and Stage 3 of 5".into(), "b".into()),
                ("Stage 4 of 5".into(), "c".into()),
                ("Final Stage".into(), "d".into()),
            ]
        );
        assert_eq!(stages(&parts, 0), all);
    }

    #[test]
    fn a_shorter_bounty_has_no_fourth_of_five_stages() {
        for count in [3, 4] {
            let names: Vec<_> = stages(&["a", "b", "c", "d"], count)
                .into_iter()
                .map(|(_, reward)| reward)
                .collect();
            assert_eq!(names, ["a", "b", "d"], "{count} stages");
        }
    }

    #[test]
    fn another_table_numbers_its_stages_and_an_unknown_one_has_none() {
        assert_eq!(
            stages(&["a", "b"], 2),
            [
                ("Stage 1".to_string(), "a".to_string()),
                ("Stage 2".to_string(), "b".to_string())
            ]
        );
        assert_eq!(bounty_rewards(&HashMap::new(), "/Table", 3), None);
    }
}
