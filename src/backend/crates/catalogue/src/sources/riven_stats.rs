//! The stats rivens roll, from the riven mods in WFCD's `Mods.json`, which
//! carries them over from the game's public export.

use hexdesk_model::{RivenStat, RivenStats};
use serde_json::Value;

/// The riven types with stats, under [`FOLDER`].
const TYPES: [&str; 7] = [
    "LotusArchgunRandomModRare",
    "LotusModularMeleeRandomModRare",
    "LotusModularPistolRandomModRare",
    "LotusPistolRandomModRare",
    "LotusRifleRandomModRare",
    "LotusShotgunRandomModRare",
    "PlayerMeleeWeaponRandomModRare",
];
const FOLDER: &str = "/Lotus/Upgrades/Mods/Randomized/";
/// Fewer stats than this is not a whole riven type; each has about forty.
const MIN_STATS: usize = 20;
const MAX_STATS: usize = 200;
/// No base value comes near it; the largest is about 0.3.
const MAX_VALUE: f64 = 10.0;
const MAX_TEXT: usize = 100;

/// The stats of every riven type among `mods`. Empty when a type is missing
/// or has too few valid stats, so a partial list never replaces a whole one.
pub(crate) fn parse_riven_stats<'a>(mods: impl IntoIterator<Item = &'a Value>) -> RivenStats {
    let mut types = RivenStats::new();
    for riven in mods {
        let Some(name) = riven["uniqueName"].as_str().map(str::trim) else {
            continue;
        };
        if !name
            .strip_prefix(FOLDER)
            .is_some_and(|kind| TYPES.contains(&kind))
        {
            continue;
        }
        let stats: Vec<RivenStat> = riven["upgradeEntries"]
            .as_array()
            .into_iter()
            .flatten()
            .take(MAX_STATS)
            .filter_map(read_stat)
            .collect();
        if stats.len() >= MIN_STATS {
            types.insert(name.to_string(), stats);
        }
    }
    if types.len() == TYPES.len() {
        types
    } else {
        RivenStats::new()
    }
}

fn read_stat(entry: &Value) -> Option<RivenStat> {
    let is_word = |text: &&str| text.len() <= 64 && text.chars().all(|c| c.is_ascii_alphanumeric());
    let tag = entry["tag"]
        .as_str()
        .filter(|tag| !tag.is_empty())
        .filter(is_word)?;
    // A second value belongs to a note on the card, such as the double
    // critical chance of heavy attacks.
    let shown = &entry["upgradeValues"][0];
    let text = without_markup(shown["locTag"].as_str()?);
    if !text.contains('|') || text.len() > MAX_TEXT || text.chars().any(char::is_control) {
        return None;
    }
    let part = |key: &str| {
        let part = entry[key].as_str().filter(is_word);
        part.unwrap_or_default().to_ascii_lowercase()
    };
    Some(RivenStat {
        tag: tag.to_string(),
        text,
        value: shown["value"]
            .as_f64()
            .filter(|v| *v != 0.0 && v.abs() <= MAX_VALUE)?,
        reversed: shown["reverseValueSymbol"].as_bool().unwrap_or(false),
        prefix: part("prefixTag"),
        suffix: part("suffixTag"),
    })
}

/// `text` without the colour codes of the game: "|val|% Heat" for
/// "|val|% <DT_FIRE_COLOR>Heat".
fn without_markup(text: &str) -> String {
    let mut plain = String::new();
    let mut rest = text;
    while let Some((before, after)) = rest.split_once('<') {
        plain.push_str(before);
        rest = after.split_once('>').map_or("", |(_, after)| after);
    }
    plain.push_str(rest);
    plain.trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn entry(tag: &str, text: &str, value: Value) -> Value {
        json!({ "tag": tag, "prefixTag": "Igni", "suffixTag": "pha",
                "upgradeValues": [{ "value": value, "locTag": text }] })
    }

    /// Every riven type, each with `count` stats.
    fn mods(count: usize) -> Vec<Value> {
        TYPES
            .iter()
            .map(|kind| {
                let entries: Vec<Value> = (0..count)
                    .map(|i| {
                        entry(
                            &format!("Stat{i}"),
                            "|val|% <DT_FIRE_COLOR>Heat",
                            json!(0.01),
                        )
                    })
                    .collect();
                json!({ "uniqueName": format!("{FOLDER}{kind}"), "upgradeEntries": entries })
            })
            .collect()
    }

    #[test]
    fn every_riven_type_has_its_stats() {
        let stats = parse_riven_stats(&mods(38));
        assert_eq!(stats.len(), TYPES.len());
        assert_eq!(
            stats[&format!("{FOLDER}LotusRifleRandomModRare")][0],
            RivenStat {
                tag: "Stat0".into(),
                text: "|val|% Heat".into(),
                value: 0.01,
                reversed: false,
                prefix: "igni".into(),
                suffix: "pha".into(),
            }
        );
    }

    #[test]
    fn a_partial_list_gives_nothing() {
        assert!(parse_riven_stats(&mods(3)).is_empty());
        assert!(parse_riven_stats(&mods(38)[..6]).is_empty());
        assert!(parse_riven_stats(&[]).is_empty());
    }

    #[test]
    fn a_stat_that_is_not_valid_is_left_out() {
        for bad in [
            entry("", "|val|% Heat", json!(0.01)),
            entry("Bad tag", "|val|% Heat", json!(0.01)),
            entry("A", "Heat", json!(0.01)),
            entry("A", "|val|% Heat", json!("0.01")),
            entry("A", "|val|% Heat", json!(0)),
            entry("A", "|val|% Heat", json!(1e9)),
            json!({ "tag": "A" }),
        ] {
            assert_eq!(read_stat(&bad), None, "{bad}");
        }
    }
}
