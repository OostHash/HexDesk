//! The player state built from an account blob, and how a start splits it.

use std::collections::{HashMap, HashSet};

use hexdesk_blob::{
    BlobCircuitTier, BlobCircuitTrack, BlobInventory, BlobRead, BlobStackableEntry, BlobStanding,
    BlobUniqueEntry, ModCount, SectionContent, SectionRead, SectionState, SECTIONS,
};
use hexdesk_model::{ItemId, SyndicateStanding};
use hexdesk_player::{OwnedItem, PlayerState, ScanState};

const FRAME: &str = "/Lotus/Powersuits/Rhino/Rhino";
const HELMET: &str = "/Lotus/Powersuits/Rhino/RhinoHelmet";
const BLUEPRINT: &str = "/Lotus/Powersuits/Rhino/RhinoPrimeChassisBlueprint";
const RESOURCE: &str = "/Lotus/Types/Items/MiscItems/Ferrite";
const MOD: &str = "/Lotus/Upgrades/Mods/Warframe/AvatarHealthMaxMod";
const GLYPH: &str = "/Lotus/Types/StoreItems/AvatarImages/GlyphA";
const AMP: &str = "/Lotus/Weapons/Operator/Pistols/DrifterPistol/DrifterPistolPlayerWeapon";
const PRISM: &str =
    "/Lotus/Weapons/Sentients/OperatorAmplifiers/SentTrainingAmplifier/SentAmpTrainingBarrel";

fn unique(item_type: &str, section: &str) -> BlobUniqueEntry {
    BlobUniqueEntry {
        item_type: item_type.into(),
        section: section.into(),
        polarized: 0,
        xp: 0,
        item_name: None,
        pet_name: None,
        focus_lens: None,
        archon_shards: Vec::new(),
        modular_parts: Vec::new(),
    }
}

fn stack(item_type: &str, count: i64) -> BlobStackableEntry {
    BlobStackableEntry {
        item_type: item_type.into(),
        item_count: count,
        sockets: None,
    }
}

fn blob() -> BlobInventory {
    let mut amp = unique(AMP, "OperatorAmps");
    amp.modular_parts = vec![PRISM.into()];
    let mut frame = unique(FRAME, "Suits");
    frame.polarized = 2;
    BlobInventory {
        credits: 1000,
        mastery_level: 12,
        unique_items: vec![frame, unique(HELMET, "Suits"), amp],
        stackable_items: vec![stack(BLUEPRINT, 2), stack(RESOURCE, 500)],
        mods: HashMap::from([(
            MOD.to_string(),
            ModCount {
                total: 3,
                by_rank: HashMap::from([(0, 2), (5, 1)]),
            },
        )]),
        flavour_items: HashMap::from([(GLYPH.to_string(), 2)]),
        mastery_data: HashMap::from([(FRAME.to_string(), 45)]),
        ..Default::default()
    }
}

fn state() -> PlayerState {
    PlayerState::from_blob(
        &blob(),
        &HashSet::new(),
        &HashSet::from([HELMET.to_string()]),
    )
}

fn item<'a>(state: &'a PlayerState, path: &str) -> &'a OwnedItem {
    &state.items[&ItemId::from_path(path)]
}

#[test]
fn a_blob_gives_ownership_by_identity() {
    let state = state();
    assert_eq!(item(&state, FRAME).amount, 1);
    assert_eq!(item(&state, FRAME).forma_count, Some(2));
    assert_eq!(item(&state, FRAME).mastery_rank, 30);
    assert_eq!(item(&state, BLUEPRINT).amount, 2);
    assert!(item(&state, BLUEPRINT).is_stackable);
    assert_eq!(item(&state, MOD).amount, 3);
    assert_eq!(item(&state, "/_currency/Credits").amount, 1000);
    assert_eq!(state.mastery_rank, Some(12));
}

#[test]
fn a_modular_build_is_keyed_by_its_component() {
    let state = state();
    assert_eq!(item(&state, PRISM).amount, 1);
    assert!(!state.items.contains_key(&ItemId::from_path(AMP)));
}

#[test]
fn excluded_paths_are_left_out() {
    let state = PlayerState::from_blob(
        &blob(),
        &HashSet::from([RESOURCE.to_string()]),
        &HashSet::new(),
    );
    assert!(!state.items.contains_key(&ItemId::from_path(RESOURCE)));
}

#[test]
fn stackable_items_with_unique_paths_are_counted() {
    let state = state();
    let quantities = state.quantities();
    let unique = state.unique();

    assert_eq!(quantities.get(BLUEPRINT), Some(&2));
    assert_eq!(quantities.get(HELMET), Some(&1));
    assert_eq!(quantities.get(RESOURCE), Some(&500));
    assert!(!unique.contains_key(BLUEPRINT));
    assert!(!unique.contains_key(HELMET));

    assert_eq!(unique.get(FRAME), Some(&1));
    assert!(!quantities.contains_key(FRAME));
}

#[test]
fn cosmetics_count_once_and_mods_keep_their_ranks() {
    let state = state();
    assert_eq!(state.quantities().get(GLYPH), Some(&1));
    let mods = state.mods();
    assert_eq!(mods[MOD].total, 3);
    assert_eq!(mods[MOD].by_rank, HashMap::from([(0, 2), (5, 1)]));
    assert!(!state.quantities().contains_key(MOD));
}

/// A blob that has only the given sections; every other one is missing.
fn blob_with(front_intact: bool, given: Vec<(&str, SectionContent)>) -> BlobRead {
    let mut given: HashMap<&str, SectionContent> = given.into_iter().collect();
    BlobRead {
        sections: SECTIONS
            .iter()
            .map(|section| SectionRead {
                section: *section,
                state: given
                    .remove(section.name)
                    .map_or(SectionState::Missing, SectionState::Read),
            })
            .collect(),
        keys: Vec::new(),
        front_intact,
    }
}

fn affiliations(entries: &[(&str, i64, i32)]) -> SectionContent {
    SectionContent::Standing {
        entries: entries
            .iter()
            .map(|&(tag, standing, rank)| BlobStanding {
                tag: tag.into(),
                standing,
                rank,
            })
            .collect(),
        left_out: Vec::new(),
    }
}

/// The player state after the scans in `scan`, as the scan worker makes it.
fn player(scan: &ScanState) -> PlayerState {
    let mut player = PlayerState::from_blob(&scan.to_inventory(), &HashSet::new(), &HashSet::new());
    player.stamp_standing(scan);
    player
}

#[test]
fn a_scan_gives_standing_per_syndicate_with_its_time() {
    let mut scan = ScanState::default();
    scan.apply(
        &blob_with(
            true,
            vec![
                (
                    "Affiliations",
                    affiliations(&[
                        ("CetusSyndicate", 45_000, 3),
                        ("RedVeilSyndicate", -100, -1),
                    ]),
                ),
                ("DailyAffiliationCetus", SectionContent::Scalar(18_500)),
            ],
        ),
        10,
    );
    let standing = player(&scan).standing;
    assert_eq!(
        standing.syndicates["CetusSyndicate"],
        SyndicateStanding {
            standing: 45_000,
            rank: 3
        }
    );
    assert_eq!(standing.syndicates["RedVeilSyndicate"].standing, -100);
    assert_eq!(standing.read_at, Some(10));
    assert_eq!(standing.daily_left["DailyAffiliationCetus"], 18_500);
    assert_eq!(standing.daily_read_at, Some(10));
}

#[test]
fn a_scan_gives_the_tracks_of_the_circuit() {
    let track = BlobCircuitTrack {
        steel_path: true,
        choices: vec!["Boar".into(), "Angstrum".into()],
        earned: 300,
        expiry_ms: 5000,
        tiers: vec![BlobCircuitTier {
            progress: 285,
            rewards: vec![("/Lotus/StoreItems/Types/Forma".into(), 2)],
        }],
    };
    let content = SectionContent::Circuit {
        tracks: vec![track],
        left_out: Vec::new(),
    };
    let mut scan = ScanState::default();
    scan.apply(&blob_with(true, vec![("EndlessXP", content)]), 10);
    let circuit = player(&scan).circuit;
    assert_eq!(circuit.len(), 1);
    assert!(circuit[0].steel_path);
    assert_eq!((circuit[0].earned, circuit[0].expiry_ms), (300, 5000));
    assert_eq!(
        circuit[0].tiers[0].rewards,
        [(ItemId::from_path("/Lotus/Types/Forma"), 2)]
    );
}

#[test]
fn a_scan_keeps_the_progress_of_the_nightwave_challenges_only() {
    let progress = SectionContent::Progress {
        progress: [
            ("SeasonDailyArtist", 1),
            ("EarnCreditsHidden", 9_000_000_000),
        ]
        .map(|(name, n)| (name.to_string(), n))
        .into(),
        left_out: Vec::new(),
    };
    let mut scan = ScanState::default();
    scan.apply(&blob_with(true, vec![("ChallengeProgress", progress)]), 10);
    let kept = player(&scan).nightwave_progress;
    assert_eq!(
        kept.into_iter().collect::<Vec<_>>(),
        [("SeasonDailyArtist".to_string(), 1)]
    );
}

#[test]
fn a_scan_without_affiliations_keeps_the_last_standing() {
    let mut scan = ScanState::default();
    scan.apply(
        &blob_with(
            true,
            vec![
                (
                    "Affiliations",
                    affiliations(&[("CetusSyndicate", 45_000, 3)]),
                ),
                ("DailyAffiliationCetus", SectionContent::Scalar(18_500)),
            ],
        ),
        10,
    );
    // A later blob that lost its front has only the daily pool.
    scan.apply(
        &blob_with(
            false,
            vec![("DailyAffiliationCetus", SectionContent::Scalar(9_000))],
        ),
        20,
    );
    let standing = player(&scan).standing;
    assert_eq!(standing.syndicates["CetusSyndicate"].standing, 45_000);
    assert_eq!(standing.read_at, Some(10));
    assert_eq!(standing.daily_left["DailyAffiliationCetus"], 9_000);
    assert_eq!(standing.daily_read_at, Some(20));
}

#[test]
fn a_state_without_a_scan_has_no_standing() {
    let standing = player(&ScanState::default()).standing;
    assert!(standing.is_empty());
    assert_eq!(standing.read_at, None);
    assert_eq!(standing.daily_read_at, None);
}
