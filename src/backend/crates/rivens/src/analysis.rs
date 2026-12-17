//! How a roll compares with the database's recommendations for its weapon.

use crate::parse::Wanted;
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
pub const ROLL_STATS: [RollStat; 50] = [
    stat("Critical Damage"),
    stat("Critical Chance"),
    stat("Multishot"),
    stat("Base Damage"),
    stat("Fire Rate"),
    stat("Status Chance"),
    stat("Status Damage"),
    stat("Status Duration"),
    stat("Toxicity"),
    stat("Heat"),
    stat("Electricity"),
    stat("Cold"),
    stat("Corrosive"),
    stat("Viral"),
    stat("Blast"),
    stat("Gas"),
    stat("Magnetic"),
    stat("Radiation"),
    stat("Weak Point Damage"),
    stat("Weak Point Critical Chance"),
    stat("Punch Through"),
    stat("Reload Speed"),
    stat("Magazine Reloaded when Holstered"),
    stat("Magazine Size"),
    stat("Ammo Maximum"),
    stat("Ammo Efficiency"),
    stat("Projectile Flight Speed"),
    multiplier("Damage to Infested"),
    multiplier("Damage to Grineer"),
    multiplier("Damage to Corpus"),
    multiplier("Damage to Orokin"),
    multiplier("Damage to Scaldra"),
    multiplier("Damage to Techrot"),
    stat("Attack Speed"),
    stat("Range"),
    stat("Combo Count Chance"),
    stat("Combo Duration"),
    stat("Initial Combo"),
    stat("Heavy Attack Efficiency"),
    stat("Heavy Attack Damage"),
    stat("Heavy Attack Wind Up Speed"),
    stat("Slam Attack Damage"),
    stat("Finisher Damage"),
    stat("Slide Critical Chance"),
    stat("Parry Angle"),
    stat("Zoom"),
    stat("Recoil"),
    stat("Puncture"),
    stat("Impact"),
    stat("Slash"),
];

/// How many positive stats a riven can have.
const MAX_POSITIVES: usize = 3;

/// How a roll compares with one of the good rolls for its weapon.
#[derive(serde::Serialize, Clone)]
pub struct AlternativeResult {
    pub label: String, // "Option 1", "Option 2", etc.
    /// The stats it has that the good roll wants.
    pub matched: Vec<String>,
    /// What it still lacks, each a stat, a choice ("Multishot / Heat") or a
    /// number of choices ("2 of Multishot / Heat / Cold").
    pub missing: Vec<String>,
    /// The positives the good roll has no use for.
    pub unneeded: Vec<String>,
    /// How many positives the good roll has.
    pub wanted: usize,
    /// The share of them the roll has.
    pub score: f32,
    pub verdict: String,
    pub level: VerdictLevel,
}

/// How good a roll is. The legend of the sheet calls a riven good when it has
/// two wanted positives, a harmless negative and no third positive that is
/// dead weight.
#[derive(serde::Serialize, Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
pub enum VerdictLevel {
    Bad,
    Mediocre,
    Good,
    Great,
}

impl VerdictLevel {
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
    /// Every stat the best alternative has a use for.
    #[serde(skip)]
    pub useful_positives: Vec<String>,
    pub safe_negatives_present: Vec<String>,
    pub harmful_negatives: Vec<String>,
    /// The negatives that do the weapon no harm, rolled or not.
    pub harmless_negatives: Vec<String>,
    pub score: f32,
    pub verdict: String,
    pub level: VerdictLevel,
    pub notes: String,
    pub alternatives: Vec<AlternativeResult>, // one per "or" path
}

/// Compares the rolled `positives` and `negatives` (full stat names, such as
/// "Critical Damage") with `entry`. Every good roll is compared on its own;
/// the one the roll comes closest to is the result.
pub fn analyze(entry: &RivenEntry, positives: &[String], negatives: &[String]) -> RivenAnalysis {
    let (safe, harmful): (Vec<String>, Vec<String>) = negatives
        .iter()
        .cloned()
        .partition(|negative| contains(&entry.harmless_negatives, negative));
    let harmless_negative = !safe.is_empty() && harmful.is_empty();

    let alternatives: Vec<AlternativeResult> = entry
        .rolls
        .iter()
        .enumerate()
        .map(|(index, roll)| {
            let label = if entry.rolls.len() == 1 {
                "Build".to_string()
            } else {
                format!("Option {}", index + 1)
            };
            compare(label, roll, positives, harmless_negative)
        })
        .collect();
    // The first of equals, as the sheet lists them.
    let best = (0..alternatives.len())
        .rev()
        .max_by(|&a, &b| closer(&alternatives[a], &alternatives[b]));
    let useful_positives = best.map_or_else(Vec::new, |best| {
        let options = entry.rolls[best].iter().flat_map(Wanted::options);
        options.cloned().collect()
    });
    let best = best.map(|best| &alternatives[best]);
    let level = best.map_or(VerdictLevel::Bad, |best| best.level);
    RivenAnalysis {
        weapon: entry.weapon.clone(),
        matched_positives: best.map_or_else(Vec::new, |best| best.matched.clone()),
        missing_positives: best.map_or_else(Vec::new, |best| best.missing.clone()),
        useful_positives,
        safe_negatives_present: safe,
        harmful_negatives: harmful,
        harmless_negatives: entry.harmless_negatives.clone(),
        score: best.map_or(0.0, |best| best.score),
        verdict: level.text().to_string(),
        level,
        notes: entry.notes.clone(),
        alternatives,
    }
}

fn contains(stats: &[String], name: &str) -> bool {
    stats.iter().any(|stat| stat.eq_ignore_ascii_case(name))
}

/// Which of two comparisons the roll comes closer to, by verdict and then by
/// how many wanted stats it has.
pub(crate) fn closer(a: &AlternativeResult, b: &AlternativeResult) -> std::cmp::Ordering {
    a.level.cmp(&b.level).then(a.score.total_cmp(&b.score))
}

/// Compares the positives with one good roll. A stat on its own is a must. The
/// lists fill the roll up to [`MAX_POSITIVES`], at least one stat from each.
fn compare(
    label: String,
    roll: &[Wanted],
    positives: &[String],
    harmless_negative: bool,
) -> AlternativeResult {
    let mut left: Vec<String> = positives.to_vec();
    let mut matched: Vec<String> = Vec::new();
    let mut missing: Vec<String> = Vec::new();
    let mut take = |options: &[String]| -> bool {
        let Some(at) = left.iter().position(|stat| contains(options, stat)) else {
            return false;
        };
        matched.push(left.remove(at));
        true
    };

    let mut musts = 0;
    let mut has_every_must = true;
    for word in roll {
        if let Wanted::Must(options) = word {
            musts += 1;
            if !take(options) {
                has_every_must = false;
                missing.push(options.join(" / "));
            }
        }
    }
    // The list with the fewest of the rolled stats goes first, so a stat that
    // two lists name is not taken from the one that needs it.
    let mut lists: Vec<&[String]> = roll
        .iter()
        .filter_map(|word| match word {
            Wanted::List(options) => Some(options.as_slice()),
            Wanted::Must(_) => None,
        })
        .collect();
    let rolled = |options: &[String]| positives.iter().filter(|p| contains(options, p)).count();
    lists.sort_by_key(|options| rolled(options));
    let mut lacking: Vec<&[String]> = Vec::new();
    for options in &lists {
        if !take(options) {
            lacking.push(options);
        }
    }
    let wanted = if lists.is_empty() {
        musts
    } else {
        (musts + lists.len()).max(MAX_POSITIVES)
    };
    let mut open = wanted - musts - lists.len();
    while open > 0 && lists.iter().any(|options| take(options)) {
        open -= 1;
    }

    let choices = |lists: &[&[String]]| {
        let mut names: Vec<&str> = Vec::new();
        for name in lists.iter().copied().flatten() {
            if !contains(&matched, name) && !names.contains(&name.as_str()) {
                names.push(name);
            }
        }
        names.join(" / ")
    };
    match lists[..] {
        // One list: say once how many are still to come from it.
        [list] if !lacking.is_empty() || open > 0 => {
            let count = open + lacking.len();
            let names = choices(&[list]);
            missing.push(if count > 1 {
                format!("{count} of {names}")
            } else {
                names
            });
        }
        [_] => {}
        _ => {
            missing.extend(lacking.iter().map(|list| choices(&[list])));
            missing.extend((0..open.min(1)).map(|_| {
                let names = choices(&lists);
                if open > 1 {
                    format!("{open} of {names}")
                } else {
                    names
                }
            }));
        }
    }

    // A stat the good roll wants is no dead weight, also when another one of
    // the same list already counts.
    left.retain(|stat| !roll.iter().any(|word| contains(word.options(), stat)));
    let enough = matched.len() >= wanted.min(2);
    let level = if !enough {
        VerdictLevel::Bad
    } else if !harmless_negative || !left.is_empty() || !has_every_must {
        VerdictLevel::Mediocre
    } else if matched.len() == wanted {
        VerdictLevel::Great
    } else {
        VerdictLevel::Good
    };
    AlternativeResult {
        label,
        score: matched.len() as f32 / wanted.max(1) as f32,
        matched,
        missing,
        unneeded: left,
        wanted,
        verdict: level.text().to_string(),
        level,
    }
}

#[cfg(test)]
mod tests {
    use super::{VerdictLevel, ROLL_STATS};
    use crate::parse::{is_known_stat, RIVEN_ABBREVIATIONS};

    #[test]
    fn the_analyzer_offers_every_stat_the_sheet_can_name() {
        for (_, name) in RIVEN_ABBREVIATIONS {
            assert!(ROLL_STATS.iter().any(|stat| stat.name == *name), "{name}");
        }
        for stat in ROLL_STATS {
            assert_eq!(
                stat.multiplier,
                stat.name.starts_with("Damage to"),
                "{}",
                stat.name
            );
        }
        assert!(is_known_stat("Blast"));
        assert!(!is_known_stat("CORRO"));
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
