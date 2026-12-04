//! OS notifications for watched fissures
//! (`src/backend/crates/worldstate/src/watch.rs`): checked after every
//! worldstate refresh and whenever the watches or the notification switch
//! change, whether or not a window is open.

use std::sync::Mutex;

use hexdesk_worldstate::{active_fissures, alert_text, watches_from, FissureAlerts, FissureWatch};
use tauri::Manager;
use tauri_plugin_notification::{NotificationExt, PermissionState};
use tracing::{info, warn};

use crate::app::state::AppState;
use crate::runtime::worldstate::parsed_worldstate;

const WATCHES: &str = "fissureWatches";
const NOTIFICATIONS: &str = "fissureNotifications";

static ALERTS: Mutex<Option<FissureAlerts>> = Mutex::new(None);

/// The watches and whether notifications are on, from the settings.
fn preferences(state: &AppState) -> (Vec<FissureWatch>, bool) {
    let settings = state.settings.snapshot();
    let watches = watches_from(settings.get(WATCHES));
    let enabled = settings
        .get(NOTIFICATIONS)
        .and_then(serde_json::Value::as_bool)
        != Some(false);
    (watches, enabled)
}

/// Starts with the watches saved now, which announce nothing until they see
/// a new fissure, and checks again whenever the watches or the switch change.
pub(crate) fn start(app: &tauri::AppHandle) {
    let state = app.state::<AppState>();
    let (saved, _) = preferences(&state);
    *ALERTS.lock().unwrap_or_else(|e| e.into_inner()) = Some(FissureAlerts::new(&saved));
    let handle = app.clone();
    state.settings.on_change(move |changes, _| {
        if changes.contains(WATCHES) || changes.contains(NOTIFICATIONS) {
            let handle = handle.clone();
            // The worldstate is parsed outside the settings write.
            std::thread::spawn(move || check(&handle));
        }
    });
}

/// Announces the watched fissures that are new since the last check.
pub(crate) fn check(app: &tauri::AppHandle) {
    let state = app.state::<AppState>();
    let Some(worldstate) = parsed_worldstate(&state) else {
        return;
    };
    let (watches, enabled) = preferences(&state);
    let fresh = {
        let mut alerts = ALERTS.lock().unwrap_or_else(|e| e.into_inner());
        let Some(alerts) = alerts.as_mut() else {
            return;
        };
        alerts.update(&active_fissures(&worldstate), &watches, enabled)
    };
    let Some((title, body)) = alert_text(&fresh, crate::app::clock::now_millis()) else {
        return;
    };
    // Without permission the notification is skipped; asking is left to a
    // click in the app, where the prompt makes sense.
    if !matches!(
        app.notification().permission_state(),
        Ok(PermissionState::Granted)
    ) {
        info!(
            count = fresh.len(),
            "watched fissures not announced: notifications are not allowed"
        );
        return;
    }
    if let Err(error) = app.notification().builder().title(title).body(body).show() {
        warn!(%error, "watched fissure notification could not be shown");
    } else {
        info!(count = fresh.len(), "watched fissures announced");
    }
}
