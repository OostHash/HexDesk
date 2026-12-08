//! The warframe.market session and status for the whole app, whether or not
//! a window is open. warframe.market reports the player's status after
//! sign-in. HexDesk keeps the socket open while the player is visible and
//! reopens it when a status change needs it. HexDesk only sends a status
//! after receiving the current one, by the rules in
//! `src/backend/crates/market/src/presence.rs`. The messages are read under
//! the trust policy in `src/backend/crates/market/src/socket.rs`. The token
//! stays in the backend and the Windows credential store; windows get the
//! player and status with `wfm-session`.

use std::collections::HashMap;
use std::sync::mpsc;
use std::sync::{Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use hexdesk_diag::{DiagError, Kind, Source};
use hexdesk_market::api::SOCKET_URL;
use hexdesk_market::presence::{keep_for, Connection, StatusLink};
use hexdesk_market::socket::{self, ChosenStatus, Incoming, Status, StatusReport};
use hexdesk_net::{Backoff, Flow, Live, LiveHandler, LiveOptions, LiveState};
use hexdesk_persist::settings::{keys, KEEP_STATUS_MINUTES, KEEP_WHILE_CONNECTED};
use hexdesk_platform::{CredentialStore, Platform};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use tracing::{debug, info, warn};

use crate::app::events;
use crate::app::state::AppState;

/// Where the saved session lives in the Windows credential store.
const CREDENTIAL_TARGET: &str = "HexDesk_WFM";
/// How long quitting waits for going invisible and closing the connection.
const QUIT_TIMEOUT: Duration = Duration::from_secs(8);
/// How long a status command waits for warframe.market's answer.
const ANSWER_TIMEOUT: Duration = Duration::from_secs(10);

/// The connection's settings. Every wait between attempts is logged, so the
/// longest is a minute.
fn live_options() -> LiveOptions {
    LiveOptions {
        protocol: Some(socket::PROTOCOL.to_string()),
        timeout: Duration::from_secs(10),
        idle_timeout: Duration::from_millis(socket::IDLE_TIMEOUT_MS),
        backoff: Backoff {
            first: Duration::from_secs(2),
            max: Duration::from_secs(60),
            stable_after: Duration::from_secs(60),
        },
    }
}

/// The answer to a status command: the status warframe.market set, or its
/// error code.
type Answer = Result<StatusReport, Option<String>>;

#[derive(Clone, Copy)]
enum StatusChange {
    Choose(ChosenStatus),
    UpdateDuration,
    GoInvisible,
}

impl StatusChange {
    fn target(self, current: Status) -> Option<ChosenStatus> {
        match self {
            Self::Choose(chosen) => Some(chosen),
            Self::UpdateDuration => {
                ChosenStatus::parse(current.as_str()).filter(|chosen| chosen.takes_duration())
            }
            Self::GoInvisible => current.is_visible().then_some(ChosenStatus::Invisible),
        }
    }
}

/// The open connection and what it has learned.
#[derive(Default)]
pub(crate) struct Presence {
    // The owner serializes session and status changes. Socket callbacks use only the link lock.
    operation: Mutex<()>,
    live: Mutex<Option<Live>>,
    link: Mutex<Link>,
    changed: Condvar,
}

struct Link {
    status: StatusLink,
    /// Status commands waiting for their answer, by message id.
    pending: HashMap<String, mpsc::Sender<Answer>>,
    next_id: u64,
    hold_open: bool,
    pausing: bool,
}

impl Default for Link {
    fn default() -> Link {
        Link {
            status: StatusLink::closed(),
            pending: HashMap::new(),
            next_id: 0,
            hold_open: false,
            pausing: false,
        }
    }
}

impl Link {
    fn next_id(&mut self) -> String {
        self.next_id += 1;
        self.next_id.to_string()
    }

    /// The connection is gone and HexDesk tries again: what it reported no
    /// longer holds, and waiting commands get no answer.
    fn lost(&mut self) {
        self.status.lost();
        self.pending.clear();
    }

    /// Marks the socket for closure once it has no status command to finish.
    fn pause_if_hidden(&mut self) -> bool {
        if !self.hold_open
            && self
                .status
                .status()
                .is_some_and(|report| !report.status.is_visible())
        {
            self.pausing = true;
        }
        self.pausing
    }

    fn close(&mut self) {
        if std::mem::take(&mut self.pausing) {
            self.status.idle();
        } else {
            self.status.close();
        }
        self.pending.clear();
    }
}

impl Presence {
    fn operation(&self) -> MutexGuard<'_, ()> {
        self.operation.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn link(&self) -> MutexGuard<'_, Link> {
        self.link.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn live(&self) -> MutexGuard<'_, Option<Live>> {
        self.live.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// Restores the saved session on its own thread and opens the connection.
pub(crate) fn start(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        let state = app.state::<AppState>();
        let _operation = state.market.presence.operation();
        restore(&app);
        if state.market.client.identity().is_some() {
            let _ = connect(&app, true);
        }
    });
}

/// The session as the windows show it.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SessionView {
    user: String,
    /// The status warframe.market last reported.
    status: String,
    /// "closed", "idle", "connecting", "reconnecting" or "connected".
    connection: &'static str,
    /// When the status ends, in Unix milliseconds; null while it lasts as
    /// long as a client of the player is connected.
    until_ms: Option<i64>,
    /// How long a status the player chooses lasts, in minutes; null while
    /// HexDesk is connected.
    keep_minutes: Option<u32>,
}

/// The session, or `None` when logged out.
pub(crate) fn session(state: &AppState) -> Option<SessionView> {
    let (user, status) = state.market.client.identity()?;
    let link = state.market.presence.link();
    Some(SessionView {
        user,
        status,
        connection: link.status.connection().as_str(),
        until_ms: link.status.status().and_then(|report| report.until_ms),
        keep_minutes: state.settings.snapshot().wfm_keep_status_minutes(),
    })
}

/// Sends the session, or null when logged out, to every window.
fn publish(app: &AppHandle) {
    let view = session(app.state::<AppState>().inner());
    let _ = app.emit(events::WFM_SESSION, view);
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
    let wfm = &app.state::<AppState>().market.client;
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
    }
    publish(app);
}

/// Opens the connection for the current operation if there is no usable socket.
fn connect(app: &AppHandle, at_start: bool) -> Result<(), DiagError> {
    let state = app.state::<AppState>();
    if state.market.client.identity().is_none() {
        return Err(failure(Kind::Invalid, "Not signed in to warframe.market"));
    }
    let presence = &state.market.presence;
    let mut live = presence.live();
    {
        let link = presence.link();
        if live.is_some()
            && !link.pausing
            && !matches!(
                link.status.connection(),
                Connection::Idle | Connection::Closed
            )
        {
            return Ok(());
        }
    }
    if let Some(previous) = live.take() {
        previous.close();
    }
    let mut link = presence.link();
    let handler = Handler {
        app: app.clone(),
        refresh_first: false,
    };
    *live = Some(
        crate::app::net::client()
            .open_live(SOCKET_URL, live_options(), handler)
            .map_err(|error| {
                failure(
                    Kind::Network,
                    "The connection to warframe.market could not start",
                )
                .caused_by_text(error)
                .log()
            })?,
    );
    link.status = StatusLink::new(at_start);
    Ok(())
}

/// Closes the connection, telling the server, and forgets what it reported.
fn disconnect(app: &AppHandle) {
    let presence = &app.state::<AppState>().market.presence;
    let live = presence.live().take();
    if let Some(live) = live {
        live.close();
    }
    let mut link = presence.link();
    link.pausing = false;
    link.close();
}

/// Sets the status the player chose and waits for warframe.market's answer.
pub(crate) fn set_status(app: &AppHandle, status: &str) -> Result<(), DiagError> {
    let chosen = ChosenStatus::parse(status)
        .ok_or_else(|| failure(Kind::Invalid, "Status must be online, ingame or invisible"))?;
    let state = app.state::<AppState>();
    let _operation = state.market.presence.operation();
    let minutes = state.settings.snapshot().wfm_keep_status_minutes();
    change_status(app, StatusChange::Choose(chosen), minutes, ANSWER_TIMEOUT).map(drop)
}

/// Saves how long a status the player chooses lasts: one of
/// [`KEEP_STATUS_MINUTES`], or `None` for while HexDesk is connected. The
/// current status gets the new duration when warframe.market has reported a
/// visible one.
pub(crate) fn set_keep_status(app: &AppHandle, minutes: Option<u32>) -> Result<(), DiagError> {
    if minutes.is_some_and(|m| !KEEP_STATUS_MINUTES.contains(&m)) {
        return Err(failure(
            Kind::Invalid,
            "Keep status for must be 30, 60, 120 or 240 minutes, or while connected",
        ));
    }
    let state = app.state::<AppState>();
    let _operation = state.market.presence.operation();
    state
        .settings
        .merge(|map| {
            let value = minutes.map_or(serde_json::json!(KEEP_WHILE_CONNECTED), |m| {
                serde_json::json!(m)
            });
            map.insert(keys::WFM_KEEP_STATUS.to_string(), value);
        })
        .map_err(|e| {
            failure(Kind::Io, "Keep status for could not be saved")
                .caused_by_text(e)
                .log()
        })?;
    let _ = app.emit(events::SETTINGS_UPDATED, ());
    info!(minutes = ?minutes, "warframe.market keep status for changed");
    change_status(app, StatusChange::UpdateDuration, minutes, ANSWER_TIMEOUT).map(drop)
}

/// Keeps the socket open until the command finishes, even if a hidden status
/// arrives before the acknowledgement.
fn change_status(
    app: &AppHandle,
    change: StatusChange,
    minutes: Option<u32>,
    wait: Duration,
) -> Result<Option<StatusReport>, DiagError> {
    let state = app.state::<AppState>();
    let presence = &state.market.presence;
    let temporary = {
        let mut link = presence.link();
        link.hold_open = true;
        link.pausing || link.status.connection() == Connection::Idle
    };
    let until = Instant::now() + wait;
    let ready = if matches!(change, StatusChange::Choose(_)) {
        connect(app, false).and_then(|_| wait_for_status(presence, until))
    } else {
        Ok(())
    };
    let result = ready.and_then(|_| {
        send_status(
            app,
            change,
            minutes,
            until.saturating_duration_since(Instant::now()),
        )
    });
    let confirmed_hidden = matches!(&result, Ok(Some(report)) if !report.status.is_visible());
    let visible = state
        .market
        .client
        .identity()
        .and_then(|(_, status)| Status::parse(&status))
        .is_some_and(Status::is_visible);
    let pause = {
        let mut link = presence.link();
        link.hold_open = false;
        if (temporary || confirmed_hidden)
            && !visible
            && matches!(
                link.status.connection(),
                Connection::Connecting | Connection::Reconnecting
            )
        {
            link.pausing = true;
        }
        link.pause_if_hidden()
    };
    if pause {
        let live = presence.live().take();
        if let Some(live) = live {
            live.close();
        }
        let mut link = presence.link();
        if link.pausing {
            link.close();
        }
    }
    publish(app);
    result
}

fn wait_for_status(presence: &Presence, until: Instant) -> Result<(), DiagError> {
    let (link, _) = presence
        .changed
        .wait_timeout_while(
            presence.link(),
            until.saturating_duration_since(Instant::now()),
            |link| !link.status.may_set() && link.status.connection() != Connection::Closed,
        )
        .unwrap_or_else(|error| error.into_inner());
    if link.status.may_set() {
        return Ok(());
    }
    Err(if link.status.connection() == Connection::Closed {
        failure(
            Kind::Network,
            "The connection to warframe.market closed before reporting your status",
        )
    } else {
        failure(
            Kind::Timeout,
            "warframe.market did not report your status in time",
        )
    }
    .log())
}

/// Sends a status command and waits up to `wait` for its answer. Refused
/// until warframe.market has reported the current status on this connection.
fn send_status(
    app: &AppHandle,
    change: StatusChange,
    keep_minutes: Option<u32>,
    wait: Duration,
) -> Result<Option<StatusReport>, DiagError> {
    let presence = &app.state::<AppState>().market.presence;
    let (id, answer, chosen) = {
        let mut link = presence.link();
        let Some(report) = link.status.status().filter(|_| !link.pausing) else {
            return if matches!(change, StatusChange::Choose(_)) {
                Err(failure(
                    Kind::Network,
                    "Status could not be set: not connected to warframe.market yet",
                ))
            } else {
                Ok(None)
            };
        };
        let Some(chosen) = change.target(report.status) else {
            return Ok(None);
        };
        if wait.is_zero() {
            return Err(failure(
                Kind::Timeout,
                "Status could not be set before the connection timed out",
            )
            .log());
        }
        let id = link.next_id();
        let (reply, answer) = mpsc::channel();
        link.pending.insert(id.clone(), reply);
        (id, answer, chosen)
    };
    let keep = keep_for(chosen, keep_minutes);
    let sent = match presence.live().as_ref() {
        Some(live) => live.send(socket::set_status(&id, chosen, keep)),
        None => Err(hexdesk_net::NetError::Transport {
            url: SOCKET_URL.to_string(),
            message: "the connection is not open".to_string(),
        }),
    };
    if let Err(error) = sent {
        presence.link().pending.remove(&id);
        return Err(failure(
            Kind::Network,
            "Status could not be set: the message could not be sent",
        )
        .caused_by_text(error)
        .log());
    }
    info!(
        status = chosen.as_str(),
        ?keep,
        "warframe.market status sent"
    );
    match answer.recv_timeout(wait) {
        Ok(Ok(report)) => Ok(Some(report)),
        Ok(Err(code)) => Err(failure(
            Kind::Invalid,
            "Status could not be set: warframe.market answered with an error",
        )
        .with("code", code.as_deref().unwrap_or("none"))
        .log()),
        Err(mpsc::RecvTimeoutError::Timeout) => {
            presence.link().pending.remove(&id);
            Err(failure(
                Kind::Timeout,
                "Status could not be set: no answer from warframe.market",
            )
            .log())
        }
        Err(mpsc::RecvTimeoutError::Disconnected) => Err(failure(
            Kind::Network,
            "Status could not be set: the connection to warframe.market was lost",
        )
        .log()),
    }
}

fn failure(kind: Kind, message: &'static str) -> DiagError {
    DiagError::new(Source::Market, kind, message)
}

/// Logs in and saves the session when `remember` asks for it, then opens the
/// connection. The status stays what warframe.market reports. Returns the
/// session.
pub(crate) fn login(
    app: &AppHandle,
    email: &str,
    password: &str,
    remember: bool,
) -> Result<SessionView, DiagError> {
    let state = app.state::<AppState>();
    let _operation = state.market.presence.operation();
    let wfm = &state.market.client;
    disconnect(app);
    wfm.login(email, password)?;
    if remember {
        save_token(app, email);
    }
    publish(app);
    let _ = connect(app, false);
    session(app.state::<AppState>().inner()).ok_or_else(|| {
        DiagError::new(
            Source::Market,
            Kind::Internal,
            "Logged in, but the warframe.market session is missing",
        )
    })
}

/// Closes the connection, ends the session and forgets the saved one. A
/// saved session outlives the one in memory, so the next start would restore
/// it if it stayed.
pub(crate) fn logout(app: &AppHandle) -> Result<(), DiagError> {
    let state = app.state::<AppState>();
    let _operation = state.market.presence.operation();
    disconnect(app);
    state.market.client.clear_session();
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

/// With "invisible on close", goes invisible when warframe.market reported
/// the player visible on the open connection; then closes the connection.
/// Without a report there is nothing to go by, so the status is left as it
/// is. Waits at most [`QUIT_TIMEOUT`] so a slow warframe.market never blocks
/// quitting.
pub(crate) fn before_quit(app: &AppHandle) {
    let (done, wait) = mpsc::channel();
    let handle = app.clone();
    std::thread::spawn(move || {
        let state = handle.state::<AppState>();
        let _operation = state.market.presence.operation();
        let setting = state.settings.snapshot().wfm_invisible_on_close();
        let go = state
            .market
            .presence
            .link()
            .status
            .invisible_on_close(setting);
        let outcome = if go {
            match change_status(&handle, StatusChange::GoInvisible, None, QUIT_TIMEOUT) {
                Ok(report) => report.map(|_| true),
                Err(_) => Some(false),
            }
        } else {
            None
        };
        disconnect(&handle);
        let _ = done.send(outcome);
    });
    match wait.recv_timeout(QUIT_TIMEOUT) {
        Ok(Some(true)) => info!("went invisible on warframe.market before quitting"),
        Ok(Some(false)) => warn!("could not go invisible on warframe.market before quitting"),
        Ok(None) => debug!("warframe.market status left as it is on quit"),
        Err(_) => warn!("closing the warframe.market connection took too long; quitting anyway"),
    }
}

/// Takes a status warframe.market reported and tells the windows, which
/// also learn that the connection is up and when the status ends.
fn apply(app: &AppHandle, report: StatusReport, cause: &'static str) {
    let wfm = &app.state::<AppState>().market.client;
    let Some((_, known)) = wfm.identity() else {
        return;
    };
    let status = report.status.as_str();
    if known != status {
        info!(from = %known, to = status, until_ms = ?report.until_ms, cause, "warframe.market status changed");
        wfm.set_cached_status(status.to_string());
    }
    publish(app);
}

/// The connection's side in the app. It runs on the connection's thread.
struct Handler {
    app: AppHandle,
    /// The last sign-in failed or the session was revoked: refresh the
    /// token before signing in again.
    refresh_first: bool,
}

impl Handler {
    fn presence(&self) -> &Presence {
        &self.app.state::<AppState>().inner().market.presence
    }

    /// Goes invisible because of "Go invisible on start". The command waits
    /// for an answer that arrives on this thread, so it is sent from another.
    fn go_invisible_at_start(&self, last_id: u64) {
        let app = self.app.clone();
        std::thread::spawn(move || {
            let state = app.state::<AppState>();
            let _operation = state.market.presence.operation();
            {
                let link = state.market.presence.link();
                if link.next_id != last_id
                    || !link
                        .status
                        .status()
                        .is_some_and(|report| report.status.is_visible())
                {
                    return;
                }
            }
            match change_status(&app, StatusChange::GoInvisible, None, ANSWER_TIMEOUT) {
                Ok(Some(_)) => info!("went invisible on warframe.market at start"),
                Ok(None) => {}
                Err(_) => warn!("could not go invisible on warframe.market at start"),
            }
        });
    }

    /// Hands an answer to the command it answers. The documentation does not
    /// promise a `refId` on answers; without one it goes to the only command
    /// waiting, if there is just one.
    fn answer(&self, ref_id: Option<String>, answer: Answer) {
        let mut link = self.presence().link();
        let id = ref_id.or_else(|| match link.pending.keys().collect::<Vec<_>>()[..] {
            [only] => Some(only.clone()),
            _ => None,
        });
        let reply = id.and_then(|id| link.pending.remove(&id));
        drop(link);
        if let Some(reply) = reply {
            let _ = reply.send(answer);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn report(status: Status) -> StatusReport {
        StatusReport {
            status,
            set_at_ms: None,
            until_ms: None,
        }
    }

    #[test]
    fn hidden_reports_close_the_socket_and_keep_the_session_idle() {
        for status in [Status::Invisible, Status::Offline] {
            let mut link = Link::default();
            link.status.set(report(Status::Online));
            assert!(!link.pause_if_hidden());

            link.status.set(report(status));
            assert!(link.pause_if_hidden());
            link.close();
            assert_eq!(link.status.connection(), Connection::Idle);
        }
    }

    #[test]
    fn the_socket_stays_open_while_a_status_command_awaits_confirmation() {
        let mut link = Link {
            hold_open: true,
            ..Link::default()
        };
        link.status.set(report(Status::Invisible));
        assert!(!link.pause_if_hidden());

        link.status.set(report(Status::InGame));
        link.hold_open = false;
        assert!(!link.pause_if_hidden());
        assert_eq!(link.status.connection(), Connection::Connected);
    }

    #[test]
    fn only_a_user_choice_can_set_a_visible_status_from_idle() {
        assert_eq!(
            StatusChange::Choose(ChosenStatus::Online).target(Status::Offline),
            Some(ChosenStatus::Online)
        );
        assert_eq!(StatusChange::GoInvisible.target(Status::Offline), None);
        assert_eq!(StatusChange::UpdateDuration.target(Status::Invisible), None);
        assert_eq!(
            StatusChange::UpdateDuration.target(Status::InGame),
            Some(ChosenStatus::InGame)
        );
    }
}

impl LiveHandler for Handler {
    fn on_open(&mut self) -> Option<Vec<String>> {
        let wfm = &self.app.state::<AppState>().market.client;
        if std::mem::take(&mut self.refresh_first) {
            if let Err(error) = wfm.refresh() {
                warn!(%error, "warframe.market session could not be refreshed; the connection stays closed until the next login");
                return None;
            }
        }
        let token = wfm.access_token().ok()?;
        let id = self.presence().link().next_id();
        Some(vec![socket::sign_in(&id, &token)])
    }

    fn on_text(&mut self, text: String) -> Flow {
        let message = match socket::read(&text) {
            Ok(message) => message,
            Err(rejected) => {
                warn!(route = ?rejected.route, reason = %rejected.reason, "warframe.market message rejected");
                return Flow::Continue;
            }
        };
        match message.body {
            Incoming::SignedIn => info!("signed in on the warframe.market connection"),
            Incoming::SignInFailed(code) => {
                warn!(code = ?code, "warframe.market refused the sign-in on the connection");
                self.refresh_first = true;
                return Flow::Reconnect;
            }
            Incoming::Status(report) => {
                let on_start = self
                    .app
                    .state::<AppState>()
                    .settings
                    .snapshot()
                    .wfm_invisible_on_start();
                let (go, pause, last_id) = {
                    let mut link = self.presence().link();
                    let go = link.status.reported(report, on_start) && !link.hold_open;
                    (go, link.pause_if_hidden(), link.next_id)
                };
                apply(&self.app, report, "reported");
                self.presence().changed.notify_all();
                if pause {
                    return Flow::Stop;
                }
                if go {
                    self.go_invisible_at_start(last_id);
                }
            }
            Incoming::StatusSet(report) => {
                let pause = {
                    let mut link = self.presence().link();
                    link.status.set(report);
                    link.pause_if_hidden()
                };
                apply(&self.app, report, "set");
                self.answer(message.ref_id, Ok(report));
                if pause {
                    return Flow::Stop;
                }
            }
            Incoming::StatusSetFailed(code) => {
                warn!(code = ?code, "warframe.market refused the status");
                self.answer(message.ref_id, Err(code));
            }
            Incoming::Revoked(reason) => {
                warn!(reason = ?reason, "warframe.market revoked the session on the connection");
                self.refresh_first = true;
                return Flow::Reconnect;
            }
            Incoming::Banned { message, until_ms } => {
                warn!(message = ?message, until_ms = ?until_ms, "warframe.market reports the account banned");
            }
            Incoming::BanLifted => info!("warframe.market lifted the account ban"),
            Incoming::Warned(message) => {
                warn!(message = ?message, "warframe.market warned the account");
            }
            Incoming::WarningLifted => info!("warframe.market lifted the account warning"),
            Incoming::OnlineReport { .. } => {}
            Incoming::Other(route) => debug!(route, "warframe.market message ignored"),
        }
        Flow::Continue
    }

    fn on_state(&mut self, state: &LiveState) {
        {
            let mut link = self.presence().link();
            match state {
                LiveState::Connecting => link.status.connecting(),
                LiveState::Open => {}
                LiveState::Waiting { .. } => link.lost(),
                LiveState::Closed => link.close(),
            }
        }
        self.presence().changed.notify_all();
        if *state != LiveState::Open {
            publish(&self.app);
        }
        match state {
            LiveState::Connecting => debug!("connecting to warframe.market"),
            LiveState::Open => info!("connected to warframe.market"),
            LiveState::Waiting {
                failures,
                retry_in,
                reason,
            } => info!(
                failures,
                retry_in_ms = retry_in.as_millis() as u64,
                reason,
                "warframe.market connection lost; reconnecting"
            ),
            LiveState::Closed => info!("warframe.market connection closed"),
        }
    }
}
