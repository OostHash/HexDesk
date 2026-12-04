//! The warframe.market session and status for the whole app, whether or not
//! a window is open: restored at start, checked while logged in, set
//! invisible by the timer and on quit, by the rules in
//! `src/backend/crates/market/src/presence.rs`. The token stays in the
//! backend and the Windows credential store; windows get the player and
//! status with `wfm-session`.

use std::sync::mpsc;
use std::sync::Mutex;
use std::time::Duration;

use hexdesk_diag::{DiagError, Kind, Source};
use hexdesk_market::presence::{auto_invisible_due, status_check, StatusCheck, STATUS_POLL_MS};
use hexdesk_persist::settings::keys;
use hexdesk_platform::{CredentialStore, Platform};
use tauri::{AppHandle, Emitter, Manager};
use tracing::{info, warn};

use crate::app::state::AppState;
use crate::app::{clock, events};

/// Where the saved session lives in the Windows credential store.
const CREDENTIAL_TARGET: &str = "HexDesk_WFM";
/// How often the loop looks at the timer and the status check.
const TICK: Duration = Duration::from_secs(15);
/// How long quitting waits for going invisible.
const QUIT_TIMEOUT: Duration = Duration::from_secs(8);

/// The timers of the session.
#[derive(Debug, Default)]
pub(crate) struct Presence {
    /// When the auto-invisible timer started; `None` while it does not run.
    armed_at: Mutex<Option<i64>>,
    /// When the status was last checked.
    checked_at: Mutex<i64>,
}

/// Restores the saved session and keeps the status for the rest of the run,
/// on its own thread.
pub(crate) fn start(app: &AppHandle) {
    let handle = app.clone();
    app.state::<AppState>()
        .settings
        .on_change(move |changes, _| {
            if changes.contains(keys::WFM_AUTO_INVISIBLE)
                || changes.contains(keys::WFM_AUTO_INVISIBLE_MINS)
            {
                arm(&handle);
            }
        });
    let app = app.clone();
    std::thread::spawn(move || {
        restore(&app);
        loop {
            std::thread::sleep(TICK);
            tick(&app);
        }
    });
}

/// Sends the player and status, or null when logged out, to every window.
fn publish(app: &AppHandle) {
    let identity = app.state::<AppState>().market.client.identity();
    let _ = app.emit(events::WFM_SESSION, identity);
}

/// Starts the auto-invisible timer anew while logged in.
fn arm(app: &AppHandle) {
    let state = app.state::<AppState>();
    let logged_in = state.market.client.identity().is_some();
    *state
        .market
        .presence
        .armed_at
        .lock()
        .unwrap_or_else(|e| e.into_inner()) = logged_in.then(clock::now_millis);
}

fn save_token(app: &AppHandle, email: &str) {
    let Some(token) = app.state::<AppState>().market.client.token_json() else {
        return;
    };
    if let Err(error) = Platform::save_credentials(CREDENTIAL_TARGET, email, &token) {
        warn!(%error, "warframe.market session could not be saved");
    }
}

/// The saved session, restored once at start. Saving it again keeps the
/// fresh token it carries.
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
        if wfm.restore_from_json(&token).is_err() {
            info!("saved warframe.market session was not accepted; Trading asks to log in");
            return;
        }
        info!("warframe.market session restored");
        save_token(app, &email);
        if state.settings.snapshot().wfm_invisible_on_start() {
            let _ = set_status(app, "invisible");
        }
    }
    arm(app);
    publish(app);
}

/// One pass of the loop: the auto-invisible timer, then the status check
/// when it is due.
fn tick(app: &AppHandle) {
    let state = app.state::<AppState>();
    if state.market.client.identity().is_none() {
        return;
    }
    let now = clock::now_millis();
    if let Some(minutes) = state.settings.snapshot().wfm_auto_invisible_minutes() {
        let due = {
            let mut armed = state
                .market
                .presence
                .armed_at
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            let due = armed.is_some_and(|at| auto_invisible_due(at, minutes, now));
            if due {
                *armed = None;
            }
            due
        };
        if due {
            info!(
                minutes,
                "going invisible on warframe.market after the set minutes"
            );
            let _ = set_status(app, "invisible");
        }
    }
    let check = {
        let mut checked = state
            .market
            .presence
            .checked_at
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let check = now - *checked >= STATUS_POLL_MS;
        if check {
            *checked = now;
        }
        check
    };
    if check {
        check_status(app);
    }
}

/// warframe.market sometimes drops the player to offline; then the status
/// they had is set again.
fn check_status(app: &AppHandle) {
    let wfm = &app.state::<AppState>().market.client;
    let Some((_, known)) = wfm.identity() else {
        return;
    };
    let Ok(fetched) = wfm.fetch_status() else {
        return;
    };
    match status_check(&known, &fetched) {
        StatusCheck::Take(status) => wfm.set_cached_status(status),
        StatusCheck::SetAgain(status) => {
            info!(status = %status, "warframe.market reported offline; setting the status again");
            if wfm.set_status(&status).is_err() {
                wfm.set_cached_status("offline".to_string());
            }
        }
    }
    if wfm.identity().map(|(_, status)| status) != Some(known) {
        publish(app);
    }
}

/// Sets the status on warframe.market and tells every window.
pub(crate) fn set_status(app: &AppHandle, status: &str) -> Result<(), DiagError> {
    let result = app.state::<AppState>().market.client.set_status(status);
    publish(app);
    result
}

/// Logs in, saves the session when `remember` asks for it and starts
/// invisible, so the player decides when to appear. Returns the player and
/// status.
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
    let _ = set_status(app, "invisible");
    arm(app);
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
    let state = app.state::<AppState>();
    state.market.client.clear_session();
    *state
        .market
        .presence
        .armed_at
        .lock()
        .unwrap_or_else(|e| e.into_inner()) = None;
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

/// Goes invisible before HexDesk quits when the setting asks for it, waiting
/// at most [`QUIT_TIMEOUT`] so a slow warframe.market never blocks quitting.
pub(crate) fn before_quit(app: &AppHandle) {
    let state = app.state::<AppState>();
    if !state.settings.snapshot().wfm_invisible_on_close()
        || state.market.client.identity().is_none()
    {
        return;
    }
    let (done, wait) = mpsc::channel();
    let wfm = state.market.client.clone();
    std::thread::spawn(move || {
        let _ = done.send(wfm.set_status("invisible").is_ok());
    });
    match wait.recv_timeout(QUIT_TIMEOUT) {
        Ok(true) => info!("went invisible on warframe.market before quitting"),
        Ok(false) => warn!("could not go invisible on warframe.market before quitting"),
        Err(_) => warn!("going invisible on warframe.market took too long; quitting anyway"),
    }
}
