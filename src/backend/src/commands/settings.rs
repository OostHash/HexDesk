//! The settings commands. The store itself, its defaults and its typed keys
//! live in `src/backend/crates/persist/src/settings.rs`.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use tauri::{Emitter, State};

use crate::app::events;
use crate::app::state::AppState;

#[derive(serde::Serialize, Clone)]
struct ModelProgress {
    received: u64,
    total: u64,
}

/// Tells the windows how far a model download is, at most once per percent.
fn model_progress(app: tauri::AppHandle) -> hexdesk_capture::DownloadProgress {
    let told = AtomicU64::new(u64::MAX);
    Arc::new(move |received, total| {
        let percent = received * 100 / total.max(1);
        if told.swap(percent, Ordering::Relaxed) != percent {
            let _ = app.emit(
                events::OCR_MODEL_PROGRESS,
                ModelProgress { received, total },
            );
        }
    })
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
        let progress = model_progress(app.clone());
        tokio::task::spawn_blocking(move || hexdesk_capture::prepare_models(&progress))
            .await
            .map_err(|error| format!("prepare the OCR models: {error}"))??;
    }
    state.settings.merge(|map| {
        map.insert(
            hexdesk_persist::settings::keys::OCR_MODELS.to_string(),
            serde_json::Value::Bool(enabled),
        );
    })?;
    hexdesk_capture::set_ocrs_fallback_allowed(enabled);
    app.emit(events::SETTINGS_UPDATED, ()).ok();
    Ok(())
}

/// Each OCR model with whether it is present and verified.
#[tauri::command]
pub(crate) async fn get_ocr_model_status() -> Result<Vec<hexdesk_capture::ModelStatus>, String> {
    tokio::task::spawn_blocking(hexdesk_capture::model_status)
        .await
        .map_err(|error| format!("check the OCR models: {error}"))
}

/// Stops using the OCR models and deletes them.
#[tauri::command]
pub(crate) async fn remove_ocr_models(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<(), String> {
    state.settings.merge(|map| {
        map.insert(
            hexdesk_persist::settings::keys::OCR_MODELS.to_string(),
            serde_json::Value::Bool(false),
        );
    })?;
    hexdesk_capture::set_ocrs_fallback_allowed(false);
    app.emit(events::SETTINGS_UPDATED, ()).ok();
    tokio::task::spawn_blocking(hexdesk_capture::remove_models)
        .await
        .map_err(|error| format!("remove the OCR models: {error}"))?
}

/// Removes the OCR models, then downloads, verifies and loads the pinned ones.
#[tauri::command]
pub(crate) async fn redownload_ocr_models(app: tauri::AppHandle) -> Result<(), String> {
    let progress = model_progress(app);
    tokio::task::spawn_blocking(move || hexdesk_capture::redownload_models(&progress))
        .await
        .map_err(|error| format!("download the OCR models: {error}"))?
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
