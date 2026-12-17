//! The Riven database from the baseline fixtures in
//! `src/backend/tests/fixtures/baseline/rivens`, and rating rolls.

use std::collections::HashMap;

use hexdesk_rivens::{
    analyze, api, check_tabs, parse_tab, Database, RivenEntry, TabsError, VerdictLevel, Wanted,
};

fn fixture_tabs() -> HashMap<u64, String> {
    api::TABS
        .iter()
        .map(|&gid| {
            let path = format!(
                "{}/../../tests/fixtures/baseline/rivens/tab-{gid}.csv",
                env!("CARGO_MANIFEST_DIR")
            );
            (
                gid,
                std::fs::read_to_string(&path).expect("the fixture exists"),
            )
        })
        .collect()
}

const TAB: &str = "Weapon,Positive stats,,,,Negative stats,,,Notes\n\
                   Braton,CD MS/TOX,,,,ZOOM,,,PUNC helps\n";

fn strings(values: &[&str]) -> Vec<String> {
    values.iter().map(|s| s.to_string()).collect()
}

#[test]
fn every_tab_makes_a_database() {
    let database = Database::from_tabs(&fixture_tabs()).expect("every tab lists weapons");
    assert!(!database.is_empty());
    let weapons = database.weapons();
    assert!(weapons.windows(2).all(|w| w[0] <= w[1]));
    let first = &weapons[0];
    assert!(database.get(&first.to_uppercase()).is_some());
}

#[test]
fn a_missing_tab_makes_no_database() {
    let mut tabs = fixture_tabs();
    tabs.remove(&api::TABS[2]);
    assert!(Database::from_tabs(&tabs).is_err());
}

#[test]
fn a_tab_without_weapons_makes_no_database() {
    let mut tabs = fixture_tabs();
    tabs.insert(api::TABS[1], "Weapon,Positive stats\n".to_string());
    assert!(Database::from_tabs(&tabs).is_err());
}

/// Tabs that list `weapons` weapons each.
fn tabs_of(weapons: usize) -> HashMap<u64, String> {
    api::TABS
        .iter()
        .map(|&gid| {
            let count = match gid {
                0 | 1505239276 | 1413904270 => weapons,
                _ => weapons / 6,
            };
            let rows: String = (0..count)
                .map(|i| format!("Weapon {i},CD MS,,,,ZOOM,,,\n"))
                .collect();
            (
                gid,
                format!("Weapon,Positive stats,,,,Negative stats,,,Notes\n{rows}"),
            )
        })
        .collect()
}

#[test]
fn a_fetch_with_the_usual_number_of_weapons_is_accepted() {
    assert_eq!(check_tabs(&tabs_of(110)), Ok(()));
}

#[test]
fn a_partial_oversized_duplicated_or_wrong_tab_is_refused() {
    let refused = |tab: String| {
        let mut tabs = tabs_of(110);
        tabs.insert(0, tab);
        matches!(check_tabs(&tabs), Err(TabsError::Count { gid: 0, .. }))
    };
    let whole = tabs_of(110)[&0].clone();
    assert!(refused(
        whole.lines().take(10).collect::<Vec<_>>().join("\n")
    ));
    assert!(refused(tabs_of(1000)[&0].clone()));
    assert!(refused("Weapon,Positive stats\n".into()));
    assert!(refused("<html>Sign in</html>".into()));
    let same = format!(
        "Weapon,Positive stats\n{}",
        "Braton,CD MS,,,,ZOOM,,,\n".repeat(110)
    );
    assert!(refused(same));

    let mut tabs = tabs_of(110);
    tabs.remove(&0);
    assert_eq!(check_tabs(&tabs), Err(TabsError::Missing(0)));
}

#[test]
fn a_tab_reads_stats_and_notes() {
    let tab = parse_tab(TAB);
    let braton = &tab["braton"];
    assert_eq!(
        braton.rolls,
        vec![vec![
            Wanted::Must(strings(&["Critical Damage"])),
            Wanted::List(strings(&["Multishot", "Toxicity"])),
        ]]
    );
    assert_eq!(braton.harmless_negatives, strings(&["Zoom"]));
    assert_eq!(braton.notes, "Puncture helps");
}

/// The entry of a weapon with `stats` in the sheet and Zoom and Recoil as its
/// negatives.
fn entry(stats: &str) -> RivenEntry {
    let tab = parse_tab(&format!(
        "Weapon,Positive stats,,,,Negative stats,,,Notes\nTest,{stats},,,,ZOOM/REC,,,\n"
    ));
    tab["test"].clone()
}

fn level(stats: &str, positives: &[&str], negatives: &[&str]) -> VerdictLevel {
    analyze(&entry(stats), &strings(positives), &strings(negatives)).level
}

/// "CD is a must and you want 2 of the MS/TOX/DMG/FR/CC/PT".
#[test]
fn the_first_example_of_the_legend() {
    let stats = "CD MS/TOX/DMG/FR/CC/PT";
    let rate = |positives: &[&str]| level(stats, positives, &["Zoom"]);
    assert_eq!(
        rate(&["Critical Damage", "Multishot", "Toxicity"]),
        VerdictLevel::Great
    );
    assert_eq!(rate(&["Critical Damage", "Multishot"]), VerdictLevel::Good);
    // Without the must.
    assert_eq!(
        rate(&["Multishot", "Toxicity", "Fire Rate"]),
        VerdictLevel::Mediocre
    );
    // One wanted stat is not a good roll.
    assert_eq!(rate(&["Critical Damage"]), VerdictLevel::Bad);

    let analysis = analyze(&entry(stats), &strings(&["Critical Damage"]), &[]);
    assert_eq!(analysis.alternatives[0].wanted, 3);
    assert_eq!(
        analysis.missing_positives,
        strings(&[
            "2 of Multishot / Toxicity / Base Damage / Fire Rate / Critical Chance / Punch Through"
        ])
    );
}

/// "CC and MS are a must and you want 1 of the FR/CD/DMG/HEAT".
#[test]
fn the_second_example_of_the_legend() {
    let stats = "CC MS FR/CD/DMG/HEAT";
    let rate = |positives: &[&str]| level(stats, positives, &["Recoil"]);
    assert_eq!(
        rate(&["Critical Chance", "Multishot", "Heat"]),
        VerdictLevel::Great
    );
    assert_eq!(
        rate(&["Critical Chance", "Fire Rate", "Heat"]),
        VerdictLevel::Mediocre
    );
}

/// "CD, AS, RANGE. 3 different stats are all required".
#[test]
fn the_third_example_of_the_legend() {
    let rate = |positives: &[&str]| level("CD AS RANGE", positives, &["Zoom"]);
    assert_eq!(
        rate(&["Critical Damage", "Attack Speed", "Range"]),
        VerdictLevel::Great
    );
    assert_eq!(
        rate(&["Critical Damage", "Attack Speed"]),
        VerdictLevel::Mediocre
    );
}

#[test]
fn two_lists_each_give_at_least_one_stat() {
    let stats = "CD/MS/DMG CORRO/VIRAL";
    let rate = |positives: &[&str]| level(stats, positives, &["Zoom"]);
    assert_eq!(
        rate(&["Critical Damage", "Multishot", "Viral"]),
        VerdictLevel::Great
    );
    assert_eq!(
        rate(&["Critical Damage", "Corrosive", "Viral"]),
        VerdictLevel::Great
    );
    // Three stats of the first list are all wanted, but the second has none.
    let all_first = strings(&["Critical Damage", "Multishot", "Base Damage"]);
    let analysis = analyze(&entry(stats), &all_first, &strings(&["Zoom"]));
    assert_eq!(analysis.level, VerdictLevel::Good);
    assert_eq!(analysis.missing_positives, strings(&["Corrosive / Viral"]));

    // A stat both lists name counts for the list that has nothing else.
    let shared = "MS/HEAT HEAT/ELEC";
    let analysis = analyze(&entry(shared), &strings(&["Heat", "Multishot"]), &[]);
    assert_eq!(analysis.matched_positives.len(), 2);
}

/// The legend: a good riven has two desired positives, a harmless negative,
/// and no third positive that is dead weight.
#[test]
fn a_good_riven_meets_the_three_demands_of_the_legend() {
    let stats = "CD MS/TOX/DMG";
    let great = ["Critical Damage", "Multishot", "Toxicity"];
    assert_eq!(level(stats, &great, &[]), VerdictLevel::Mediocre);
    assert_eq!(
        level(stats, &great, &["Critical Chance"]),
        VerdictLevel::Mediocre
    );
    let dead_weight = ["Critical Damage", "Multishot", "Ammo Maximum"];
    let analysis = analyze(&entry(stats), &strings(&dead_weight), &strings(&["Zoom"]));
    assert_eq!(analysis.level, VerdictLevel::Mediocre);
    assert_eq!(
        analysis.alternatives[0].unneeded,
        strings(&["Ammo Maximum"])
    );
}

#[test]
fn a_negative_the_sheet_lists_is_harmless_and_any_other_harmful() {
    let analysis = analyze(
        &entry("CD MS/TOX"),
        &strings(&["Critical Damage"]),
        &strings(&["Zoom", "Critical Chance"]),
    );
    assert_eq!(analysis.safe_negatives_present, strings(&["Zoom"]));
    assert_eq!(analysis.harmful_negatives, strings(&["Critical Chance"]));
    assert_eq!(analysis.harmless_negatives, strings(&["Zoom", "Recoil"]));
}

#[test]
fn the_best_of_several_good_rolls_is_the_result() {
    let analysis = analyze(
        &entry("TOX DTC or CD MS/HEAT"),
        &strings(&["Critical Damage", "Multishot", "Heat"]),
        &strings(&["Zoom"]),
    );
    assert_eq!(analysis.alternatives.len(), 2);
    assert_eq!(analysis.alternatives[0].level, VerdictLevel::Bad);
    assert_eq!(analysis.level, VerdictLevel::Great);
    assert_eq!(analysis.matched_positives.len(), 3);
}

#[test]
fn any_element_fits_where_the_sheet_wants_an_element() {
    for element in ["Cold", "Blast"] {
        assert_eq!(
            level(
                "DMG FR ELEMENT",
                &["Base Damage", "Fire Rate", element],
                &["Zoom"]
            ),
            VerdictLevel::Great
        );
    }
}

#[test]
fn every_weapon_of_the_sheet_can_reach_great() {
    let database = Database::from_tabs(&fixture_tabs()).expect("every tab lists weapons");
    assert_eq!(database.unknown_stats(), Vec::<String>::new());
    for (weapon, entry) in database.entries() {
        let can = entry.rolls.iter().any(|roll| {
            let mut positives: Vec<String> = Vec::new();
            // One stat for each word, then more from the lists.
            for options in roll.iter().map(Wanted::options) {
                let stat = options.iter().find(|stat| !positives.contains(stat));
                positives.extend(stat.cloned());
            }
            for word in roll {
                if let Wanted::List(options) = word {
                    let more = options.iter().filter(|stat| !positives.contains(stat));
                    let room = 3usize.saturating_sub(positives.len());
                    let more: Vec<String> = more.take(room).cloned().collect();
                    positives.extend(more);
                }
            }
            let negative = entry.harmless_negatives.first().cloned();
            let negative: Vec<String> = negative.into_iter().collect();
            analyze(entry, &positives, &negative).level == VerdictLevel::Great
        });
        assert!(can, "{weapon}");
    }
}

#[test]
fn a_stat_name_hexdesk_does_not_know_is_reported() {
    let mut tabs = fixture_tabs();
    tabs.insert(
        0,
        "Weapon,Positive stats,,,,Negative stats,,,Notes\nBraton,CD NEWSTAT/MS,,,,ZOOM,,,\n".into(),
    );
    let database = Database::from_tabs(&tabs).expect("every tab lists weapons");
    assert_eq!(database.unknown_stats(), strings(&["NEWSTAT"]));
}
