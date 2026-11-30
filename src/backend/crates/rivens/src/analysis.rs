//! How a roll compares with the database's recommendations for its weapon.

use crate::RivenEntry;

/// How a roll scores against one alternative of the recommendations.
#[derive(serde::Serialize, Clone)]
pub struct AlternativeResult {
    pub label: String, // "Option 1", "Option 2", etc.
    pub matched: Vec<String>,
    pub missing: Vec<String>,
    pub score: f32,
    pub verdict: String,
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
    pub notes: String,
    pub alternatives: Vec<AlternativeResult>, // one per "or" path
}

/// Scores the rolled `positives` and `negatives` (full stat names, such as
/// "Critical Damage") against `entry`. Every "or" alternative is scored on
/// its own; the best one is the result.
pub fn analyze(entry: &RivenEntry, positives: &[String], negatives: &[String]) -> RivenAnalysis {
    let normalize = |s: &str| s.to_lowercase();

    // Score every "or" alternative independently — collect all results, pick best.
    let make_verdict = |s: f32, neg_ok: bool| -> String {
        match (s, neg_ok) {
            (s, true) if s >= 0.80 => "GREAT ROLL — Consider keeping".into(),
            (s, true) if s >= 0.60 => "GOOD ROLL — Decent for selling".into(),
            (s, _) if s >= 0.40 => "MEDIOCRE — Keep rolling".into(),
            _ => "BAD ROLL — Keep rolling".into(),
        }
    };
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
        all_alternatives.push(AlternativeResult {
            label,
            matched: m.clone(),
            missing: ms.clone(),
            score: s,
            verdict: make_verdict(s, neg_ok_pre),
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

    let verdict = match (score, neg_ok) {
        (s, true) if s >= 0.80 => "GREAT ROLL — Consider keeping".to_string(),
        (s, true) if s >= 0.60 => "GOOD ROLL — Decent for selling".to_string(),
        (s, _) if s >= 0.40 => "MEDIOCRE — Keep rolling".to_string(),
        _ => "BAD ROLL — Keep rolling".to_string(),
    };

    RivenAnalysis {
        weapon: entry.weapon.clone(),
        matched_positives: matched,
        missing_positives: missing,
        safe_negatives_present: safe_present,
        harmful_negatives: harmful,
        total_wanted: total,
        score,
        verdict,
        notes: entry.notes.clone(),
        alternatives: all_alternatives,
    }
}
