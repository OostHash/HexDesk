//! The player state built from an account blob, and how a start splits it.

use std::collections::{HashMap, HashSet};

use hexdesk_blob::{BlobInventory, BlobStackableEntry, BlobUniqueEntry, ModCount};
use hexdesk_model::ItemId;
use hexdesk_player::{OwnedItem, PlayerState};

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
