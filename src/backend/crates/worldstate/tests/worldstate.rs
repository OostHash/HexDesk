//! The worldstate and its names, from small answers and from the baseline
//! fixtures in `src/backend/tests/fixtures/baseline/worldstate`.

use std::collections::HashMap;

use hexdesk_worldstate::{is_worldstate, parse, parse_news, Names};
use serde_json::{json, Value};

fn fixture(name: &str) -> Value {
    let path = format!(
        "{}/../../tests/fixtures/baseline/worldstate/{name}",
        env!("CARGO_MANIFEST_DIR")
    );
    serde_json::from_str(&std::fs::read_to_string(&path).expect("the fixture exists"))
        .expect("the fixture is JSON")
}

fn names() -> Names {
    Names::new(
        &json!({ "/Lotus/Language/Events/Example": { "value": "Example Event" } }),
        &json!({ "SolNode1": { "value": "Galatea (Neptune)", "enemy": "Corpus", "type": "Capture" } }),
    )
}

#[test]
fn names_come_from_the_files() {
    let names = names();
    assert!(!names.is_incomplete());
    assert_eq!(names.node_name("SolNode1"), "Galatea (Neptune)");
    assert_eq!(names.node_enemy("SolNode1"), "Corpus");
    assert_eq!(names.node_mission_type("SolNode1"), "Capture");
    assert_eq!(
        names.text("/Lotus/Language/Events/Example"),
        "Example Event"
    );
}

#[test]
fn unknown_names_stay_readable() {
    let names = Names::default();
    assert!(names.is_incomplete());
    assert_eq!(names.node_name("MercuryHUB"), "Mercury Relay");
    assert_eq!(names.node_name("CrewBattleNode12"), "Railjack 12");
    assert_eq!(names.node_name("SolNode1"), "SolNode1");
    assert_eq!(
        names.text("/Lotus/Language/Events/ThermiaFractures"),
        "Thermia Fractures"
    );
}

#[test]
fn only_an_object_with_a_time_is_a_worldstate() {
    assert!(is_worldstate(&json!({ "Time": 1_764_000_000 })));
    assert!(!is_worldstate(&json!({})));
    assert!(!is_worldstate(&json!({ "error": "unavailable" })));
    assert!(!is_worldstate(&json!([])));
}

#[test]
fn the_fixture_parses_with_names_and_without() {
    let raw = fixture("worldState.json");
    let now_ms = raw["Time"].as_i64().expect("the worldstate has a time") * 1000;
    let catalog = HashMap::new();
    let full = Names::new(&fixture("languages.json"), &fixture("solNodes.json"));

    let named = parse(&raw, now_ms, &full, &catalog);
    let unnamed = parse(&raw, now_ms, &Names::default(), &catalog);

    let fissures = named["fissures"].as_array().expect("fissures");
    assert!(!fissures.is_empty());
    assert_eq!(
        fissures.len(),
        unnamed["fissures"].as_array().unwrap().len()
    );
    assert!(fissures
        .iter()
        .all(|f| !f["node"].as_str().unwrap().starts_with("SolNode")));
}

#[test]
fn clock_timers_come_with_every_worldstate() {
    // 2026-11-11T15:30:00Z, a Wednesday, in the second hour of a Joy mood.
    let now_ms = 1_794_411_000_000;
    let parsed = parse(
        &json!({ "Time": now_ms / 1000 }),
        now_ms,
        &names(),
        &HashMap::new(),
    );

    assert_eq!(
        parsed["duviri"],
        json!({ "mood": "Joy", "next": "Anger", "expiry": "2026-11-11T16:00:00.000Z" })
    );
    assert_eq!(parsed["dailyReset"]["expiry"], "2026-11-12T00:00:00.000Z");
    assert_eq!(parsed["weeklyReset"]["expiry"], "2026-11-16T00:00:00.000Z");
}

#[test]
fn news_keeps_official_announcements() {
    let news = parse_news(&fixture("steam-news.json"));
    assert!(!news.is_empty());
    assert!(news.iter().all(|n| n["link"].is_string()));
}

#[test]
fn a_node_the_node_file_lacks_takes_a_filled_in_name() {
    let mut names = Names::new(
        &json!({}),
        &json!({ "SolNode1": { "value": "Galatea (Neptune)", "enemy": "Corpus", "type": "Capture" } }),
    );
    names.fill_missing_nodes([
        ("TauNode124", "Survival (Fornax)"),
        ("SolNode1", "Another Name (Neptune)"),
    ]);

    assert_eq!(names.node_name("TauNode124"), "Survival (Fornax)");
    assert_eq!(names.node_enemy("TauNode124"), "");
    // A node the file names keeps its name and faction.
    assert_eq!(names.node_name("SolNode1"), "Galatea (Neptune)");
    assert_eq!(names.node_enemy("SolNode1"), "Corpus");

    // Filled-in nodes do not stand in for a missing node file.
    let mut without_file = Names::new(
        &json!({ "/Lotus/Language/A": { "value": "A" } }),
        &json!({}),
    );
    without_file.fill_missing_nodes([("TauNode124", "Survival (Fornax)")]);
    assert!(without_file.is_incomplete());
    assert_eq!(without_file.node_name("TauNode124"), "Survival (Fornax)");
}
