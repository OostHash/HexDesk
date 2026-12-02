//! Supervises game presence for the inventory scan and overlay windows.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use hexdesk_diag::info;
use hexdesk_platform::game_presence::GamePresence;
use hexdesk_platform::{Platform, ProcessAccess};
use tauri::Manager;

use crate::app::state::AppState;

/// Time between process snapshots.
const LOOK_EVERY: Duration = Duration::from_secs(5);

/// How often the thread checks whether the player requested an immediate look.
const FORCE_POLL: Duration = Duration::from_millis(250);

/// Whether the game runs, shared with the scan worker and the overlay windows.
#[derive(Default)]
pub(crate) struct Presence {
    pub running: Arc<AtomicBool>,
    /// Wakes the supervisor before its scheduled look.
    pub look_now: Arc<AtomicBool>,
}

/// Whether HexDesk runs elevated, as `true`, `false` or `unknown`, for the
/// log: reading the game's memory can need the same rights as the game.
pub(crate) fn elevated_text() -> &'static str {
    match Platform::is_elevated() {
        Some(true) => "true",
        Some(false) => "false",
        None => "unknown",
    }
}

/// Starts the game-presence supervisor once at application startup.
pub(crate) fn spawn(app: tauri::AppHandle) {
    std::thread::spawn(move || {
        let state = app.state::<AppState>();
        let mut presence = GamePresence::default();
        let mut last_look: Option<Instant> = None;
        loop {
            let forced = state.game.look_now.swap(false, Ordering::SeqCst);
            if forced || last_look.is_none_or(|at| at.elapsed() >= LOOK_EVERY) {
                last_look = Some(Instant::now());
                let change = presence.observe(Platform::find_warframe_pid(), forced);
                match change.process {
                    Some((before, Some(pid))) => {
                        info!(
                            scanner,
                            pid,
                            previous_pid = ?before,
                            hexdesk_elevated = elevated_text(),
                            "Warframe process found"
                        );
                        super::scan::memory::reset_last_blob_region();
                    }
                    Some((before, None)) => {
                        info!(scanner, previous_pid = ?before, "Warframe process no longer running");
                    }
                    None => {}
                }
                if let Some(running) = change.running {
                    state.game.running.store(running, Ordering::SeqCst);
                    crate::windows::overlays::game_running(&app, running);
                }
            }
            std::thread::sleep(FORCE_POLL);
        }
    });
}
