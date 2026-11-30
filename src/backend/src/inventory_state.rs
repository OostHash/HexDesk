//! The player state file: what the last full account blob showed the player
//! owns, read at startup so counts are known before the game runs. The state
//! itself lives in `src/backend/crates/player/src/state.rs`.

use std::path::Path;

pub(crate) use hexdesk_player::{is_unique_path, modular_component_path, PlayerState};

/// The stored player state, or an empty one when the file is missing or
/// unreadable.
pub(crate) fn load_player_state(path: &Path) -> PlayerState {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str::<PlayerState>(&s).ok())
        .map(PlayerState::normalized)
        .unwrap_or_default()
}

/// Writes the player state atomically.
pub(crate) fn save_player_state(path: &Path, state: &PlayerState) -> Result<(), String> {
    let json = serde_json::to_string(state).map_err(|e| e.to_string())?;
    hexdesk_persist::atomic_write(path, json.as_bytes()).map_err(|e| e.to_string())
}

/// Rewrites a stored player state that is not in the current shape, such as
/// one from a version that also stored catalogue facts with every item, and
/// returns the state. A file that does not parse is left as it is.
pub(crate) fn migrate_player_state(path: &Path) -> PlayerState {
    let Ok(text) = std::fs::read_to_string(path) else {
        return PlayerState::default();
    };
    let Ok(stored) = serde_json::from_str::<serde_json::Value>(&text) else {
        return PlayerState::default();
    };
    let Ok(state) = serde_json::from_value::<PlayerState>(stored.clone()) else {
        return PlayerState::default();
    };
    let state = state.normalized();
    if serde_json::to_value(&state).ok().as_ref() != Some(&stored) {
        match save_player_state(path, &state) {
            Ok(()) => hexdesk_diag::info!(
                scanner,
                items = state.items.len(),
                "Player state rewritten in the current format"
            ),
            Err(error) => {
                hexdesk_diag::warn!(scanner, error = %error, "Player state could not be rewritten")
            }
        }
    }
    state
}

#[cfg(test)]
mod tests {
    use super::*;
    use hexdesk_model::ItemId;

    /// An entry as an earlier version stored it, with catalogue facts and
    /// a modular part with its name.
    const LEGACY: &str = r#"{
        "items": {
            "/Lotus/Powersuits/Excalibur/Excalibur": {
                "unique_name": "/Lotus/Powersuits/Excalibur/Excalibur",
                "name": "Excalibur",
                "amount": 1,
                "mastery_rank": 30,
                "category": "Warframes",
                "masterable": true,
                "tradable": false,
                "max_level_cap": 30
            },
            "/Lotus/Weapons/Operator/Pistols/DrifterPistol/DrifterPistolPlayerWeapon": {
                "unique_name": "/Lotus/Weapons/Operator/Pistols/DrifterPistol/DrifterPistolPlayerWeapon",
                "amount": 1,
                "modular_parts": [{ "path": "/Lotus/Weapons/Sentients/OperatorAmplifiers/SentTrainingAmplifier/SentAmpTrainingBarrel", "name": "Mote Prism" }]
            },
            "/Lotus/StoreItems/Types/Recipes/Weapons/AkboltoBlueprint": {
                "unique_name": "/Lotus/StoreItems/Types/Recipes/Weapons/AkboltoBlueprint",
                "amount": 2,
                "category": "Blueprints",
                "ducat_price": 15,
                "vaulted": true,
                "relic_reward": true,
                "is_stackable": true
            },
            "/Lotus/Upgrades/Mods/Rifle/WeaponDamageAmountMod": {
                "unique_name": "/Lotus/Upgrades/Mods/Rifle/WeaponDamageAmountMod",
                "name": "Serration",
                "amount": 3,
                "mod_max_rank": 10,
                "mod_ranks": { "0": 2, "10": 1 }
            }
        },
        "mastery_rank": 25
    }"#;

    fn temp_file(name: &str, text: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("hexdesk-player-state-{name}"));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("inventory_state_cache.json");
        std::fs::write(&path, text).unwrap();
        path
    }

    #[test]
    fn a_legacy_file_migrates_to_ownership_only() {
        let path = temp_file("legacy", LEGACY);
        let state = migrate_player_state(&path);

        let written: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        for item in written["items"].as_object().unwrap().values() {
            for field in [
                "unique_name",
                "name",
                "category",
                "ducat_price",
                "vaulted",
                "relic_reward",
                "tradable",
                "masterable",
                "mod_max_rank",
                "max_level_cap",
            ] {
                assert!(item.get(field).is_none(), "{field} is still stored");
            }
        }
        let parts = &written["items"]
            ["/Lotus/Weapons/Operator/Pistols/DrifterPistol/DrifterPistolPlayerWeapon"]
            ["modular_parts"][0];
        assert!(parts.get("name").is_none());

        let blueprint = ItemId::from_path("/Lotus/Types/Recipes/Weapons/AkboltoBlueprint");
        assert_eq!(state.items[&blueprint].amount, 2);
        assert!(state.items[&blueprint].is_stackable);
        let excalibur = ItemId::from_path("/Lotus/Powersuits/Excalibur/Excalibur");
        assert_eq!(state.items[&excalibur].mastery_rank, 30);
        assert_eq!(state.mastery_rank, Some(25));
        assert_eq!(state, load_player_state(&path));

        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn a_current_file_is_not_rewritten() {
        let path = temp_file("current", LEGACY);
        migrate_player_state(&path);
        let first = std::fs::metadata(&path).unwrap().modified().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(20));
        migrate_player_state(&path);
        assert_eq!(std::fs::metadata(&path).unwrap().modified().unwrap(), first);

        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn an_unreadable_file_is_left_alone() {
        let path = temp_file("unreadable", "{ not json");
        assert_eq!(migrate_player_state(&path), PlayerState::default());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "{ not json");

        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }
}
