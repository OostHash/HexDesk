//! Reading the CSV of one tab.

use std::collections::HashMap;

/// The abbreviations of the sheet's legend, with how HexDesk names each stat.
/// The sheet writes them in any case.
pub(crate) static RIVEN_ABBREVIATIONS: &[(&str, &str)] = &[
    ("CD", "Critical Damage"),
    ("CC", "Critical Chance"),
    ("MS", "Multishot"),
    ("DMG", "Base Damage"),
    ("FR", "Fire Rate"),
    ("SC", "Status Chance"),
    ("SD", "Status Duration"),
    ("SDMG", "Status Damage"),
    ("TOX", "Toxicity"),
    ("HEAT", "Heat"),
    ("ELEC", "Electricity"),
    ("COLD", "Cold"),
    ("CORRO", "Corrosive"),
    ("VIRAL", "Viral"),
    ("WEAKDMG", "Weak Point Damage"),
    ("PT", "Punch Through"),
    ("RLS", "Reload Speed"),
    ("MAG", "Magazine Size"),
    ("AMMO", "Ammo Maximum"),
    ("AEFF", "Ammo Efficiency"),
    ("ZOOM", "Zoom"),
    ("REC", "Recoil"),
    ("RECOIL", "Recoil"),
    ("SLASH", "Slash"),
    ("PUNC", "Puncture"),
    ("IMP", "Impact"),
    ("PFS", "Projectile Flight Speed"),
    ("DTI", "Damage to Infested"),
    ("DTG", "Damage to Grineer"),
    ("DTC", "Damage to Corpus"),
    ("DTO", "Damage to Orokin"),
    ("DTS", "Damage to Scaldra"),
    ("DTT", "Damage to Techrot"),
    ("AS", "Attack Speed"),
    ("RANGE", "Range"),
    ("IC", "Initial Combo"),
    ("EFF", "Heavy Attack Efficiency"),
    ("SLIDE", "Slide Critical Chance"),
    ("FIN", "Finisher Damage"),
    ("HA", "Heavy Attack Damage"),
    ("WUP", "Heavy Attack Wind Up Speed"),
    ("SLAM", "Slam Attack Damage"),
    ("SLAMDAM", "Slam Attack Damage"),
];

/// What the sheet writes for any elemental damage.
const ANY_ELEMENT: &str = "ELEMENT";
const ELEMENTS: [&str; 10] = [
    "Heat",
    "Cold",
    "Electricity",
    "Toxicity",
    "Corrosive",
    "Viral",
    "Blast",
    "Gas",
    "Magnetic",
    "Radiation",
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
        .unwrap_or_else(|| abbrev.trim().to_string())
}

/// Whether `name` is a stat as HexDesk names it.
pub(crate) fn is_known_stat(name: &str) -> bool {
    ELEMENTS.contains(&name) || RIVEN_ABBREVIATIONS.iter().any(|(_, full)| *full == name)
}

/// One word of a cell with stats.
#[derive(Debug, serde::Serialize, serde::Deserialize, Clone, PartialEq)]
pub enum Wanted {
    /// The roll must have one of these: a stat on its own, or any element.
    Must(Vec<String>),
    /// The roll takes its other stats from these, at least one of them.
    List(Vec<String>),
}

impl Wanted {
    pub fn options(&self) -> &[String] {
        match self {
            Wanted::Must(options) | Wanted::List(options) => options,
        }
    }
}

/// The stats of a cell as separate good rolls, which "or" divides. The text in
/// brackets is a note. "CD MS/TOX or DTC FR" is
/// `[[Must CD, List MS TOX], [Must DTC, Must FR]]`.
fn parse_rolls(cell: &str) -> Vec<Vec<Wanted>> {
    let stats = cell.split('(').next().unwrap_or(cell);
    stats
        .split(" or ")
        .map(|roll| roll.split_whitespace().filter_map(parse_word).collect())
        .filter(|roll: &Vec<Wanted>| !roll.is_empty())
        .collect()
}

fn parse_word(word: &str) -> Option<Wanted> {
    let mut options: Vec<String> = Vec::new();
    let stats: Vec<&str> = word.split('/').filter(|s| !s.trim().is_empty()).collect();
    for stat in &stats {
        let names = if stat.eq_ignore_ascii_case(ANY_ELEMENT) {
            ELEMENTS.iter().map(|e| e.to_string()).collect()
        } else {
            vec![riven_abbrev_to_full(stat)]
        };
        for name in names {
            if !options.contains(&name) {
                options.push(name);
            }
        }
    }
    match stats.len() {
        0 => None,
        1 => Some(Wanted::Must(options)),
        _ => Some(Wanted::List(options)),
    }
}

/// Every stat a cell names, once each.
fn parse_stats(cell: &str) -> Vec<String> {
    let mut stats: Vec<String> = Vec::new();
    for word in parse_rolls(cell).iter().flatten() {
        for stat in word.options() {
            if !stats.contains(stat) {
                stats.push(stat.clone());
            }
        }
    }
    stats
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
    /// The good rolls; one that fits any of them is good.
    pub rolls: Vec<Vec<Wanted>>,
    /// The negatives that do the weapon no harm. Any other does.
    pub harmless_negatives: Vec<String>,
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
        let rolls = parse_rolls(&f[1]);
        let harmless_negatives = parse_stats(&f[neg_col]);
        let raw_notes = f
            .get(notes_col)
            .map(|s| s.trim().trim_matches('"').to_string())
            .unwrap_or_default();
        let notes = expand_abbrevs_in_notes(&raw_notes);
        map.insert(
            weapon.clone(),
            RivenEntry {
                weapon,
                rolls,
                harmless_negatives,
                notes,
            },
        );
    }
    map
}
