//! Watches whether the game runs, for the memory scanner and the overlay
//! windows. Runs whether or not the memory scanner is on, since the overlays
//! work from EE.log alone.

use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use hexdesk_diag::info;
use hexdesk_platform::game_presence::GamePresence;
use tauri::Manager;

use crate::app::state::AppState;
use crate::memory_scanner;

/// Time between looks at the process list; a process snapshot is not free.
const LOOK_EVERY: Duration = Duration::from_secs(5);

/// How often the thread checks for a look the player asked for (`poke_scan`).
const FORCE_POLL: Duration = Duration::from_millis(250);

/// Starts the watch thread. Called once at startup.
pub(crate) fn spawn(app: tauri::AppHandle) {
    std::thread::spawn(move || {
        let state = app.state::<AppState>();
        let mut presence = GamePresence::default();
        let mut last_look: Option<Instant> = None;
        loop {
            let forced = state.force_pid_check.swap(false, Ordering::SeqCst);
            if forced || last_look.is_none_or(|at| at.elapsed() >= LOOK_EVERY) {
                last_look = Some(Instant::now());
                let change = presence.observe(memory_scanner::find_warframe_pid_pub(), forced);
                match change.process {
                    Some((before, Some(pid))) => {
                        info!(
                            scanner,
                            pid,
                            previous_pid = ?before,
                            hexdesk_elevated = memory_scanner::elevated_text(),
                            "Warframe process found"
                        );
                        memory_scanner::reset_last_blob_region();
                    }
                    Some((before, None)) => {
                        info!(scanner, previous_pid = ?before, "Warframe process no longer running");
                    }
                    None => {}
                }
                if let Some(running) = change.running {
                    state.game_running.store(running, Ordering::SeqCst);
                    crate::windows::overlays::game_running(&app, running);
                }
            }
            std::thread::sleep(FORCE_POLL);
        }
    });
}
