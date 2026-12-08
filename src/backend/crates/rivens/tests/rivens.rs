//! The Riven database from the baseline fixtures in
//! `src/backend/tests/fixtures/baseline/rivens`, and rating rolls.

use std::collections::HashMap;

use hexdesk_rivens::{analyze, api, check_tabs, parse_tab, Database, TabsError};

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
        braton.stat_alternatives,
        vec![vec![
            strings(&["Critical Damage"]),
            strings(&["Multishot", "Toxicity"]),
        ]]
    );
    assert_eq!(braton.safe_negatives, strings(&["Zoom"]));
    assert_eq!(braton.notes, "Puncture helps");
}

#[test]
fn a_roll_with_every_wanted_stat_and_a_harmless_negative_is_great() {
    let tab = parse_tab(TAB);
    let analysis = analyze(
        &tab["braton"],
        &strings(&["Critical Damage", "Toxicity"]),
        &strings(&["Recoil"]),
    );
    assert_eq!(analysis.score, 1.0);
    assert!(analysis.harmful_negatives.is_empty());
    assert!(analysis.verdict.starts_with("GREAT ROLL"));
}

#[test]
fn a_listed_negative_is_harmful() {
    let tab = parse_tab(TAB);
    let analysis = analyze(
        &tab["braton"],
        &strings(&["Critical Damage", "Multishot"]),
        &strings(&["Zoom"]),
    );
    assert_eq!(analysis.harmful_negatives, strings(&["Zoom"]));
    assert!(analysis.verdict.starts_with("MEDIOCRE"));
}

#[test]
fn a_roll_missing_a_wanted_stat_scores_lower() {
    let tab = parse_tab(TAB);
    let analysis = analyze(&tab["braton"], &strings(&["Critical Damage"]), &[]);
    assert_eq!(analysis.score, 0.5);
    assert_eq!(
        analysis.missing_positives,
        strings(&["Multishot / Toxicity"])
    );
}
