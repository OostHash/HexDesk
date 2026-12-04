//! What the riven overlay says about each stat of a read card, and whether a
//! reroll beat the original roll, from the roll's [`RivenAnalysis`].

use std::collections::BTreeSet;

use serde::Serialize;

use crate::{AlternativeResult, RivenAnalysis};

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

/// A stat of the new roll: wanted when the best alternative matched it, safe
/// or harmful when negative.
pub fn rolled_stat_class(
    analysis: Option<&RivenAnalysis>,
    name: &str,
    positive: bool,
) -> StatClass {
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

/// Every stat the best alternative wants: the matched ones and each name of
/// a missing choice ("Multishot / Toxin").
fn wanted_names(analysis: &RivenAnalysis) -> BTreeSet<&str> {
    analysis
        .matched_positives
        .iter()
        .map(String::as_str)
        .chain(
            analysis
                .missing_positives
                .iter()
                .flat_map(|group| group.split(" / ").map(str::trim)),
        )
        .collect()
}

/// A stat of the original roll in a comparison. The analysis is of the new
/// roll, so a positive is wanted when the recommendations want it at all,
/// and a negative the new roll does not have is neutral rather than harmful.
pub fn original_stat_class(
    analysis: Option<&RivenAnalysis>,
    name: &str,
    positive: bool,
) -> StatClass {
    let Some(analysis) = analysis else {
        return StatClass::Neutral;
    };
    if !positive {
        return if analysis.safe_negatives_present.iter().any(|s| s == name) {
            StatClass::Safe
        } else {
            StatClass::Neutral
        };
    }
    if wanted_names(analysis).contains(name) {
        StatClass::Wanted
    } else {
        StatClass::Neutral
    }
}

/// Which of the two rolls of a comparison has more wanted stats.
#[derive(Serialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum RollVerdict {
    Better,
    Same,
    Worse,
}

/// The new roll against the original one, counted in wanted stats.
#[derive(Serialize, Debug, Clone, Copy, PartialEq, Eq)]
pub struct RollComparison {
    pub verdict: RollVerdict,
    pub new_wanted: usize,
    pub original_wanted: usize,
}

/// Compares the new roll's stats with the original's; each stat is its name
/// and whether it is positive.
pub fn compare_rolls(
    analysis: &RivenAnalysis,
    rolled: &[(&str, bool)],
    original: &[(&str, bool)],
) -> RollComparison {
    let count = |stats: &[(&str, bool)], class: &dyn Fn(&str, bool) -> StatClass| {
        stats
            .iter()
            .filter(|(name, positive)| class(name, *positive) == StatClass::Wanted)
            .count()
    };
    let new_wanted = count(rolled, &|n, p| rolled_stat_class(Some(analysis), n, p));
    let original_wanted = count(original, &|n, p| original_stat_class(Some(analysis), n, p));
    let verdict = match new_wanted.cmp(&original_wanted) {
        std::cmp::Ordering::Greater => RollVerdict::Better,
        std::cmp::Ordering::Less => RollVerdict::Worse,
        std::cmp::Ordering::Equal => RollVerdict::Same,
    };
    RollComparison {
        verdict,
        new_wanted,
        original_wanted,
    }
}

/// Orders a weapon's stat alternatives best fit first; equal scores keep the
/// database order. A roll only needs to fit one of them.
pub fn rank_alternatives(alternatives: &mut [AlternativeResult]) {
    alternatives.sort_by(|a, b| {
        b.score
            .partial_cmp(&a.score)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::VerdictLevel;

    fn analysis() -> RivenAnalysis {
        RivenAnalysis {
            weapon: "Tenora Prime".into(),
            matched_positives: vec!["Critical Chance".into()],
            missing_positives: vec!["Multishot / Toxin".into()],
            safe_negatives_present: vec!["Zoom".into()],
            harmful_negatives: vec!["Damage to Corpus".into()],
            total_wanted: 2,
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
            rolled_stat_class(Some(&a), "Critical Chance", true),
            StatClass::Wanted
        );
        assert_eq!(
            rolled_stat_class(Some(&a), "Multi-shot", true),
            StatClass::Neutral
        );
        assert_eq!(rolled_stat_class(Some(&a), "Zoom", false), StatClass::Safe);
        assert_eq!(
            rolled_stat_class(Some(&a), "Damage to Corpus", false),
            StatClass::Harmful
        );
        assert_eq!(rolled_stat_class(None, "Zoom", false), StatClass::Neutral);
    }

    #[test]
    fn the_original_roll_counts_every_wanted_choice() {
        let a = analysis();
        assert_eq!(
            original_stat_class(Some(&a), "Toxin", true),
            StatClass::Wanted
        );
        assert_eq!(
            original_stat_class(Some(&a), "Multishot", true),
            StatClass::Wanted
        );
        assert_eq!(
            original_stat_class(Some(&a), "Multi-shot", true),
            StatClass::Neutral
        );
        assert_eq!(
            original_stat_class(Some(&a), "Zoom", false),
            StatClass::Safe
        );
        assert_eq!(
            original_stat_class(Some(&a), "Damage to Corpus", false),
            StatClass::Neutral
        );
    }

    #[test]
    fn a_reroll_is_compared_in_wanted_stats() {
        let a = analysis();
        let compare = |rolled: &[(&str, bool)], original: &[(&str, bool)]| {
            compare_rolls(&a, rolled, original)
        };
        let better = compare(&[("Critical Chance", true)], &[("Zoom", false)]);
        assert_eq!(better.verdict, RollVerdict::Better);
        assert_eq!((better.new_wanted, better.original_wanted), (1, 0));
        assert_eq!(
            compare(&[("Critical Chance", true)], &[("Toxin", true)]).verdict,
            RollVerdict::Same
        );
        assert_eq!(compare(&[], &[("Toxin", true)]).verdict, RollVerdict::Worse);
    }

    #[test]
    fn alternatives_rank_best_fit_first_keeping_ties_in_order() {
        let alt = |label: &str, score: f32| AlternativeResult {
            label: label.into(),
            matched: Vec::new(),
            missing: Vec::new(),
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
