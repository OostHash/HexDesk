//! The settings commands. The store itself, its defaults and its typed keys
//! live in `src/backend/crates/persist/src/settings.rs`.

use tauri::{Emitter, State};

use crate::app::events;
use crate::app::state::AppState;

/// Applies the stored OCR model choice at startup.
pub(crate) fn load_ocr_models_setting(map: &serde_json::Map<String, serde_json::Value>) {
    hexdesk_capture::set_ocrs_fallback_allowed(models_allowed(map));
}

/// Allows or stops the ocrs models. Allowing prepares and validates them
/// before the setting becomes active.
#[tauri::command]
pub(crate) async fn set_ocr_models(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    enabled: bool,
) -> Result<(), String> {
    if enabled {
        tokio::task::spawn_blocking(|| {
            hexdesk_capture::prepare_provider(hexdesk_capture::Provider::Ocrs)
        })
        .await
        .map_err(|error| format!("prepare the OCR models: {error}"))??;
    }
    state.settings.merge(|map| {
        map.insert("ocrModels".to_string(), serde_json::Value::Bool(enabled));
    })?;
    hexdesk_capture::set_ocrs_fallback_allowed(enabled);
    app.emit(events::SETTINGS_UPDATED, ()).ok();
    Ok(())
}

/// The `ocrModels` setting. An older settings file without it allows the
/// models when it selected ocrs as an OCR engine.
fn models_allowed(map: &serde_json::Map<String, serde_json::Value>) -> bool {
    if let Some(allowed) = map.get("ocrModels").and_then(|value| value.as_bool()) {
        return allowed;
    }
    let ocrs = |value: &serde_json::Value| value.as_str() == Some("ocrs");
    map.get("ocrEngine").is_some_and(ocrs)
        || map
            .get("ocrEngines")
            .and_then(|value| value.as_object())
            .is_some_and(|engines| engines.values().any(ocrs))
}

#[tauri::command]
pub(crate) fn load_settings(state: State<AppState>) -> String {
    std::fs::read_to_string(state.settings.path()).unwrap_or_default()
}

/// Merges the frontend's partial settings over the file, so keys it does not
/// send (window geometry, backend keys) stay.
#[tauri::command]
pub(crate) fn save_settings(
    app: tauri::AppHandle,
    state: State<AppState>,
    json: String,
) -> Result<(), String> {
    let serde_json::Value::Object(new_map) =
        serde_json::from_str(&json).map_err(|e| e.to_string())?
    else {
        return Err("settings must be a JSON object".to_string());
    };
    state.settings.merge(|existing| {
        for (k, v) in new_map {
            existing.insert(k, v);
        }
    })?;
    app.emit(events::SETTINGS_UPDATED, ()).ok();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn allowed(value: serde_json::Value) -> bool {
        models_allowed(value.as_object().unwrap())
    }

    #[test]
    fn the_models_are_off_without_a_setting() {
        assert!(!allowed(json!({})));
    }

    #[test]
    fn the_setting_wins() {
        assert!(allowed(json!({ "ocrModels": true })));
        assert!(!allowed(json!({ "ocrModels": false, "ocrEngine": "ocrs" })));
    }

    #[test]
    fn an_earlier_choice_of_ocrs_allows_the_models() {
        assert!(allowed(json!({ "ocrEngine": "ocrs" })));
        assert!(allowed(
            json!({ "ocrEngines": { "title": "windows", "riven": "ocrs" } })
        ));
        assert!(!allowed(json!({ "ocrEngine": "windows" })));
    }
}
