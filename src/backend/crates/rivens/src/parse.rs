//! Reading the CSV of one tab.

use std::collections::HashMap;

pub(crate) static RIVEN_ABBREVIATIONS: &[(&str, &str)] = &[
    ("CD", "Critical Damage"),
    ("CC", "Critical Chance"),
    ("MS", "Multishot"),
    ("DMG", "Base Damage"),
    ("FR", "Fire Rate"),
    ("SC", "Status Chance"),
    ("TOX", "Toxicity"),
    ("HEAT", "Heat"),
    ("ELEC", "Electricity"),
    ("COLD", "Cold"),
    ("PT", "Punch Through"),
    ("RLS", "Reload Speed"),
    ("MAG", "Magazine Size"),
    ("AMMO", "Ammo Maximum"),
    ("ZOOM", "Zoom"),
    ("REC", "Recoil"),
    ("SLASH", "Slash"),
    ("PUNC", "Puncture"),
    ("IMP", "Impact"),
    ("PFS", "Projectile Flight Speed"),
    ("SD", "Status Duration"),
    ("DTI", "Damage to Infested"),
    ("DTG", "Damage to Grineer"),
    ("DTC", "Damage to Corpus"),
    ("RLS", "Reload Speed"),
    ("AS", "Attack Speed"),
    ("RANGE", "Range"),
    ("IC", "Initial Combo"),
    ("CC", "Combo Count Chance"),
    ("EFF", "Heavy Attack Efficiency"),
    ("SLIDE", "Slide Critical Chance"),
    ("FIN", "Finisher Damage"),
    ("HA", "Heavy Attack Damage"),
    ("SLAM", "Slam Attack"),
];

/// Expand all-caps abbreviations in a notes string using the abbreviations table.
/// "PUNC gives 5%CC" → "Puncture gives 5% Critical Chance"
fn expand_abbrevs_in_notes(notes: &str) -> String {
    let bytes = notes.as_bytes();
    let mut result = String::with_capacity(notes.len() * 2);
    let mut last = 0;
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i].is_ascii_uppercase() {
            let start = i;
            while i < bytes.len() && bytes[i].is_ascii_uppercase() {
                i += 1;
            }
            // Only expand if surrounded by non-alphabetic chars (word boundary)
            let prev_alpha = start > 0 && bytes[start - 1].is_ascii_alphabetic();
            let next_alpha = i < bytes.len() && bytes[i].is_ascii_alphabetic();
            if !prev_alpha && !next_alpha {
                let word = &notes[start..i];
                if let Some((_, full)) = RIVEN_ABBREVIATIONS.iter().find(|(a, _)| *a == word) {
                    result.push_str(&notes[last..start]);
                    result.push_str(full);
                    last = i;
                }
            }
        } else {
            i += 1;
        }
    }
    result.push_str(&notes[last..]);
    result
}

fn riven_abbrev_to_full(abbrev: &str) -> String {
    let up = abbrev.trim().to_uppercase();
    RIVEN_ABBREVIATIONS
        .iter()
        .find(|(a, _)| *a == up.as_str())
        .map(|(_, f)| f.to_string())
        .unwrap_or_else(|| abbrev.to_string())
}

/// Parse spreadsheet stat string into alternatives, each containing slot groups.
/// "or" = completely separate valid build paths — scored independently.
/// Space-separated = each token is its own required slot.
/// Slash-separated = any one of these fills that slot.
///
/// "TOX DTC or TOX DTG or CD MS/TOX/FR" →
///   [ [[TOX],[DTC]], [[TOX],[DTG]], [[CD],[MS,TOX,FR]] ]
fn parse_stat_alternatives(s: &str) -> Vec<Vec<Vec<String>>> {
    let without_note = s.split('(').next().unwrap_or(s);
    let mut alternatives: Vec<Vec<Vec<String>>> = Vec::new();
    for alt in without_note.split(" or ") {
        let mut groups: Vec<Vec<String>> = Vec::new();
        for token in alt.split_whitespace() {
            let options: Vec<String> = token
                .split('/')
                .filter_map(|t| {
                    let t = t.trim();
                    if t.is_empty() {
                        None
                    } else {
                        Some(riven_abbrev_to_full(t))
                    }
                })
                .collect();
            if !options.is_empty() {
                groups.push(options);
            }
        }
        if !groups.is_empty() {
            alternatives.push(groups);
        }
    }
    if alternatives.is_empty() {
        alternatives.push(vec![]);
    }
    alternatives
}

/// Every slot group across all alternatives, without duplicates.
fn parse_stat_groups(s: &str) -> Vec<Vec<String>> {
    let alts = parse_stat_alternatives(s);
    let mut all: Vec<Vec<String>> = Vec::new();
    for alt in alts {
        for group in alt {
            if !all.iter().any(|g| g == &group) {
                all.push(group);
            }
        }
    }
    all
}

/// Every stat named in a spreadsheet cell, across all its groups, without
/// duplicates.
fn parse_riven_stat_str(s: &str) -> Vec<String> {
    let mut result = Vec::new();
    for group in parse_stat_groups(s) {
        for stat in group {
            if !result.contains(&stat) {
                result.push(stat);
            }
        }
    }
    result
}

fn csv_split_line(line: &str) -> Vec<String> {
    let mut fields = Vec::new();
    let mut cur = String::new();
    let mut in_q = false;
    for ch in line.chars() {
        match ch {
            '"' => in_q = !in_q,
            ',' if !in_q => {
                fields.push(cur.trim().to_string());
                cur = String::new();
            }
            c => cur.push(c),
        }
    }
    fields.push(cur.trim().to_string());
    fields
}

/// What the database recommends for one weapon.
#[derive(Debug, serde::Serialize, serde::Deserialize, Clone, PartialEq)]
pub struct RivenEntry {
    pub weapon: String,
    /// Outer Vec = "or" alternatives (each is a completely separate valid build).
    /// Middle Vec = slot groups within that alternative.
    /// Inner Vec  = options for that slot (slash-separated).
    /// "TOX DTC or TOX DTG" → [[[TOX],[DTC]], [[TOX],[DTG]]]
    pub stat_alternatives: Vec<Vec<Vec<String>>>,
    /// Every slot group across all alternatives, without duplicates.
    pub stat_groups: Vec<Vec<String>>,
    pub safe_negatives: Vec<String>,
    pub notes: String,
}

/// The weapons of one tab, by lower-case name.
pub fn parse_tab(csv: &str) -> HashMap<String, RivenEntry> {
    let mut map = HashMap::new();
    let mut lines = csv.lines();

    // Read header to find which column holds "NEGATIVE STATS:" — it varies by tab
    let header = match lines.next() {
        Some(h) => h,
        None => return map,
    };
    let hf = csv_split_line(header);
    let neg_col = hf
        .iter()
        .position(|c| c.trim().to_lowercase().contains("negative"))
        .unwrap_or(5);
    let notes_col = hf
        .iter()
        .position(|c| c.trim().to_lowercase().contains("note"))
        .unwrap_or(8);

    for line in lines {
        let f = csv_split_line(line);
        if f.len() < neg_col + 1 {
            continue;
        }
        let weapon = f[0].trim().to_lowercase();
        if weapon.is_empty() {
            continue;
        }
        let stat_alternatives = parse_stat_alternatives(&f[1]);
        let stat_groups = parse_stat_groups(&f[1]);
        let safe_neg = parse_riven_stat_str(&f[neg_col]);
        let raw_notes = f
            .get(notes_col)
            .map(|s| s.trim().trim_matches('"').to_string())
            .unwrap_or_default();
        let notes = expand_abbrevs_in_notes(&raw_notes);
        map.insert(
            weapon.clone(),
            RivenEntry {
                weapon,
                stat_alternatives,
                stat_groups,
                safe_negatives: safe_neg,
                notes,
            },
        );
    }
    map
}
