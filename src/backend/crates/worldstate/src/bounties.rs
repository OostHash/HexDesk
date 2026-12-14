//! The bounties the worldstate lists for the open worlds.

use serde::Serialize;
use serde_json::{Map, Value};

use crate::parse::{is_current, ms_to_iso, path_display_name, ws_ms};
use crate::Names;

/// The level from which a bounty is a Steel Path one. The worldstate does not
/// mark it; the bounties below it end at level 70.
const STEEL_PATH_LEVEL: i64 = 100;

/// One bounty of an open world.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Bounty {
    /// Unique among all bounties. It changes with the reward table, so it never
    /// stands for other rewards.
    pub id: String,
    pub name: String,
    pub min_level: Option<i64>,
    pub max_level: Option<i64>,
    pub mastery_req: Option<i64>,
    /// The path of its reward table; empty when the worldstate names none.
    #[serde(skip)]
    pub table: String,
    /// What each stage pays, in the currency of the location.
    pub pay: Vec<i64>,
    /// The reward rotation; absent when the reward table does not name it.
    pub rotation: Option<char>,
    pub steel_path: bool,
    pub narmer: bool,
    /// An Arcana Isolation Vault of Cambion Drift.
    pub vault: bool,
}

/// The rotation of a reward table named `…Table<A, B or C>Rewards`. Any other
/// name gives none.
fn rotation(table: &str) -> Option<char> {
    let name = table.rsplit('/').next()?.strip_suffix("Rewards")?;
    let letter = name.chars().last()?;
    let group = name.strip_suffix(letter)?.strip_suffix("Table")?;
    (matches!(letter, 'A'..='C') && !group.is_empty()).then_some(letter)
}

fn bounty(location: &str, index: usize, job: &Value, names: &Names) -> Bounty {
    let path = job["jobType"].as_str().unwrap_or("");
    let table = job["rewards"].as_str().unwrap_or("");
    let vault = job["isVault"].as_bool().unwrap_or(false);
    let narmer = path.contains("/Narmer/") || table.contains("/NarmerTable");
    let name = match names.known_text(path) {
        // The names file adds the kind, which is shown on its own.
        Some(name) => name.trim_end_matches(" (Narmer)").to_string(),
        None if vault => "Arcana Isolation Vault".to_string(),
        None if path.is_empty() => "Bounty".to_string(),
        None => path_display_name(path),
    };
    let min_level = job["minEnemyLevel"].as_i64();
    Bounty {
        id: format!("{location}:{index}:{path}:{table}"),
        name,
        min_level,
        max_level: job["maxEnemyLevel"].as_i64(),
        mastery_req: job["masteryReq"].as_i64(),
        pay: job["xpAmounts"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_i64)
            .collect(),
        rotation: rotation(table),
        table: table.to_string(),
        steel_path: min_level.is_some_and(|level| level >= STEEL_PATH_LEVEL),
        narmer,
        vault,
    }
}

/// "A", "B" or "C" when every bounty has that rotation, "mixed" when they
/// differ. `None` when a rotation is not known and the others agree.
fn shared_rotation(bounties: &[Bounty]) -> Option<String> {
    let mut known = bounties.iter().filter_map(|b| b.rotation);
    let first = known.next()?;
    if known.any(|rotation| rotation != first) {
        return Some("mixed".to_string());
    }
    bounties
        .iter()
        .all(|b| b.rotation.is_some())
        .then(|| first.to_string())
}

/// The bounties of one location in the current cycle.
struct Location<'a> {
    label: &'static str,
    /// What its stages pay in.
    currency: &'static str,
    entry: &'a Value,
    bounties: Vec<Bounty>,
}

fn locations<'a>(raw: &'a Value, now_ms: i64, names: &Names) -> Vec<Location<'a>> {
    let mut found: Vec<Location> = Vec::new();
    for entry in raw["SyndicateMissions"].as_array().into_iter().flatten() {
        let (label, currency) = match entry["Tag"].as_str().unwrap_or("") {
            "CetusSyndicate" => ("cetus", "standing"),
            "SolarisSyndicate" => ("vallis", "standing"),
            "EntratiSyndicate" => ("cambion", "Mother Tokens"),
            "ZarimanSyndicate" => ("zariman", "standing"),
            "HexSyndicate" => ("hex", "standing"),
            "EntratiLabSyndicate" => ("entrati-lab", "standing"),
            _ => continue,
        };
        // The next cycle is listed before it begins. It is used only when
        // there is no current one, near the change between the two.
        let known = found.iter().position(|l| l.label == label);
        if known.is_some() && !is_current(entry, now_ms) {
            continue;
        }
        let location = Location {
            label,
            currency,
            entry,
            bounties: entry["Jobs"]
                .as_array()
                .into_iter()
                .flatten()
                .enumerate()
                .map(|(index, job)| bounty(label, index, job, names))
                .collect(),
        };
        match known {
            Some(index) => found[index] = location,
            None => found.push(location),
        }
    }
    found
}

/// The bounties per location: when they reset, how many there are, their
/// rotation and the bounties themselves. Zariman, Cavia and Hex have a reset
/// time only; the worldstate does not list theirs.
pub(crate) fn parse_bounties(raw: &Value, now_ms: i64, names: &Names) -> Map<String, Value> {
    locations(raw, now_ms, names)
        .into_iter()
        .map(|location| {
            let Location {
                label,
                currency,
                entry,
                bounties,
            } = location;
            let value = serde_json::json!({
                "expiry": ms_to_iso(ws_ms(&entry["Expiry"])),
                "jobCount": bounties.len(),
                "currency": currency,
                "rotation": shared_rotation(&bounties),
                "jobs": bounties,
            });
            (label.to_string(), value)
        })
        .collect()
}

/// Every bounty the worldstate lists in the current cycle.
pub fn current_bounties(raw: &Value, now_ms: i64, names: &Names) -> Vec<Bounty> {
    locations(raw, now_ms, names)
        .into_iter()
        .flat_map(|location| location.bounties)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const CETUS: &str = "/Lotus/Types/Game/MissionDecks/EidolonJobMissionRewards/";

    fn names() -> Names {
        Names::new(
            &json!({
                "/lotus/types/gameplay/eidolon/jobs/attritionbountycap": { "value": "Capture Their Leader" },
                "/lotus/types/gameplay/eidolon/jobs/narmer/attritionbountylib": { "value": "Bring Them Home (Narmer)" },
            }),
            &json!({}),
        )
    }

    /// The bounties of Cetus with these jobs.
    fn cetus(jobs: Value) -> Value {
        let date = |ms: i64| json!({ "$date": { "$numberLong": ms.to_string() } });
        let raw = json!({ "SyndicateMissions": [{
            "Tag": "CetusSyndicate", "Activation": date(0), "Expiry": date(2000), "Jobs": jobs,
        }] });
        parse_bounties(&raw, 1000, &names())["cetus"].clone()
    }

    fn job(table: &str) -> Value {
        json!({ "rewards": table })
    }

    #[test]
    fn the_rotation_comes_from_known_table_names_only() {
        for (table, expected) in [
            ("TierATableBRewards", Some('B')),
            ("VenusTierCTableBRewards", Some('B')),
            ("TierDTableARewards", Some('A')),
            ("VaultBountyTierATableCRewards", Some('C')),
            ("NarmerTableBRewards", Some('B')),
            ("PlagueStarTableRewards", None),
            ("PlagueStarTableSteelPathRewards", None),
            ("TierATableDRewards", None),
            ("TierATableB", None),
            ("TableARewards", None),
            ("Rewards", None),
            ("", None),
        ] {
            assert_eq!(rotation(&format!("{CETUS}{table}")), expected, "{table}");
        }
        assert_eq!(rotation(""), None);
    }

    #[test]
    fn a_location_has_a_rotation_only_when_every_bounty_shares_it() {
        let rotation = |tables: &[&str]| {
            let jobs = tables.iter().map(|table| job(table)).collect();
            cetus(Value::Array(jobs))["rotation"].clone()
        };
        assert_eq!(rotation(&["TierATableBRewards", "TierBTableBRewards"]), "B");
        assert_eq!(
            rotation(&["TierATableBRewards", "TierBTableARewards"]),
            "mixed"
        );
        assert_eq!(
            rotation(&["TierATableBRewards", "TierBTableARewards", "Unknown"]),
            "mixed"
        );
        assert_eq!(rotation(&["TierATableBRewards", "Unknown"]), Value::Null);
        assert_eq!(rotation(&["Unknown"]), Value::Null);
        assert_eq!(rotation(&[]), Value::Null);
    }

    #[test]
    fn a_bounty_has_its_name_levels_pay_and_kind() {
        let parsed = cetus(json!([
            {
                "jobType": "/Lotus/Types/Gameplay/Eidolon/Jobs/AttritionBountyCap",
                "rewards": format!("{CETUS}TierBTableARewards"),
                "masteryReq": 1, "minEnemyLevel": 10, "maxEnemyLevel": 30,
                "xpAmounts": [590, 590, 590],
            },
            {
                "jobType": "/Lotus/Types/Gameplay/Eidolon/Jobs/Narmer/AttritionBountyLib",
                "rewards": format!("{CETUS}NarmerTableARewards"),
                "minEnemyLevel": 50, "maxEnemyLevel": 70,
            },
            {
                "jobType": "/Lotus/Types/Gameplay/Eidolon/Jobs/NewBounty",
                "rewards": format!("{CETUS}TierETableARewards"),
                "minEnemyLevel": 100, "maxEnemyLevel": 100,
            },
            { "isVault": true, "minEnemyLevel": 30, "maxEnemyLevel": 40 },
        ]));
        assert_eq!(parsed["jobCount"], 4);
        assert_eq!(parsed["currency"], "standing");
        let jobs = parsed["jobs"].as_array().expect("there are bounties");
        assert_eq!(
            jobs[0],
            json!({
                "id": format!("cetus:0:/Lotus/Types/Gameplay/Eidolon/Jobs/AttritionBountyCap:{CETUS}TierBTableARewards"),
                "name": "Capture Their Leader",
                "minLevel": 10, "maxLevel": 30, "masteryReq": 1,
                "pay": [590, 590, 590], "rotation": "A",
                "steelPath": false, "narmer": false, "vault": false,
            })
        );
        let kinds: Vec<_> = jobs
            .iter()
            .map(|j| {
                (
                    j["name"].as_str().unwrap(),
                    j["steelPath"] == true,
                    j["narmer"] == true,
                    j["vault"] == true,
                )
            })
            .collect();
        assert_eq!(
            kinds,
            [
                ("Capture Their Leader", false, false, false),
                ("Bring Them Home", false, true, false),
                ("New Bounty", true, false, false),
                ("Arcana Isolation Vault", false, false, true),
            ]
        );
    }

    #[test]
    fn an_unreadable_bounty_does_not_affect_the_others_or_the_timer() {
        let parsed = cetus(json!([
            "nonsense",
            job("TierATableBRewards"),
            { "rewards": 5, "xpAmounts": "many", "minEnemyLevel": "low" },
        ]));
        assert_eq!(parsed["expiry"], "1970-01-01T00:00:02.000Z");
        assert_eq!(parsed["jobs"][0]["name"], "Bounty");
        assert_eq!(parsed["jobs"][1]["rotation"], "B");
        assert_eq!(parsed["jobs"][2]["rotation"], Value::Null);
        assert_eq!(parsed["jobs"][2]["minLevel"], Value::Null);
    }

    #[test]
    fn a_location_without_jobs_keeps_its_reset_time() {
        for jobs in [json!([]), Value::Null] {
            let parsed = cetus(jobs);
            assert_eq!(parsed["expiry"], "1970-01-01T00:00:02.000Z");
            assert_eq!(parsed["jobCount"], 0);
            assert_eq!(parsed["jobs"], json!([]));
        }
    }
}
