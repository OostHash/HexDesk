//! The warframe.market session and status for the whole app, whether or not
//! a window is open: restored at start, read while logged in and set
//! invisible at start and on quit when the settings ask for it, by the rules
//! in `src/backend/crates/market/src/presence.rs`. warframe.market is the
//! source of truth for the status, so HexDesk only sets one the player chose,
//! or invisible after warframe.market reported them visible. The token stays
//! in the backend and the Windows credential store; windows get the player
//! and status with `wfm-session`.

use std::sync::mpsc;
use std::time::Duration;

use hexdesk_diag::{DiagError, Kind, Source};
use hexdesk_market::presence::{may_go_invisible, status_duration, STATUS_POLL_MS};
use hexdesk_platform::{CredentialStore, Platform};
use tauri::{AppHandle, Emitter, Manager};
use tracing::{info, warn};

use super::client::Wfm;
use crate::app::events;
use crate::app::state::AppState;

/// Where the saved session lives in the Windows credential store.
const CREDENTIAL_TARGET: &str = "HexDesk_WFM";
/// How long quitting waits for going invisible.
const QUIT_TIMEOUT: Duration = Duration::from_secs(8);

/// Restores the saved session, then reads the status every
/// [`STATUS_POLL_MS`] for the rest of the run, on its own thread.
pub(crate) fn start(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        restore(&app);
        loop {
            std::thread::sleep(Duration::from_millis(STATUS_POLL_MS.unsigned_abs()));
            read_status(&app);
        }
    });
}

/// Sends the player and status, or null when logged out, to every window.
fn publish(app: &AppHandle) {
    let identity = app.state::<AppState>().market.client.identity();
    let _ = app.emit(events::WFM_SESSION, identity);
}

fn save_token(app: &AppHandle, email: &str) {
    let Some(token) = app.state::<AppState>().market.client.token_json() else {
        return;
    };
    if let Err(error) = Platform::save_credentials(CREDENTIAL_TARGET, email, &token) {
        warn!(%error, "warframe.market session could not be saved");
    }
}

/// Sets `status` with the duration the settings give it.
fn send_status(app: &AppHandle, wfm: &Wfm, status: &str) -> Result<(), DiagError> {
    let minutes = app
        .state::<AppState>()
        .settings
        .snapshot()
        .wfm_auto_invisible_minutes();
    wfm.set_status(status, status_duration(status, minutes))
}

/// The saved session, restored once at start. Saving it again keeps the
/// fresh token it carries. With "invisible on start", a player
/// warframe.market reports visible goes invisible.
fn restore(app: &AppHandle) {
    let state = app.state::<AppState>();
    let wfm = &state.market.client;
    if wfm.identity().is_none() {
        let saved = match Platform::load_credentials(CREDENTIAL_TARGET) {
            Ok(saved) => saved,
            Err(error) => {
                warn!(%error, "saved warframe.market session could not be read");
                None
            }
        };
        let Some((email, token)) = saved else {
            return;
        };
        let Ok((_, reported)) = wfm.restore_from_json(&token) else {
            info!("saved warframe.market session was not accepted; Trading asks to log in");
            return;
        };
        info!(status = %reported, "warframe.market session restored");
        save_token(app, &email);
        if state.settings.snapshot().wfm_invisible_on_start() && may_go_invisible(&reported) {
            match send_status(app, wfm, "invisible") {
                Ok(()) => info!("went invisible on warframe.market at start"),
                Err(_) => warn!("could not go invisible on warframe.market at start"),
            }
        }
    }
    publish(app);
}

/// Takes the status warframe.market reports, which may have been changed by
/// another client or by the end of its duration, and tells the windows when
/// it changed.
fn read_status(app: &AppHandle) {
    let wfm = &app.state::<AppState>().market.client;
    let Some((_, known)) = wfm.identity() else {
        return;
    };
    let Ok(reported) = wfm.fetch_status() else {
        return;
    };
    if reported != known {
        info!(from = %known, to = %reported, "warframe.market status changed");
        wfm.set_cached_status(reported);
        publish(app);
    }
}

/// Sets the status the player chose and tells every window.
pub(crate) fn set_status(app: &AppHandle, status: &str) -> Result<(), DiagError> {
    let result = send_status(app, &app.state::<AppState>().market.client, status);
    publish(app);
    result
}

/// Logs in and saves the session when `remember` asks for it. The status
/// stays what warframe.market reports. Returns the player and status.
pub(crate) fn login(
    app: &AppHandle,
    email: &str,
    password: &str,
    remember: bool,
) -> Result<(String, String), DiagError> {
    let wfm = &app.state::<AppState>().market.client;
    wfm.login(email, password)?;
    if remember {
        save_token(app, email);
    }
    publish(app);
    wfm.identity().ok_or_else(|| {
        DiagError::new(
            Source::Market,
            Kind::Internal,
            "Logged in, but the warframe.market session is missing",
        )
    })
}

/// Ends the session and forgets the saved one. A saved session outlives the
/// one in memory, so the next start would restore it if it stayed.
pub(crate) fn logout(app: &AppHandle) -> Result<(), DiagError> {
    app.state::<AppState>().market.client.clear_session();
    publish(app);
    Platform::delete_credentials(CREDENTIAL_TARGET).map_err(|e| {
        DiagError::new(
            Source::Market,
            Kind::Io,
            "Signed out, but the saved warframe.market sign-in could not be removed",
        )
        .caused_by_text(e)
        .log()
    })
}

/// With "invisible on close", reads the status and goes invisible when
/// warframe.market reports the player visible, waiting at most
/// [`QUIT_TIMEOUT`] so a slow warframe.market never blocks quitting.
pub(crate) fn before_quit(app: &AppHandle) {
    let state = app.state::<AppState>();
    if !state.settings.snapshot().wfm_invisible_on_close()
        || state.market.client.identity().is_none()
    {
        return;
    }
    let (done, wait) = mpsc::channel();
    let handle = app.clone();
    std::thread::spawn(move || {
        let wfm = &handle.state::<AppState>().market.client;
        let outcome = match wfm.fetch_status() {
            Ok(reported) if may_go_invisible(&reported) => {
                Some(send_status(&handle, wfm, "invisible").is_ok())
            }
            Ok(_) => None,
            Err(_) => Some(false),
        };
        let _ = done.send(outcome);
    });
    match wait.recv_timeout(QUIT_TIMEOUT) {
        Ok(Some(true)) => info!("went invisible on warframe.market before quitting"),
        Ok(None) => info!("warframe.market status was not visible; left as it is on quit"),
        Ok(Some(false)) => warn!("could not go invisible on warframe.market before quitting"),
        Err(_) => warn!("going invisible on warframe.market took too long; quitting anyway"),
    }
}
