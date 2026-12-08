//! The trade whisper inbox (`src/backend/crates/market/src/inbox.rs`), kept
//! for the whole app so every window lists the same whispers. Each change
//! publishes the whole list with `whispers-updated`.

use std::sync::Mutex;
use std::time::Duration;

use hexdesk_market::sale::RevertInfo;
use hexdesk_market::{TradeWhisper, Whisper, WhisperInbox};
use tauri::{Emitter, Manager};

use crate::app::state::AppState;
use crate::app::{clock, events};

/// The inbox behind a lock.
#[derive(Debug, Default)]
pub(crate) struct Whispers(Mutex<WhisperInbox>);

impl Whispers {
    fn with<T>(&self, change: impl FnOnce(&mut WhisperInbox) -> T) -> T {
        change(&mut self.0.lock().unwrap_or_else(|e| e.into_inner()))
    }

    /// Every whisper, oldest first.
    pub(crate) fn list(&self) -> Vec<TradeWhisper> {
        self.with(|inbox| inbox.whispers())
    }
}

/// Changes the inbox and publishes it when `change` says it changed.
pub(crate) fn update(app: &tauri::AppHandle, change: impl FnOnce(&mut WhisperInbox) -> bool) {
    let changed = app.state::<AppState>().market.whispers.with(change);
    if changed {
        publish(app);
    }
}

fn publish(app: &tauri::AppHandle) {
    let list = app.state::<AppState>().market.whispers.list();
    let _ = app.emit(events::WHISPERS_UPDATED, list);
}

/// A whisper arrived: it goes into the inbox, and `wfm-whisper` announces it.
pub(crate) fn received(app: &tauri::AppHandle, whisper: Whisper, line: &str) {
    let timestamp = jiff::ZonedDateTime::now().strftime("%H:%M:%S").to_string();
    let entry = app
        .state::<AppState>()
        .market
        .whispers
        .with(|inbox| inbox.add(whisper, line, timestamp));
    let _ = app.emit(events::WFM_WHISPER, &entry);
    publish(app);
}

/// A trade with `player` finished: it answers their oldest open whisper,
/// which leaves the inbox once its time is up.
pub(crate) fn answer(app: &tauri::AppHandle, player: &str) -> Option<TradeWhisper> {
    let answered = app
        .state::<AppState>()
        .market
        .whispers
        .with(|inbox| inbox.answer(player, clock::now_millis()))?;
    publish(app);
    if let Some(at) = answered.expires_at {
        expire_at(app.clone(), at);
    }
    Some(answered)
}

/// The sale with `player` changed a sell order: its answered whisper gets
/// what undoes the change.
pub(crate) fn attach_revert(app: &tauri::AppHandle, player: &str, revert: RevertInfo) {
    update(app, |inbox| inbox.attach_revert(player, revert));
}

/// Waits on its own thread until `at` and removes what expired by then.
fn expire_at(app: tauri::AppHandle, at: i64) {
    std::thread::spawn(move || {
        let wait = u64::try_from(at - clock::now_millis()).unwrap_or(0);
        std::thread::sleep(Duration::from_millis(wait));
        update(&app, |inbox| inbox.expire(clock::now_millis()));
    });
}
