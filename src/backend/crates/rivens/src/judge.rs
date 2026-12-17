//! What the riven overlay says about each stat of a read card, and whether a
//! reroll beat the original roll, from the [`RivenAnalysis`] of each roll.

use serde::Serialize;

use crate::analysis::closer;
use crate::{AlternativeResult, RivenAnalysis, VerdictLevel};

/// What a stat means for the weapon.
#[derive(Serialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum StatClass {
    /// A positive the weapon's recommendations want.
    Wanted,
    /// A positive they do not need, or any stat without an analysis.
    Neutral,
    /// A negative that does the weapon no harm.
    Safe,
    /// A negative the recommendations warn against.
    Harmful,
}

/// What a stat of the roll that `analysis` rated means: wanted when the best
/// alternative matched it, safe or harmful when negative.
pub fn stat_class(analysis: Option<&RivenAnalysis>, name: &str, positive: bool) -> StatClass {
    let Some(analysis) = analysis else {
        return StatClass::Neutral;
    };
    if !positive {
        return if analysis.safe_negatives_present.iter().any(|s| s == name) {
            StatClass::Safe
        } else {
            StatClass::Harmful
        };
    }
    if analysis.matched_positives.iter().any(|s| s == name) {
        StatClass::Wanted
    } else {
        StatClass::Neutral
    }
}

/// Whether the new roll of a comparison is the better one.
#[derive(Serialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum RollVerdict {
    Better,
    Same,
    Worse,
}

/// How good one roll of a comparison is.
#[derive(Serialize, Debug, Clone, Copy, PartialEq)]
pub struct RollRating {
    pub level: VerdictLevel,
    pub score: f32,
}

/// The new roll against the original one.
#[derive(Serialize, Debug, Clone, Copy, PartialEq)]
pub struct RollComparison {
    pub verdict: RollVerdict,
    pub rolled: RollRating,
    pub original: RollRating,
}

/// Compares the ratings of two rolls for the same weapon: the better verdict
/// wins, and with the same verdict the higher score.
pub fn compare_rolls(rolled: &RivenAnalysis, original: &RivenAnalysis) -> RollComparison {
    let rating = |analysis: &RivenAnalysis| RollRating {
        level: analysis.level,
        score: analysis.score,
    };
    let (rolled, original) = (rating(rolled), rating(original));
    let order = rolled
        .level
        .cmp(&original.level)
        .then(rolled.score.total_cmp(&original.score));
    RollComparison {
        verdict: match order {
            std::cmp::Ordering::Greater => RollVerdict::Better,
            std::cmp::Ordering::Equal => RollVerdict::Same,
            std::cmp::Ordering::Less => RollVerdict::Worse,
        },
        rolled,
        original,
    }
}

/// Orders a weapon's stat alternatives best fit first; equals keep the
/// database order. A roll only needs to fit one of them.
pub fn rank_alternatives(alternatives: &mut [AlternativeResult]) {
    alternatives.sort_by(|a, b| closer(b, a));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn analysis() -> RivenAnalysis {
        RivenAnalysis {
            weapon: "Tenora Prime".into(),
            matched_positives: vec!["Critical Chance".into()],
            missing_positives: vec!["Multishot / Toxin".into()],
            safe_negatives_present: vec!["Zoom".into()],
            harmful_negatives: vec!["Damage to Corpus".into()],
            harmless_negatives: vec!["Zoom".into()],
            score: 0.5,
            verdict: VerdictLevel::Mediocre.text().into(),
            level: VerdictLevel::Mediocre,
            notes: String::new(),
            alternatives: Vec::new(),
        }
    }

    #[test]
    fn rolled_stats_are_wanted_safe_harmful_or_neutral() {
        let a = analysis();
        assert_eq!(
            stat_class(Some(&a), "Critical Chance", true),
            StatClass::Wanted
        );
        assert_eq!(stat_class(Some(&a), "Multi-shot", true), StatClass::Neutral);
        assert_eq!(stat_class(Some(&a), "Zoom", false), StatClass::Safe);
        assert_eq!(
            stat_class(Some(&a), "Damage to Corpus", false),
            StatClass::Harmful
        );
        assert_eq!(stat_class(None, "Zoom", false), StatClass::Neutral);
    }

    #[test]
    fn the_better_rating_wins_a_comparison() {
        let rated = |level, score| RivenAnalysis {
            level,
            score,
            ..analysis()
        };
        let verdict = |rolled: &RivenAnalysis, original: &RivenAnalysis| {
            compare_rolls(rolled, original).verdict
        };
        let mediocre = rated(VerdictLevel::Mediocre, 1.0);
        let good = rated(VerdictLevel::Good, 0.67);
        assert_eq!(verdict(&good, &mediocre), RollVerdict::Better);
        assert_eq!(verdict(&mediocre, &good), RollVerdict::Worse);
        assert_eq!(verdict(&good, &good), RollVerdict::Same);
        let lower = rated(VerdictLevel::Mediocre, 0.67);
        assert_eq!(verdict(&mediocre, &lower), RollVerdict::Better);
    }

    /// Both rolls have the same wanted stats; only the negative differs.
    #[test]
    fn a_harmless_negative_beats_a_harmful_one() {
        let entry = crate::RivenEntry {
            weapon: "soma".into(),
            rolls: vec![vec![
                crate::Wanted::Must(vec!["Critical Chance".into()]),
                crate::Wanted::Must(vec!["Critical Damage".into()]),
            ]],
            harmless_negatives: vec!["Zoom".into()],
            notes: String::new(),
        };
        let roll = |negative: &str| {
            let positives = ["Critical Chance".to_string(), "Critical Damage".to_string()];
            crate::analyze(&entry, &positives, &[negative.to_string()])
        };
        let comparison = compare_rolls(&roll("Zoom"), &roll("Fire Rate"));
        assert_eq!(comparison.verdict, RollVerdict::Better);
        assert_eq!(comparison.rolled.level, VerdictLevel::Great);
        assert_eq!(comparison.original.level, VerdictLevel::Mediocre);
    }

    #[test]
    fn alternatives_rank_best_fit_first_keeping_ties_in_order() {
        let alt = |label: &str, score: f32| AlternativeResult {
            label: label.into(),
            matched: Vec::new(),
            missing: Vec::new(),
            unneeded: Vec::new(),
            wanted: 2,
            score,
            verdict: String::new(),
            level: VerdictLevel::Bad,
        };
        let mut alts = vec![
            alt("Option 1", 0.5),
            alt("Option 2", 1.0),
            alt("Option 3", 0.5),
        ];
        rank_alternatives(&mut alts);
        let labels: Vec<&str> = alts.iter().map(|a| a.label.as_str()).collect();
        assert_eq!(labels, ["Option 2", "Option 1", "Option 3"]);
    }
}
