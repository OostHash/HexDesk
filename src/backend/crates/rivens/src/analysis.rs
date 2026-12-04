//! How a roll compares with the database's recommendations for its weapon.

use crate::RivenEntry;

/// One stat the analyzer offers for a roll, named as the riven database
/// names it.
#[derive(serde::Serialize, Debug, Clone, Copy, PartialEq, Eq)]
pub struct RollStat {
    pub name: &'static str,
    /// The game shows it as a multiplier ("x1.07") instead of a percentage.
    pub multiplier: bool,
}

const fn stat(name: &'static str) -> RollStat {
    RollStat {
        name,
        multiplier: false,
    }
}

const fn multiplier(name: &'static str) -> RollStat {
    RollStat {
        name,
        multiplier: true,
    }
}

/// Every stat a roll can have, in the order the analyzer lists them; the
/// sign is chosen per roll.
pub const ROLL_STATS: [RollStat; 30] = [
    stat("Critical Damage"),
    stat("Critical Chance"),
    stat("Multishot"),
    stat("Base Damage"),
    stat("Fire Rate"),
    stat("Status Chance"),
    stat("Toxicity"),
    stat("Heat"),
    stat("Electricity"),
    stat("Cold"),
    stat("Punch Through"),
    stat("Reload Speed"),
    stat("Magazine Size"),
    stat("Projectile Flight Speed"),
    stat("Status Duration"),
    multiplier("Damage to Infested"),
    multiplier("Damage to Grineer"),
    multiplier("Damage to Corpus"),
    stat("Attack Speed"),
    stat("Range"),
    stat("Combo Count Chance"),
    stat("Initial Combo"),
    stat("Heavy Attack Efficiency"),
    stat("Slide Critical Chance"),
    stat("Zoom"),
    stat("Recoil"),
    stat("Puncture"),
    stat("Impact"),
    stat("Slash"),
    stat("Ammo Maximum"),
];

/// How a roll scores against one alternative of the recommendations.
#[derive(serde::Serialize, Clone)]
pub struct AlternativeResult {
    pub label: String, // "Option 1", "Option 2", etc.
    pub matched: Vec<String>,
    pub missing: Vec<String>,
    pub score: f32,
    pub verdict: String,
    pub level: VerdictLevel,
}

/// How good a roll is, from the share of wanted stats it has and whether it
/// rolled a harmful negative.
#[derive(serde::Serialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum VerdictLevel {
    Great,
    Good,
    Mediocre,
    Bad,
}

impl VerdictLevel {
    /// The level of a roll with `score` of the wanted stats. A harmful
    /// negative keeps a roll from being great or good.
    pub fn of(score: f32, no_harmful_negatives: bool) -> VerdictLevel {
        match (score, no_harmful_negatives) {
            (s, true) if s >= 0.80 => VerdictLevel::Great,
            (s, true) if s >= 0.60 => VerdictLevel::Good,
            (s, _) if s >= 0.40 => VerdictLevel::Mediocre,
            _ => VerdictLevel::Bad,
        }
    }

    /// The verdict shown for the level.
    pub fn text(self) -> &'static str {
        match self {
            VerdictLevel::Great => "GREAT ROLL — Consider keeping",
            VerdictLevel::Good => "GOOD ROLL — Decent for selling",
            VerdictLevel::Mediocre => "MEDIOCRE — Keep rolling",
            VerdictLevel::Bad => "BAD ROLL — Keep rolling",
        }
    }

    /// The level of a saved roll's verdict text, which [`VerdictLevel::text`]
    /// wrote. Text it did not write is [`VerdictLevel::Bad`].
    pub fn from_text(verdict: &str) -> VerdictLevel {
        if verdict.starts_with("GREAT") {
            VerdictLevel::Great
        } else if verdict.starts_with("GOOD") {
            VerdictLevel::Good
        } else if verdict.starts_with("MED") {
            VerdictLevel::Mediocre
        } else {
            VerdictLevel::Bad
        }
    }
}

/// How a roll compares with the recommendations for its weapon.
#[derive(serde::Serialize)]
pub struct RivenAnalysis {
    pub weapon: String,
    pub matched_positives: Vec<String>, // best alternative
    pub missing_positives: Vec<String>, // best alternative
    pub safe_negatives_present: Vec<String>,
    pub harmful_negatives: Vec<String>,
    pub total_wanted: usize,
    pub score: f32,
    pub verdict: String,
    pub level: VerdictLevel,
    pub notes: String,
    pub alternatives: Vec<AlternativeResult>, // one per "or" path
}

/// Scores the rolled `positives` and `negatives` (full stat names, such as
/// "Critical Damage") against `entry`. Every "or" alternative is scored on
/// its own; the best one is the result.
pub fn analyze(entry: &RivenEntry, positives: &[String], negatives: &[String]) -> RivenAnalysis {
    let normalize = |s: &str| s.to_lowercase();

    // Score every "or" alternative independently — collect all results, pick best.
    // neg_ok = no harmful negatives rolled (i.e. rolled negs are NOT in the bad list)
    let neg_ok_pre = negatives.iter().all(|neg| {
        !entry
            .safe_negatives
            .iter()
            .any(|s| normalize(s) == normalize(neg))
    });

    let mut all_alternatives: Vec<AlternativeResult> = Vec::new();
    let mut best_matched: Vec<String> = Vec::new();
    let mut best_missing: Vec<String> = Vec::new();
    let mut best_score: f32 = -1.0_f32;

    for (idx, alternative) in entry.stat_alternatives.iter().enumerate() {
        if alternative.is_empty() {
            continue;
        }
        let mut m: Vec<String> = Vec::new();
        let mut ms: Vec<String> = Vec::new();
        for group in alternative {
            let hit = positives
                .iter()
                .find(|p| group.iter().any(|g| normalize(g) == normalize(p)));
            if let Some(stat) = hit {
                m.push(stat.clone());
            } else {
                ms.push(group.join(" / "));
            }
        }
        let s = m.len() as f32 / alternative.len() as f32;
        let label = if entry.stat_alternatives.len() == 1 {
            "Build".to_string()
        } else {
            format!("Option {}", idx + 1)
        };
        let level = VerdictLevel::of(s, neg_ok_pre);
        all_alternatives.push(AlternativeResult {
            label,
            matched: m.clone(),
            missing: ms.clone(),
            score: s,
            verdict: level.text().to_string(),
            level,
        });
        let better = s > best_score || (s == best_score && m.len() > best_matched.len());
        if better {
            best_score = s;
            best_matched = m;
            best_missing = ms;
        }
    }

    let matched = best_matched;
    let missing = best_missing;
    let score = if best_score < 0.0 { 0.0 } else { best_score };
    let total = entry
        .stat_alternatives
        .iter()
        .map(|a| a.len())
        .min()
        .unwrap_or(1)
        .max(1);

    // The spreadsheet "NEGATIVE STATS" column lists HARMFUL negatives to avoid.
    // Any negative NOT in that list is safe (doesn't matter for this weapon).
    let mut safe_present: Vec<String> = Vec::new();
    let mut harmful: Vec<String> = Vec::new();
    for neg in negatives {
        if entry
            .safe_negatives
            .iter()
            .any(|s| normalize(s) == normalize(neg))
        {
            harmful.push(neg.clone()); // listed = BAD for this weapon
        } else {
            safe_present.push(neg.clone()); // not listed = safe/irrelevant
        }
    }
    let neg_ok = harmful.is_empty();

    let level = VerdictLevel::of(score, neg_ok);

    RivenAnalysis {
        weapon: entry.weapon.clone(),
        matched_positives: matched,
        missing_positives: missing,
        safe_negatives_present: safe_present,
        harmful_negatives: harmful,
        total_wanted: total,
        score,
        verdict: level.text().to_string(),
        level,
        notes: entry.notes.clone(),
        alternatives: all_alternatives,
    }
}

#[cfg(test)]
mod tests {
    use super::{VerdictLevel, ROLL_STATS};

    #[test]
    fn every_roll_stat_is_a_stat_the_database_names() {
        for stat in ROLL_STATS {
            assert!(
                crate::parse::RIVEN_ABBREVIATIONS
                    .iter()
                    .any(|(_, name)| *name == stat.name),
                "{} is not a database stat",
                stat.name
            );
            assert_eq!(
                stat.multiplier,
                stat.name.starts_with("Damage to"),
                "{}",
                stat.name
            );
        }
    }

    #[test]
    fn a_harmful_negative_keeps_a_roll_from_great_or_good() {
        assert_eq!(VerdictLevel::of(0.8, true), VerdictLevel::Great);
        assert_eq!(VerdictLevel::of(0.6, true), VerdictLevel::Good);
        assert_eq!(VerdictLevel::of(0.9, false), VerdictLevel::Mediocre);
        assert_eq!(VerdictLevel::of(0.4, true), VerdictLevel::Mediocre);
        assert_eq!(VerdictLevel::of(0.39, true), VerdictLevel::Bad);
    }

    #[test]
    fn a_saved_verdict_text_reads_back_as_its_level() {
        for level in [
            VerdictLevel::Great,
            VerdictLevel::Good,
            VerdictLevel::Mediocre,
            VerdictLevel::Bad,
        ] {
            assert_eq!(VerdictLevel::from_text(level.text()), level);
        }
        assert_eq!(VerdictLevel::from_text(""), VerdictLevel::Bad);
    }
}
