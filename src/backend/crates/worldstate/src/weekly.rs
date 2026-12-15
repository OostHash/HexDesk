//! The activities that change with the daily or the weekly reset.

use serde_json::{json, Value};

use crate::parse::{constant_words, is_current, ms_to_iso, ws_faction, ws_mission_type, ws_ms};
use crate::Names;

/// The entry of `section` that runs at `now_ms`.
fn current<'a>(raw: &'a Value, section: &str, now_ms: i64) -> Option<&'a Value> {
    raw[section]
        .as_array()?
        .iter()
        .find(|entry| is_current(entry, now_ms))
}

/// The name and faction of a boss of the Sortie or the Archon Hunt. One that
/// is not known is named after its identifier.
fn boss(id: &str) -> (String, &'static str) {
    let id = id.strip_prefix("SORTIE_BOSS_").unwrap_or(id);
    let (name, faction) = match id {
        "HYENA" => ("Hyena Pack", "Corpus"),
        "KELA" => ("Kela De Thaym", "Grineer"),
        "VOR" => ("Captain Vor", "Grineer"),
        "RUK" => ("General Sargas Ruk", "Grineer"),
        "HEK" => ("Councilor Vay Hek", "Grineer"),
        "KRIL" => ("Lech Kril", "Grineer"),
        "TYL" => ("Tyl Regor", "Grineer"),
        "JACKAL" => ("Jackal", "Corpus"),
        "ALAD" => ("Alad V", "Corpus"),
        "AMBULAS" => ("Ambulas", "Corpus"),
        "NEF" => ("Nef Anyo", "Corpus"),
        "RAPTOR" => ("Raptor", "Corpus"),
        "PHORID" => ("Phorid", "Infested"),
        "LEPHANTIS" => ("Lephantis", "Infested"),
        "INFALAD" => ("Mutalist Alad V", "Infested"),
        "CORRUPTED_VOR" => ("Corrupted Vor", "Corrupted"),
        "AMAR" => ("Archon Amar", "Narmer"),
        "BOREAL" => ("Archon Boreal", "Narmer"),
        "NIRA" => ("Archon Nira", "Narmer"),
        _ => return (constant_words(id), "Unknown"),
    };
    (name.to_string(), faction)
}

/// The condition of a Sortie mission. One that is not known is named after its
/// identifier.
fn modifier(id: &str) -> String {
    let id = id.strip_prefix("SORTIE_MODIFIER_").unwrap_or(id);
    let element = match id {
        "MAGNETIC" => "Magnetic",
        "CORROSIVE" => "Corrosive",
        "VIRAL" => "Viral",
        "ELECTRICITY" => "Electricity",
        "RADIATION" => "Radiation",
        "GAS" => "Gas",
        "FIRE" => "Heat",
        "EXPLOSION" => "Blast",
        "FREEZE" => "Cold",
        "TOXIN" | "POISON" => "Toxin",
        _ => "",
    };
    if !element.is_empty() {
        return format!("Elemental Enhancement: {element}");
    }
    let name = match id {
        "LOW_ENERGY" => "Energy Reduction",
        "IMPACT" => "Physical Enhancement: Impact",
        "SLASH" => "Physical Enhancement: Slash",
        "PUNCTURE" => "Physical Enhancement: Puncture",
        "EXIMUS" => "Eximus Stronghold",
        "HAZARD_RADIATION" => "Radiation Pockets",
        "HAZARD_MAGNETIC" => "Electromagnetic Anomalies",
        "HAZARD_FOG" => "Dense Fog",
        "HAZARD_FIRE" => "Fire",
        "HAZARD_ICE" => "Cryogenic Leakage",
        "HAZARD_COLD" => "Extreme Cold",
        "ARMOR" => "Augmented Enemy Armor",
        "SHIELDS" => "Enhanced Enemy Shields",
        "SECONDARY_ONLY" => "Pistol Only",
        "SHOTGUN_ONLY" => "Shotgun Only",
        "SNIPER_ONLY" => "Sniper Only",
        "RIFLE_ONLY" => "Assault Rifle Only",
        "MELEE_ONLY" => "Melee Only",
        "BOW_ONLY" => "Bow Only",
        _ => return constant_words(id),
    };
    name.to_string()
}

/// The Sortie of today with its three missions; null without one.
pub(crate) fn sortie(raw: &Value, now_ms: i64, names: &Names) -> Value {
    let Some(sortie) = current(raw, "Sorties", now_ms) else {
        return Value::Null;
    };
    let (boss, faction) = boss(sortie["Boss"].as_str().unwrap_or(""));
    let variants: Vec<Value> = sortie["Variants"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|mission| {
            json!({
                "missionType": ws_mission_type(mission["missionType"].as_str().unwrap_or("")),
                "modifier": modifier(mission["modifierType"].as_str().unwrap_or("")),
                "node": names.node_name(mission["node"].as_str().unwrap_or("")),
            })
        })
        .collect();
    json!({
        "expiry": ms_to_iso(ws_ms(&sortie["Expiry"])), "boss": boss, "faction": faction,
        "variants": variants, "active": true,
    })
}

/// The Archon Hunt of this week with its three missions; null without one.
pub(crate) fn archon_hunt(raw: &Value, now_ms: i64, names: &Names) -> Value {
    let Some(hunt) = current(raw, "LiteSorties", now_ms) else {
        return Value::Null;
    };
    let (boss, faction) = boss(hunt["Boss"].as_str().unwrap_or(""));
    let missions: Vec<Value> = hunt["Missions"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|mission| {
            json!({
                "type": ws_mission_type(mission["missionType"].as_str().unwrap_or("")),
                "node": names.node_name(mission["node"].as_str().unwrap_or("")),
            })
        })
        .collect();
    json!({
        "expiry": ms_to_iso(ws_ms(&hunt["Expiry"])), "boss": boss, "faction": faction,
        "missions": missions, "active": true,
    })
}

/// A deviation, risk or modifier of an Archimedea by its key, with what it
/// does when that is known. One without a name is named after its key.
fn condition(names: &Names, key: &str) -> Value {
    json!({ "name": names.text(key), "description": names.description(key) })
}

/// The Archimedea of `kind` this week: `CT_LAB` for Deep Archimedea, `CT_HEX`
/// for Temporal Archimedea. Each mission has a deviation and its risks; the
/// risks only the elite version has are marked. Null without one.
pub(crate) fn archimedea(raw: &Value, now_ms: i64, names: &Names, kind: &str) -> Value {
    let Some(conquest) = raw["Conquests"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|c| c["Type"].as_str() == Some(kind) && is_current(c, now_ms))
    else {
        return Value::Null;
    };
    let keys = |value: &Value| -> Vec<String> {
        value
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|key| key.as_str().map(str::to_string))
            .collect()
    };
    let missions: Vec<Value> = conquest["Missions"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|mission| {
            let difficulty = |kind: &str| {
                mission["difficulties"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .find(|d| d["type"].as_str() == Some(kind))
            };
            let normal = difficulty("CD_NORMAL");
            let elite = difficulty("CD_HARD");
            let normal_risks = normal.map(|d| keys(&d["risks"])).unwrap_or_default();
            let mut risks: Vec<Value> = normal_risks
                .iter()
                .map(|key| {
                    let mut risk = condition(names, key);
                    risk["elite"] = json!(false);
                    risk
                })
                .collect();
            for key in elite.map(|d| keys(&d["risks"])).unwrap_or_default() {
                if !normal_risks.contains(&key) {
                    let mut risk = condition(names, &key);
                    risk["elite"] = json!(true);
                    risks.push(risk);
                }
            }
            let deviation = normal
                .or(elite)
                .and_then(|d| d["deviation"].as_str())
                .map(|key| condition(names, key));
            json!({
                "type": ws_mission_type(mission["missionType"].as_str().unwrap_or("")),
                "faction": ws_faction(mission["faction"].as_str().unwrap_or("")),
                "deviation": deviation,
                "risks": risks,
            })
        })
        .collect();
    let modifiers: Vec<Value> = keys(&conquest["Variables"])
        .iter()
        .map(|key| condition(names, key))
        .collect();
    json!({
        "expiry": ms_to_iso(ws_ms(&conquest["Expiry"])),
        "missions": missions,
        "modifiers": modifiers,
    })
}

/// The entries of one kind of a day of the 1999 calendar, by the field that
/// names them: `challenge`, `upgrade` or `reward`.
fn calendar_entries<'a>(
    day: &'a Value,
    kind: &'a str,
    field: &'a str,
) -> impl Iterator<Item = &'a str> {
    day["events"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(move |event| event["type"].as_str() == Some(kind))
        .filter_map(move |event| event[field].as_str())
}

/// The days of the 1999 calendar of this week that hold something.
fn calendar_days(raw: &Value, now_ms: i64) -> Option<(&Value, Vec<(u64, &Value)>)> {
    let season = current(raw, "KnownCalendarSeasons", now_ms)?;
    let days = season["Days"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|day| Some((day["day"].as_u64()?, day)))
        .filter(|(_, day)| day["events"].as_array().is_some_and(|e| !e.is_empty()))
        .collect();
    Some((season, days))
}

/// The 1999 calendar of this week: its season and per day the challenge, the
/// upgrades to choose from, and how many rewards there are to choose from.
/// The rewards themselves are in [`calendar_rewards`]. Null without one.
pub(crate) fn calendar(raw: &Value, now_ms: i64, names: &Names) -> Value {
    let Some((season, days)) = calendar_days(raw, now_ms) else {
        return Value::Null;
    };
    let named =
        |key: &str| json!({ "name": names.text(key), "description": names.description(key) });
    let days: Vec<Value> = days
        .into_iter()
        .map(|(number, day)| {
            json!({
                "day": number,
                "challenge": calendar_entries(day, "CET_CHALLENGE", "challenge").next().map(named),
                "upgrades": calendar_entries(day, "CET_UPGRADE", "upgrade").map(named).collect::<Vec<_>>(),
                "rewards": calendar_entries(day, "CET_REWARD", "reward").count(),
            })
        })
        .collect();
    let season_name = season["Season"].as_str().unwrap_or("");
    json!({
        "expiry": ms_to_iso(ws_ms(&season["Expiry"])),
        "season": constant_words(season_name.strip_prefix("CST_").unwrap_or(season_name)),
        "days": days,
    })
}

/// The rewards to choose from per day of the 1999 calendar of this week: the
/// day, the item path and its name when the language data has one.
pub fn calendar_rewards(
    raw: &Value,
    now_ms: i64,
    names: &Names,
) -> Vec<(u64, String, Option<String>)> {
    let Some((_, days)) = calendar_days(raw, now_ms) else {
        return Vec::new();
    };
    days.into_iter()
        .flat_map(|(number, day)| {
            calendar_entries(day, "CET_REWARD", "reward").map(move |path| {
                let name = names.known_text(path).map(str::to_string);
                (number, path.to_string(), name)
            })
        })
        .collect()
}

/// The Descendia of this week: the mission type of each floor, by the type
/// the worldstate gives, as words. The worldstate names the challenge of a
/// floor only by an identifier, and no source HexDesk reads names it. Null
/// without one.
pub(crate) fn descendia(raw: &Value, now_ms: i64) -> Value {
    let Some(descent) = current(raw, "Descents", now_ms) else {
        return Value::Null;
    };
    let floors: Vec<Value> = descent["Challenges"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|floor| {
            let kind = floor["Type"].as_str()?;
            let kind = kind.strip_prefix("DT_").unwrap_or(kind);
            // The game spells this type with one S.
            let kind = if kind == "PRESURE_GAUGE" {
                "PRESSURE_GAUGE"
            } else {
                kind
            };
            Some(json!({ "floor": floor["Index"].as_u64()?, "type": constant_words(kind) }))
        })
        .collect();
    json!({ "expiry": ms_to_iso(ws_ms(&descent["Expiry"])), "floors": floors })
}

/// The archon of this week by its name in the game's paths: "Boreal".
pub fn archon_of_week(raw: &Value, now_ms: i64) -> Option<String> {
    let id = current(raw, "LiteSorties", now_ms)?["Boss"].as_str()?;
    Some(constant_words(id.strip_prefix("SORTIE_BOSS_")?))
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_000;

    fn date(ms: i64) -> Value {
        json!({ "$date": { "$numberLong": ms.to_string() } })
    }

    fn names() -> Names {
        Names::new(
            &json!({}),
            &json!({ "SolNode39": { "value": "Everest (Earth)", "enemy": "Grineer", "type": "Excavation" } }),
        )
    }

    #[test]
    fn a_sortie_has_its_names() {
        let sortie_of = |boss: &str, modifier: &str| {
            let raw = json!({ "Sorties": [
                { "Activation": date(0), "Expiry": date(500), "Boss": "SORTIE_BOSS_VOR", "Variants": [] },
                { "Activation": date(500), "Expiry": date(2_000), "Boss": boss, "Variants": [
                    { "missionType": "MT_INTEL", "modifierType": modifier, "node": "SolNode39" },
                ]},
            ]});
            let sortie = sortie(&raw, NOW, &names());
            let mission = &sortie["variants"][0];
            assert_eq!(mission["missionType"], "Spy");
            assert_eq!(mission["node"], "Everest (Earth)");
            [&sortie["boss"], &sortie["faction"], &mission["modifier"]]
                .map(|v| v.as_str().unwrap().to_string())
        };
        assert_eq!(
            sortie_of("SORTIE_BOSS_INFALAD", "SORTIE_MODIFIER_HAZARD_RADIATION"),
            ["Mutalist Alad V", "Infested", "Radiation Pockets"]
        );
        assert_eq!(
            sortie_of("SORTIE_BOSS_HEK", "SORTIE_MODIFIER_FIRE"),
            [
                "Councilor Vay Hek",
                "Grineer",
                "Elemental Enhancement: Heat"
            ]
        );
        assert_eq!(
            sortie_of("SORTIE_BOSS_NEW_ONE", "SORTIE_MODIFIER_NO_JUMPING"),
            ["New One", "Unknown", "No Jumping"]
        );
    }

    #[test]
    fn an_archimedea_names_its_conditions_and_marks_the_elite_risks() {
        let names = Names::new(
            &json!({
                "HostileSecurity": { "value": "Eroding Senses", "desc": "Glyphs heal them." },
                "ShieldedFoes": { "value": "Shielded Foes" },
            }),
            &json!({}),
        );
        let raw = json!({ "Conquests": [
            { "Type": "CT_LAB", "Activation": date(0), "Expiry": date(500), "Missions": [] },
            { "Type": "CT_HEX", "Activation": date(0), "Expiry": date(2_000), "Missions": [] },
            {
                "Type": "CT_LAB", "Activation": date(500), "Expiry": date(2_000),
                "Variables": ["Undersupplied"],
                "Missions": [{
                    "faction": "FC_TECHROT", "missionType": "MT_ENDLESS_CAPTURE",
                    "difficulties": [
                        { "type": "CD_NORMAL", "deviation": "HostileSecurity", "risks": ["ShieldedFoes"] },
                        { "type": "CD_HARD", "deviation": "HostileSecurity", "risks": ["ShieldedFoes", "AntiMaterialWeapons"] },
                    ],
                }],
            },
        ]});
        let lab = archimedea(&raw, NOW, &names, "CT_LAB");
        assert_eq!(lab["expiry"], ms_to_iso(2_000));
        assert_eq!(
            lab["missions"],
            json!([{
                "type": "Legacyte Harvest", "faction": "Techrot",
                "deviation": { "name": "Eroding Senses", "description": "Glyphs heal them." },
                "risks": [
                    { "name": "Shielded Foes", "description": null, "elite": false },
                    { "name": "Anti Material Weapons", "description": null, "elite": true },
                ],
            }])
        );
        assert_eq!(
            lab["modifiers"],
            json!([{ "name": "Undersupplied", "description": null }])
        );
        assert_eq!(
            archimedea(&raw, NOW, &names, "CT_HEX")["missions"],
            json!([])
        );
        assert_eq!(archimedea(&raw, 3_000, &names, "CT_LAB"), Value::Null);
    }

    #[test]
    fn the_calendar_lists_the_days_that_hold_something() {
        let names = Names::new(
            &json!({
                "/Lotus/Types/Challenges/Calendar1999/CalendarKillEnemiesEasy": { "value": "Even the odds", "desc": "Kill 250 Enemies" },
                "/Lotus/Upgrades/Calendar/MagazineCapacity": { "value": "Heavy Mags", "desc": "Increase magazine capacity by 25%" },
                "/Lotus/StoreItems/Types/Items/MiscItems/Forma": { "value": "Forma" },
            }),
            &json!({}),
        );
        let raw = json!({ "KnownCalendarSeasons": [{
            "Activation": date(0), "Expiry": date(2_000), "Season": "CST_WINTER",
            "Days": [
                { "day": 1, "events": [] },
                { "day": 3, "events": [{ "type": "CET_CHALLENGE", "challenge": "/Lotus/Types/Challenges/Calendar1999/CalendarKillEnemiesEasy" }] },
                { "day": 4, "events": [
                    { "type": "CET_UPGRADE", "upgrade": "/Lotus/Upgrades/Calendar/MagazineCapacity" },
                    { "type": "CET_UPGRADE", "upgrade": "/Lotus/Upgrades/Calendar/NewUpgrade" },
                ]},
                { "day": 13, "events": [
                    { "type": "CET_REWARD", "reward": "/Lotus/StoreItems/Types/Items/MiscItems/Forma" },
                    { "type": "CET_REWARD", "reward": "/Lotus/StoreItems/Types/New" },
                ]},
            ],
        }]});
        let season = calendar(&raw, NOW, &names);
        assert_eq!(season["season"], "Winter");
        assert_eq!(
            season["days"],
            json!([
                { "day": 3, "challenge": { "name": "Even the odds", "description": "Kill 250 Enemies" }, "upgrades": [], "rewards": 0 },
                { "day": 4, "challenge": null, "upgrades": [
                    { "name": "Heavy Mags", "description": "Increase magazine capacity by 25%" },
                    { "name": "New Upgrade", "description": null },
                ], "rewards": 0 },
                { "day": 13, "challenge": null, "upgrades": [], "rewards": 2 },
            ])
        );
        assert_eq!(
            calendar_rewards(&raw, NOW, &names),
            [
                (
                    13,
                    "/Lotus/StoreItems/Types/Items/MiscItems/Forma".to_string(),
                    Some("Forma".to_string())
                ),
                (13, "/Lotus/StoreItems/Types/New".to_string(), None),
            ]
        );
        assert_eq!(calendar(&raw, 3_000, &names), Value::Null);
        assert!(calendar_rewards(&raw, 3_000, &names).is_empty());
    }

    #[test]
    fn the_descendia_lists_its_floors() {
        let raw = json!({ "Descents": [
            { "Activation": date(0), "Expiry": date(500), "Challenges": [] },
            { "Activation": date(500), "Expiry": date(2_000), "Challenges": [
                { "Index": 1, "Type": "DT_EXCAVATION", "Challenge": "ToxicFire" },
                { "Index": 4, "Type": "DT_PRESURE_GAUGE", "Challenge": "FreezeInShoot" },
                { "Index": 15, "Type": "DT_SHRINE_DEFENSE" },
                { "Type": "DT_BOSS" },
            ]},
        ]});
        assert_eq!(
            descendia(&raw, NOW),
            json!({
                "expiry": ms_to_iso(2_000),
                "floors": [
                    { "floor": 1, "type": "Excavation" },
                    { "floor": 4, "type": "Pressure Gauge" },
                    { "floor": 15, "type": "Shrine Defense" },
                ],
            })
        );
        assert_eq!(descendia(&raw, 3_000), Value::Null);
    }

    #[test]
    fn an_archon_hunt_has_its_boss_and_missions() {
        let raw = json!({ "LiteSorties": [{
            "Activation": date(0), "Expiry": date(2_000), "Boss": "SORTIE_BOSS_BOREAL",
            "Missions": [
                { "missionType": "MT_MOBILE_DEFENSE", "node": "SolNode39" },
                { "missionType": "MT_ASSASSINATION", "node": "SolNode999" },
            ],
        }]});
        let hunt = archon_hunt(&raw, NOW, &names());
        assert_eq!(hunt["boss"], "Archon Boreal");
        assert_eq!(hunt["faction"], "Narmer");
        assert_eq!(
            hunt["missions"],
            json!([
                { "type": "Mobile Defense", "node": "Everest (Earth)" },
                { "type": "Assassination", "node": "SolNode999" },
            ])
        );
        assert_eq!(archon_of_week(&raw, NOW).as_deref(), Some("Boreal"));
        assert_eq!(archon_of_week(&raw, 3_000), None);
        assert_eq!(archon_hunt(&raw, 3_000, &names()), Value::Null);
    }
}
