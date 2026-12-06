//! Durable storage and migration of the player's last full inventory state.

use std::path::Path;

use hexdesk_player::PlayerState;

/// The stored player state, or an empty one when the file is missing or
/// unreadable.
pub fn load_player_state(path: &Path) -> PlayerState {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str::<PlayerState>(&text).ok())
        .map(PlayerState::normalized)
        .unwrap_or_default()
}

/// Writes the player state atomically.
pub fn save_player_state(path: &Path, state: &PlayerState) -> Result<(), String> {
    let json = serde_json::to_string(state).map_err(|error| error.to_string())?;
    crate::atomic_write(path, json.as_bytes()).map_err(|error| error.to_string())
}

/// Rewrites a stored player state that is not in the current shape and returns
/// the normalized state. A file that does not parse is left as it is.
pub fn migrate_player_state(path: &Path) -> PlayerState {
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
            Ok(()) => tracing::info!(
                target: "hexdesk::scanner",
                items = state.items.len(),
                "player state rewritten in the current format"
            ),
            Err(error) => tracing::warn!(
                target: "hexdesk::scanner",
                %error,
                "player state could not be rewritten"
            ),
        }
    }
    state
}

#[cfg(test)]
mod tests {
    use super::*;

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

        let owned = |path: &str| {
            state
                .items
                .iter()
                .find(|(id, _)| id.as_str() == path)
                .map(|(_, item)| item)
                .expect("stored item")
        };
        let blueprint = owned("/Lotus/Types/Recipes/Weapons/AkboltoBlueprint");
        assert_eq!(blueprint.amount, 2);
        assert!(blueprint.is_stackable);
        let excalibur = owned("/Lotus/Powersuits/Excalibur/Excalibur");
        assert_eq!(excalibur.mastery_rank, 30);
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

    #[test]
    fn standing_survives_a_restart() {
        let state: PlayerState = serde_json::from_value(serde_json::json!({
            "standing": {
                "syndicates": {"CetusSyndicate": {"standing": -1200, "rank": 2}},
                "read_at": 1_700_000_000_000_i64,
                "daily_left": {"DailyAffiliationCetus": 9000},
                "daily_read_at": 1_700_000_000_000_i64
            }
        }))
        .unwrap();
        assert!(!state.standing.is_empty());
        let path = temp_file("standing", "{}");
        save_player_state(&path, &state).unwrap();
        assert_eq!(load_player_state(&path).standing, state.standing);
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }
}
