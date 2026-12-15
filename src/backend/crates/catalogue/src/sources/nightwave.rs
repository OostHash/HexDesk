//! Public Export Plus: the Nightwave challenges.

use std::collections::HashMap;

use hexdesk_model::NightwaveChallenge;
use serde_json::Value;

/// ExportNightwave × dict.en: challenge path → what it is called, asks for
/// and gives. A challenge without a name or task in the dictionary is left out.
pub(crate) fn parse_challenges(
    nightwave: Option<&Value>,
    dict: Option<&Value>,
) -> HashMap<String, NightwaveChallenge> {
    let (Some(challenges), Some(dict)) = (
        nightwave.and_then(|v| v["challenges"].as_object()),
        dict.and_then(Value::as_object),
    ) else {
        return HashMap::new();
    };
    let text = |key: &Value| Some(dict.get(key.as_str()?)?.as_str()?.trim());
    challenges
        .iter()
        .filter_map(|(path, entry)| {
            let challenge = NightwaveChallenge {
                name: fill(text(&entry["name"])?, None),
                task: fill(text(&entry["description"])?, entry["required"].as_u64()),
                standing: u32::try_from(entry["standing"].as_u64()?).ok()?,
                required: entry["required"]
                    .as_u64()
                    .and_then(|n| u32::try_from(n).ok())
                    .filter(|n| *n > 0),
            };
            (!challenge.name.is_empty() && !challenge.task.is_empty())
                .then(|| (path.clone(), challenge))
        })
        .collect()
}

/// `text` with the amount in place of `|COUNT|`, and without the other
/// placeholders (`|NAME|`) and icon tags (`<DT_FIRE>`).
pub(super) fn fill(text: &str, count: Option<u64>) -> String {
    let mut out = match count {
        Some(count) => text.replace("|COUNT|", &count.to_string()),
        None => text.to_string(),
    };
    for (open, close) in [('|', '|'), ('<', '>')] {
        while let Some(start) = out.find(open) {
            let Some(length) = out[start + 1..].find(close) else {
                break;
            };
            out.replace_range(start..start + length + 2, "");
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn challenges_take_their_text_and_amount() {
        let nightwave = json!({ "challenges": {
            "/Kill": { "name": "/K/Name", "description": "/K/Task", "standing": 4500, "required": 30 },
            "/NoText": { "name": "/Missing", "description": "/K/Task", "standing": 1000, "required": 1 },
        } });
        let dict = json!({ "/K/Name": "Eximus Eliminator XIX", "/K/Task": "Kill |COUNT| Eximus." });
        let challenges = parse_challenges(Some(&nightwave), Some(&dict));
        assert_eq!(
            challenges,
            HashMap::from([(
                "/Kill".to_string(),
                NightwaveChallenge {
                    name: "Eximus Eliminator XIX".into(),
                    task: "Kill 30 Eximus.".into(),
                    standing: 4500,
                    required: Some(30),
                }
            )])
        );
        assert!(parse_challenges(None, Some(&dict)).is_empty());
        assert!(parse_challenges(Some(&nightwave), None).is_empty());
    }

    #[test]
    fn placeholders_and_icon_tags_are_left_out() {
        assert_eq!(
            fill("Deal <DT_FIRE>Heat damage |OTHER| times", None),
            "Deal Heat damage times"
        );
        assert_eq!(fill("Kill |COUNT| enemies", None), "Kill enemies");
        assert_eq!(fill("Less < than | this", None), "Less < than | this");
    }
}
