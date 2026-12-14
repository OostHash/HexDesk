//! Public Export Plus `ExportChallenges.json`: the challenges of the mission
//! bounties.

use std::collections::HashMap;

use hexdesk_model::BountyChallenge;
use serde_json::Value;

use super::nightwave::fill;

/// The folders of the challenges of the Zariman, Cavia and Hex bounties. The
/// export has every challenge of the game; only these are kept.
const BOUNTY_FOLDERS: [&str; 3] = [
    "/Lotus/Types/Challenges/Zariman/",
    "/Lotus/Types/Challenges/EntratiLab/",
    "/Lotus/Types/Challenges/Vania/",
];

/// ExportChallenges × dict.en: challenge path → what it is called and asks
/// for. A challenge without a name or task in the dictionary is left out.
pub(crate) fn parse_bounty_challenges(
    challenges: Option<&Value>,
    dict: Option<&Value>,
) -> HashMap<String, BountyChallenge> {
    let (Some(challenges), Some(dict)) = (
        challenges.and_then(Value::as_object),
        dict.and_then(Value::as_object),
    ) else {
        return HashMap::new();
    };
    let text = |key: &Value| dict.get(key.as_str()?)?.as_str();
    challenges
        .iter()
        .filter(|(path, _)| BOUNTY_FOLDERS.iter().any(|f| path.starts_with(f)))
        .filter_map(|(path, entry)| {
            // The Hex put the name of the ally on a line above the task.
            let task = text(&entry["description"])?.trim().lines().last()?;
            let challenge = BountyChallenge {
                name: fill(text(&entry["name"])?, None),
                task: fill(task, entry["requiredCount"].as_u64()),
            };
            (!challenge.name.is_empty() && !challenge.task.is_empty())
                .then(|| (path.clone(), challenge))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn bounty_challenges_take_the_task_and_its_amount() {
        let challenges = json!({
            "/Lotus/Types/Challenges/Vania/VaniaHighKillHard": {
                "name": "/High_Name", "description": "/High_Desc", "requiredCount": 35,
            },
            "/Lotus/Types/Challenges/Zariman/NoText": { "name": "/Missing", "description": "/High_Desc" },
            "/Lotus/Types/Challenges/Titles/Other": { "name": "/High_Name", "description": "/High_Desc" },
        });
        let dict = json!({
            "/High_Name": "From On High",
            "/High_Desc": "|OPEN_COLOR||ALLY| Bounty|CLOSE_COLOR|\r\nKill |COUNT| enemies while above them",
        });
        assert_eq!(
            parse_bounty_challenges(Some(&challenges), Some(&dict)),
            HashMap::from([(
                "/Lotus/Types/Challenges/Vania/VaniaHighKillHard".to_string(),
                BountyChallenge {
                    name: "From On High".into(),
                    task: "Kill 35 enemies while above them".into(),
                }
            )])
        );
        assert!(parse_bounty_challenges(None, Some(&dict)).is_empty());
    }
}
