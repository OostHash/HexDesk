//! The worldstate and its names, from small answers and from the baseline
//! fixtures in `src/backend/tests/fixtures/baseline/worldstate`.

use std::collections::HashMap;

use hexdesk_model::NightwaveChallenge;
use hexdesk_worldstate::{circuit_week, is_worldstate, parse, parse_news, CircuitWeek, Names};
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
fn texts_are_found_whatever_the_case_of_their_path() {
    let names = Names::new(
        &json!({ "/lotus/language/g1quests/heatfissureseventname": { "value": "Thermia Fractures" } }),
        &json!({}),
    );
    let path = "/Lotus/Language/G1Quests/HeatFissuresEventName";
    assert_eq!(names.text(path), "Thermia Fractures");
    assert_eq!(names.known_text(path), Some("Thermia Fractures"));
    assert_eq!(names.known_text("/Lotus/Language/Other"), None);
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

    let named = parse(&raw, now_ms, &full, &catalog, &HashMap::new(), None);
    let unnamed = parse(
        &raw,
        now_ms,
        &Names::default(),
        &catalog,
        &HashMap::new(),
        None,
    );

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
    // 2026-11-11T15:30:00Z, a Wednesday, in the second hour of an Anger mood.
    let now_ms = 1_794_411_000_000;
    let parsed = parse(
        &json!({ "Time": now_ms / 1000 }),
        now_ms,
        &names(),
        &HashMap::new(),
        &HashMap::new(),
        None,
    );

    assert_eq!(
        parsed["duviri"],
        json!({
            "mood": "Anger", "next": "Envy", "expiry": "2026-11-11T16:00:00.000Z",
            "upcoming": [
                { "mood": "Envy", "start": "2026-11-11T16:00:00.000Z" },
                { "mood": "Sorrow", "start": "2026-11-11T18:00:00.000Z" },
                { "mood": "Fear", "start": "2026-11-11T20:00:00.000Z" },
                { "mood": "Joy", "start": "2026-11-11T22:00:00.000Z" },
            ],
        })
    );
    assert_eq!(parsed["dailyReset"]["expiry"], "2026-11-12T00:00:00.000Z");
    assert_eq!(parsed["weeklyReset"]["expiry"], "2026-11-16T00:00:00.000Z");
}

/// A date as the worldstate writes it.
fn date(ms: i64) -> Value {
    json!({ "$date": { "$numberLong": ms.to_string() } })
}

#[test]
fn alerts_have_their_location_levels_and_every_reward() {
    let alert = |info: Value| json!({ "Expiry": date(2000), "MissionInfo": info });
    let raw = json!({ "Time": 1, "Alerts": [
        alert(json!({
            "location": "SolNode1", "missionType": "MT_DEFENSE", "faction": "FC_GRINEER",
            "minEnemyLevel": 10, "maxEnemyLevel": 15,
            "missionReward": {
                "credits": 10000,
                "countedItems": [{ "ItemType": "/Lotus/Types/Items/Research/EnergyComponent", "ItemCount": 3 }],
                "items": ["/Lotus/StoreItems/Types/Recipes/ExampleBlueprint"],
            },
        })),
        alert(json!({ "location": "SolNode999" })),
    ] });
    let catalog = HashMap::from([
        (
            "/Lotus/Types/Items/Research/EnergyComponent".to_string(),
            "Fieldron".to_string(),
        ),
        (
            "/Lotus/Types/Recipes/ExampleBlueprint".to_string(),
            "Example".to_string(),
        ),
    ]);
    let parsed = parse(&raw, 1000, &names(), &catalog, &HashMap::new(), None);

    let full = &parsed["alerts"][0];
    assert_eq!(full["node"], "Galatea (Neptune)");
    assert_eq!(
        (&full["minLevel"], &full["maxLevel"]),
        (&json!(10), &json!(15))
    );
    assert_eq!(full["rewardCredits"], 10000);
    assert_eq!(
        full["rewards"],
        json!([{ "name": "Fieldron", "count": 3 }, { "name": "Example", "count": 1 }])
    );

    // An alert without the rest of its details is still listed.
    let bare = &parsed["alerts"][1];
    assert_eq!(bare["node"], "SolNode999");
    assert_eq!(bare["minLevel"], Value::Null);
    assert_eq!(bare["rewards"], json!([]));
    assert_eq!(bare["rewardCredits"], 0);
}

#[test]
fn gift_alerts_are_marked_and_give_their_items() {
    let alert = |id: &str, tag: &str, end: i64, reward: Value| {
        json!({
            "_id": { "$oid": id }, "Tag": tag, "Expiry": date(end),
            "MissionInfo": { "location": "SolNode1", "missionReward": reward },
        })
    };
    let raw = json!({ "Time": 1, "Alerts": [
        alert("a", "LotusGift", 2000, json!({ "countedItems": [{ "ItemType": "/Lotus/Systems", "ItemCount": 2 }] })),
        alert("b", "LotusGift", 2000, json!({ "items": ["/Lotus/StoreItems/Blueprint"] })),
        alert("c", "Other", 2000, json!({ "items": ["/Lotus/StoreItems/Forma"] })),
        alert("d", "LotusGift", 500, json!({ "items": ["/Lotus/StoreItems/Ended"] })),
    ] });
    assert_eq!(
        hexdesk_worldstate::gift_rewards(&raw, 1000),
        [
            ("a".to_string(), vec![("/Lotus/Systems".to_string(), 2)]),
            (
                "b".to_string(),
                vec![("/Lotus/StoreItems/Blueprint".to_string(), 1)]
            ),
        ]
    );
    let parsed = parse(&raw, 1000, &names(), &HashMap::new(), &HashMap::new(), None);
    let gifts: Vec<&Value> = parsed["alerts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| &a["gift"])
        .collect();
    assert_eq!(gifts, [&json!(true), &json!(true), &json!(false)]);
}

#[test]
fn invasions_have_the_rewards_of_both_sides() {
    let raw = json!({ "Time": 1, "Invasions": [{
        "_id": { "$oid": "a" }, "Count": 0, "Goal": 10,
        "Node": "SolNode1", "Faction": "FC_INFESTATION", "DefenderFaction": "FC_CORPUS",
        "AttackerReward": [],
        "DefenderReward": { "countedItems": [
            { "ItemType": "/Lotus/Types/Items/Research/EnergyComponent", "ItemCount": 3 }
        ] },
    }] });
    let parsed = parse(&raw, 1000, &names(), &HashMap::new(), &HashMap::new(), None);
    let node = &parsed["invasions"][0]["nodes"][0];
    assert_eq!(node["attRewards"], json!([]));
    assert_eq!(
        node["defRewards"],
        json!([{ "name": "Energy Component", "count": 3 }])
    );
}

#[test]
fn events_have_details_only_when_they_are_known() {
    let raw = json!({ "Time": 1, "Goals": [
        {
            "Expiry": date(2000), "Node": "SolNode1",
            "Desc": "/Lotus/Language/Events/Example", "ToolTip": "/Lotus/Language/Events/Example",
            "InterimRewards": [{ "items": ["/Lotus/StoreItems/Types/FirstItem"] }],
            "Reward": { "items": ["/Lotus/StoreItems/Types/LastItem"] },
        },
        {
            "Expiry": date(2000), "Node": "SolNode999",
            "Desc": "/Lotus/Language/Events/OtherEvent", "ToolTip": "/Lotus/Language/Events/OtherEventDesc",
        },
    ] });
    let parsed = parse(&raw, 1000, &names(), &HashMap::new(), &HashMap::new(), None);

    let known = &parsed["events"][0];
    assert_eq!(known["description"], "Example Event");
    assert_eq!(known["node"], "Galatea (Neptune)");
    assert_eq!(
        known["rewards"],
        json!([{ "name": "First", "count": 1 }, { "name": "Last", "count": 1 }])
    );

    let unknown = &parsed["events"][1];
    assert_eq!(unknown["label"], "Other Event");
    assert_eq!(unknown["description"], Value::Null);
    assert_eq!(unknown["node"], Value::Null);
    assert_eq!(unknown["rewards"], json!([]));
}

#[test]
fn nightwave_lists_the_challenges_that_can_be_done_now() {
    let challenge = |path: &str, daily: bool, start: i64, end: i64| {
        let mut entry =
            json!({ "Challenge": path, "Activation": date(start), "Expiry": date(end) });
        if daily {
            entry["Daily"] = json!(true);
        }
        entry
    };
    let raw = json!({ "Time": 1, "SeasonInfo": { "Expiry": date(9000), "Season": 18, "ActiveChallenges": [
        challenge("/Seasons/Daily/SeasonDailyArtist", true, 0, 2000),
        challenge("/Seasons/Weekly/SeasonWeeklyRifleOffense", false, 0, 3000),
        challenge("/Seasons/WeeklyHard/SeasonWeeklyHardFastCapture", false, 0, 3000),
        challenge("/Seasons/Daily/SeasonDailyEnded", true, 0, 1000),
        challenge("/Seasons/Daily/SeasonDailyNotYet", true, 2000, 3000),
    ] } });
    let known = HashMap::from([(
        "/Seasons/Daily/SeasonDailyArtist".to_string(),
        NightwaveChallenge {
            name: "Artist".into(),
            task: "Customize a piece of Equipment's colors.".into(),
            standing: 1000,
            required: None,
        },
    )]);
    let parsed = parse(&raw, 1000, &names(), &HashMap::new(), &known, None);

    assert_eq!(
        parsed["nightwave"]["challenges"],
        json!([
            {
                "id": "/Seasons/Daily/SeasonDailyArtist", "kind": "daily",
                "expiry": "1970-01-01T00:00:02.000Z", "name": "Artist",
                "task": "Customize a piece of Equipment's colors.", "standing": 1000,
            },
            {
                "id": "/Seasons/Weekly/SeasonWeeklyRifleOffense", "kind": "weekly",
                "expiry": "1970-01-01T00:00:03.000Z", "name": "Rifle Offense",
                "task": null, "standing": null,
            },
            {
                "id": "/Seasons/WeeklyHard/SeasonWeeklyHardFastCapture", "kind": "elite",
                "expiry": "1970-01-01T00:00:03.000Z", "name": "Fast Capture",
                "task": null, "standing": null,
            },
        ])
    );
}

#[test]
fn deep_archimedea_is_the_current_lab_conquest() {
    let conquest = |kind: &str, start: i64, end: i64, mission: &str| {
        json!({
            "Type": kind, "Activation": date(start), "Expiry": date(end),
            "Missions": [{ "faction": "FC_MITW", "missionType": mission }],
        })
    };
    let parsed = |conquests: Value| {
        let raw = json!({
            "Time": 1, "Conquests": conquests,
            "Descents": [{ "Activation": date(0), "Expiry": date(7000) }],
        });
        parse(&raw, 1000, &names(), &HashMap::new(), &HashMap::new(), None)["deepArchimedea"]
            .clone()
    };
    assert_eq!(
        parsed(json!([
            conquest("CT_HEX", 0, 2000, "MT_EXTERMINATION"),
            conquest("CT_LAB", 2000, 4000, "MT_SURVIVAL"),
            conquest("CT_LAB", 0, 2000, "MT_ALCHEMY"),
        ])),
        json!({
            "expiry": "1970-01-01T00:00:02.000Z",
            "missions": [{ "type": "Alchemy", "faction": "Murmur", "deviation": null, "risks": [] }],
            "modifiers": [],
        })
    );
    assert_eq!(parsed(json!([])), Value::Null);
}

#[test]
fn cambion_drift_follows_the_day_and_night_of_cetus() {
    const MINUTE: i64 = 60_000;
    let entry = |tag: &str, start: i64| json!({ "Tag": tag, "Activation": date(start), "Expiry": date(start + 150 * MINUTE) });
    let raw = json!({ "Time": 1, "SyndicateMissions": [
        entry("CetusSyndicate", 0),
        entry("EntratiSyndicate", 0),
        entry("CetusSyndicate", 150 * MINUTE),
        entry("EntratiSyndicate", 150 * MINUTE),
    ] });
    let at = |minute: i64| {
        let parsed = parse(
            &raw,
            minute * MINUTE,
            &names(),
            &HashMap::new(),
            &HashMap::new(),
            None,
        );
        assert_eq!(parsed["cetus"]["expiry"], parsed["cambion"]["expiry"]);
        (
            parsed["cetus"]["isDay"].clone(),
            parsed["cambion"]["active"].clone(),
            parsed["cambion"]["expiry"].clone(),
        )
    };
    let night = json!("1970-01-01T01:40:00.000Z");
    let morning = json!("1970-01-01T02:30:00.000Z");
    assert_eq!(at(0), (json!(true), json!("fass"), night.clone()));
    assert_eq!(at(99), (json!(true), json!("fass"), night));
    assert_eq!(at(100), (json!(false), json!("vome"), morning.clone()));
    assert_eq!(at(149), (json!(false), json!("vome"), morning));
    assert_eq!(at(150).1, "fass");
}

#[test]
fn the_circuit_offers_the_choices_of_the_current_week() {
    let week = |start: i64, end: i64, frame: &str| {
        json!({
            "Activation": date(start), "Expiry": date(end),
            "CategoryChoices": [
                { "Category": "EXC_NORMAL", "Choices": [frame, 5] },
                { "Category": "EXC_HARD", "Choices": ["DualToxocyst"] },
            ],
        })
    };
    let raw = json!({ "Time": 1, "EndlessXpSchedule": [week(0, 1000, "Ash"), week(1000, 2000, "Frost")] });
    assert_eq!(
        circuit_week(&raw, 1000),
        Some(CircuitWeek {
            expiry_ms: 2000,
            normal: vec!["Frost".to_string()],
            steel_path: vec!["DualToxocyst".to_string()],
        })
    );
    assert_eq!(circuit_week(&raw, 2000), None);
    let parsed = parse(&raw, 1000, &names(), &HashMap::new(), &HashMap::new(), None);
    assert_eq!(parsed["circuit"]["hardWeapons"], json!(["Dual Toxocyst"]));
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
