//! Fissure watches: which active fissures the player watches, and which of
//! them are new enough to announce.

use std::collections::{HashMap, HashSet};

use serde::Serialize;
use serde_json::Value;

/// A saved fissure watch, as the `fissureWatches` setting holds it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FissureWatch {
    pub id: String,
    /// "Any", "Omnia", "Lith", "Meso", "Neo", "Axi" or "Requiem".
    pub tier: String,
    /// A mission type, or "Any".
    pub mission_type: String,
    /// "any", "normal", "hard" or "storm".
    pub variant: String,
}

/// The valid watches of the `fissureWatches` setting; others are left out.
pub fn watches_from(setting: Option<&Value>) -> Vec<FissureWatch> {
    let Some(list) = setting.and_then(Value::as_array) else {
        return Vec::new();
    };
    list.iter()
        .filter_map(|w| {
            let text = |key: &str| w[key].as_str().map(str::to_string);
            Some(FissureWatch {
                id: text("id")?,
                tier: text("tier")?,
                mission_type: text("missionType")?,
                variant: text("variant")?,
            })
        })
        .collect()
}

/// A fissure or void storm that runs now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActiveFissure {
    pub id: String,
    pub tier: String,
    /// Lith 1 to Omnia 6.
    pub tier_num: u64,
    pub mission_type: String,
    pub node: String,
    /// The faction on the node.
    pub enemy: String,
    /// Unix milliseconds.
    pub expiry_ms: i64,
    /// "normal", "hard" (Steel Path) or "storm" (void storm).
    pub variant: &'static str,
}

/// Every fissure and void storm of a worldstate as [`crate::parse`] gives it,
/// normal fissures first, then Steel Path, then void storms.
pub fn active_fissures(worldstate: &Value) -> Vec<ActiveFissure> {
    [
        ("fissures", "normal"),
        ("spFissures", "hard"),
        ("voidStorms", "storm"),
    ]
    .into_iter()
    .flat_map(|(key, variant)| {
        worldstate[key]
            .as_array()
            .into_iter()
            .flatten()
            .map(move |f| ActiveFissure {
                id: f["id"].as_str().unwrap_or_default().to_string(),
                tier: f["tier"].as_str().unwrap_or_default().to_string(),
                tier_num: f["tierNum"].as_u64().unwrap_or(0),
                mission_type: f["missionType"].as_str().unwrap_or_default().to_string(),
                node: f["node"].as_str().unwrap_or_default().to_string(),
                enemy: f["enemy"].as_str().unwrap_or_default().to_string(),
                expiry_ms: f["expiryMs"].as_i64().unwrap_or(0),
                variant,
            })
    })
    .collect()
}

/// Whether a fissure matches a watch: the variant, then the tier, then the
/// mission type. A relic of any tier but Requiem opens in an Omnia fissure, so
/// a watch for such a tier matches it too. An Omnia watch matches only Omnia
/// fissures.
pub fn matches_watch(watch: &FissureWatch, fissure: &ActiveFissure) -> bool {
    if watch.variant != "any" && watch.variant != fissure.variant {
        return false;
    }
    let tier_matches = watch.tier == "Any"
        || watch.tier == fissure.tier
        || (fissure.tier == "Omnia" && watch.tier != "Requiem");
    if !tier_matches {
        return false;
    }
    watch.mission_type == "Any" || fissure.mission_type == watch.mission_type
}

/// The fissures any watch matches, by tier, Lith first.
pub fn watched_fissures(
    fissures: &[ActiveFissure],
    watches: &[FissureWatch],
) -> Vec<ActiveFissure> {
    let mut matched: Vec<ActiveFissure> = fissures
        .iter()
        .filter(|f| watches.iter().any(|w| matches_watch(w, f)))
        .cloned()
        .collect();
    matched.sort_by_key(|f| f.tier_num);
    matched
}

/// Which watched fissures were already seen, so each is announced once.
///
/// A watch announces nothing at its first look: what it matches is already
/// running. That holds for the watches saved before HexDesk started, for one
/// added later, and for all of them when notifications are turned back on.
#[derive(Debug, Default)]
pub struct FissureAlerts {
    /// Per watch id, the fissures it matched last time.
    seen: HashMap<String, HashSet<String>>,
}

impl FissureAlerts {
    /// The fissures to announce now, for the active `fissures`.
    pub fn update(
        &mut self,
        fissures: &[ActiveFissure],
        watches: &[FissureWatch],
        enabled: bool,
    ) -> Vec<ActiveFissure> {
        if !enabled {
            self.seen.clear();
            return Vec::new();
        }
        let mut seen = HashMap::new();
        let mut fresh: Vec<ActiveFissure> = Vec::new();
        for watch in watches {
            let previous = self.seen.get(&watch.id);
            let mut matched = HashSet::new();
            for fissure in fissures
                .iter()
                .filter(|f| !f.id.is_empty() && matches_watch(watch, f))
            {
                matched.insert(fissure.id.clone());
                let new = previous.is_some_and(|p| !p.contains(&fissure.id));
                if new && !fresh.iter().any(|f| f.id == fissure.id) {
                    fresh.push(fissure.clone());
                }
            }
            seen.insert(watch.id.clone(), matched);
        }
        self.seen = seen;
        fresh
    }
}

/// "1d 2h 3m", "2h 3m 4s" or "3m 4s"; "—" once it is over.
pub fn format_duration(ms: i64) -> String {
    if ms <= 0 {
        return "—".to_string();
    }
    let seconds = ms / 1000;
    let (d, h, m, s) = (
        seconds / 86_400,
        seconds / 3_600 % 24,
        seconds / 60 % 60,
        seconds % 60,
    );
    if d > 0 {
        format!("{d}d {h}h {m}m")
    } else if h > 0 {
        format!("{h}h {m}m {s}s")
    } else {
        format!("{m}m {s}s")
    }
}

/// The title and text of the notification for newly watched fissures: one
/// fissure with its node and time left, or a count with up to five of them.
pub fn alert_text(fresh: &[ActiveFissure], now_ms: i64) -> Option<(String, String)> {
    let suffix = |variant: &str, separator: &str| match variant {
        "hard" => format!("{separator}Steel Path"),
        "storm" => format!("{separator}Void Storm"),
        _ => String::new(),
    };
    match fresh {
        [] => None,
        [one] => {
            let left = one.expiry_ms - now_ms;
            let title = format!(
                "{} {}{}",
                one.tier,
                one.mission_type,
                suffix(one.variant, " · ")
            );
            let body = if left > 0 {
                format!("{} — {} left", one.node, format_duration(left))
            } else {
                one.node.clone()
            };
            Some((title, body))
        }
        many => {
            let shown: Vec<String> = many
                .iter()
                .take(5)
                .map(|f| format!("{} {}{}", f.tier, f.mission_type, suffix(f.variant, " ")))
                .collect();
            let more = if many.len() > 5 {
                format!(" and {} more", many.len() - 5)
            } else {
                String::new()
            };
            Some((
                format!("{} watched fissures", many.len()),
                shown.join(", ") + &more,
            ))
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn watch(id: &str, tier: &str, mission: &str, variant: &str) -> FissureWatch {
        FissureWatch {
            id: id.into(),
            tier: tier.into(),
            mission_type: mission.into(),
            variant: variant.into(),
        }
    }

    fn fissure(
        id: &str,
        tier: &str,
        tier_num: u64,
        mission: &str,
        variant: &'static str,
    ) -> ActiveFissure {
        ActiveFissure {
            id: id.into(),
            tier: tier.into(),
            tier_num,
            mission_type: mission.into(),
            node: format!("Node {id}"),
            enemy: "Grineer".into(),
            expiry_ms: 10_000_000,
            variant,
        }
    }

    #[test]
    fn watches_come_from_the_setting() {
        let setting = json!([
            {"id": "1", "tier": "Axi", "missionType": "Capture", "variant": "hard"},
            {"id": "2", "tier": "Axi"},
            "nonsense"
        ]);
        assert_eq!(
            watches_from(Some(&setting)),
            vec![watch("1", "Axi", "Capture", "hard")]
        );
        assert!(watches_from(None).is_empty());
    }

    #[test]
    fn fissures_come_from_every_list() {
        let ws = json!({
            "fissures": [{"id": "a", "tier": "Lith", "tierNum": 1, "missionType": "Capture", "node": "Hepit", "expiryMs": 5}],
            "spFissures": [{"id": "b", "tier": "Axi", "tierNum": 4, "missionType": "Survival", "node": "Ukko", "expiryMs": 6}],
            "voidStorms": [{"id": "c", "tier": "Neo", "tierNum": 3, "missionType": "Skirmish", "node": "Vesper", "expiryMs": 7}]
        });
        let variants: Vec<_> = active_fissures(&ws)
            .iter()
            .map(|f| (f.id.clone(), f.variant))
            .collect();
        assert_eq!(
            variants,
            vec![
                ("a".into(), "normal"),
                ("b".into(), "hard"),
                ("c".into(), "storm")
            ]
        );
    }

    #[test]
    fn an_omnia_fissure_matches_the_tiers_it_accepts() {
        let omnia_fissure = fissure("a", "Omnia", 6, "Capture", "normal");
        for tier in ["Any", "Lith", "Meso", "Neo", "Axi", "Omnia"] {
            let watch = watch("w", tier, "Capture", "any");
            assert!(matches_watch(&watch, &omnia_fissure), "{tier}");
        }
        assert!(!matches_watch(
            &watch("w", "Requiem", "Any", "any"),
            &omnia_fissure
        ));
    }

    #[test]
    fn an_omnia_watch_matches_only_omnia_fissures() {
        let omnia = watch("w", "Omnia", "Any", "any");
        for (tier, number) in [("Lith", 1), ("Axi", 4), ("Requiem", 5)] {
            let fissure = fissure("a", tier, number, "Capture", "normal");
            assert!(!matches_watch(&omnia, &fissure), "{tier}");
        }
    }

    #[test]
    fn a_watch_matches_its_mission_and_mode() {
        let axi = watch("w", "Axi", "Capture", "hard");
        assert!(matches_watch(
            &axi,
            &fissure("a", "Axi", 4, "Capture", "hard")
        ));
        assert!(!matches_watch(
            &axi,
            &fissure("a", "Axi", 4, "Capture", "normal")
        ));
        assert!(!matches_watch(
            &axi,
            &fissure("a", "Axi", 4, "Survival", "hard")
        ));
    }

    #[test]
    fn watched_fissures_are_sorted_by_tier() {
        let list = [
            fissure("a", "Axi", 4, "Capture", "normal"),
            fissure("b", "Lith", 1, "Capture", "normal"),
            fissure("c", "Neo", 3, "Defense", "normal"),
        ];
        let ids: Vec<_> = watched_fissures(&list, &[watch("w", "Any", "Capture", "any")])
            .into_iter()
            .map(|f| f.id)
            .collect();
        assert_eq!(ids, vec!["b", "a"]);
    }

    #[test]
    fn a_watch_announces_only_what_starts_after_its_first_look() {
        let ids = |fresh: Vec<ActiveFissure>| fresh.into_iter().map(|f| f.id).collect::<Vec<_>>();
        let saved = watch("saved", "Lith", "Any", "any");
        let mut alerts = FissureAlerts::default();
        let mut now = vec![fissure("a", "Lith", 1, "Capture", "normal")];
        assert!(alerts
            .update(&now, std::slice::from_ref(&saved), true)
            .is_empty());
        now.push(fissure("b", "Lith", 1, "Survival", "normal"));
        assert_eq!(
            ids(alerts.update(&now, std::slice::from_ref(&saved), true)),
            ["b"]
        );

        // A watch added later, for a fissure that runs already.
        now.push(fissure("c", "Axi", 4, "Capture", "normal"));
        let watches = [saved, watch("added", "Axi", "Any", "any")];
        assert!(alerts.update(&now, &watches, true).is_empty());
        now.push(fissure("d", "Axi", 4, "Capture", "normal"));
        assert_eq!(ids(alerts.update(&now, &watches, true)), ["d"]);
        assert!(alerts.update(&now, &watches, true).is_empty());
    }

    #[test]
    fn notifications_off_silences_and_restarts_quietly() {
        let w = watch("w", "Any", "Any", "any");
        let mut alerts = FissureAlerts::default();
        alerts.update(&[], std::slice::from_ref(&w), true);
        let one = [fissure("a", "Lith", 1, "Capture", "normal")];
        assert!(alerts
            .update(&one, std::slice::from_ref(&w), false)
            .is_empty());
        assert!(alerts
            .update(&one, std::slice::from_ref(&w), true)
            .is_empty());
        let two = [
            fissure("a", "Lith", 1, "Capture", "normal"),
            fissure("b", "Neo", 3, "Defense", "normal"),
        ];
        assert_eq!(alerts.update(&two, &[w], true).len(), 1);
    }

    #[test]
    fn alert_text_for_one_or_many() {
        let one = fissure("a", "Axi", 4, "Capture", "hard");
        assert_eq!(
            alert_text(std::slice::from_ref(&one), one.expiry_ms - 3_725_000),
            Some((
                "Axi Capture · Steel Path".into(),
                "Node a — 1h 2m 5s left".into()
            ))
        );
        assert_eq!(
            alert_text(std::slice::from_ref(&one), one.expiry_ms + 1)
                .unwrap()
                .1,
            "Node a"
        );
        let many: Vec<_> = (0..7)
            .map(|i| fissure(&i.to_string(), "Lith", 1, "Spy", "storm"))
            .collect();
        let (title, body) = alert_text(&many, 0).unwrap();
        assert_eq!(title, "7 watched fissures");
        assert!(body.starts_with("Lith Spy Void Storm, "));
        assert!(body.ends_with(" and 2 more"));
        assert_eq!(alert_text(&[], 0), None);
    }

    #[test]
    fn durations_read_like_the_timers() {
        assert_eq!(format_duration(0), "—");
        assert_eq!(format_duration(65_000), "1m 5s");
        assert_eq!(format_duration(90_061_000), "1d 1h 1m");
    }
}
