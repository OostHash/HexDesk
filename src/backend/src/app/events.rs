//! Centralized Tauri event name constants — every `.emit()` call site in the
//! backend should reference one of these instead of a string literal.
//! The frontend lists the same names in `src/frontend/src/api/events.ts`; keep both in sync
//! when adding, renaming, or retiring an event.
//!
//! Some constants here (RIVEN_ROLL_SAVED, RELIC_SCREEN) have no Rust-side
//! `.emit()` call — they're broadcast window-to-window entirely on the
//! frontend. They're kept here anyway so this file stays the single manifest
//! of every event name in the app, next to the frontend's `EventMap`.
#![allow(dead_code)]

pub const SETTINGS_UPDATED: &str = "settings-updated";

/// Quit chosen in the tray menu: the main window closes the app.
pub const TRAY_QUIT: &str = "tray-quit";
/// Check for updates chosen in the tray menu.
pub const TRAY_CHECK_UPDATE: &str = "tray-check-update";

pub const RELIC_TRIGGER: &str = "relic-trigger";
pub const RELIC_REWARDS: &str = "relic-rewards";
pub const RELIC_SCREEN: &str = "relic-screen";
pub const RELIC_PICK_OPEN: &str = "relic-pick-open";
pub const RELIC_PICK_CLOSE: &str = "relic-pick-close";

/// What the riven overlay shows, with its view number; null when it hides.
pub const RIVEN_VIEW: &str = "riven-view";
pub const RIVEN_ROLL_SAVED: &str = "riven-roll-saved";
pub const RIVEN_UNVEILED: &str = "riven-unveiled";

pub const INVENTORY_UPDATE: &str = "inventory-update";
pub const INVENTORY_REWARD: &str = "inventory-reward";
pub const CATALOGUE_UPDATED: &str = "catalogue-updated";
/// A new worldstate, new names for it or new news was published.
pub const WORLDSTATE_UPDATED: &str = "worldstate-updated";
/// A new Riven database was published; carries its weapon count.
pub const RIVEN_DB_UPDATED: &str = "riven-db-updated";
pub const BULK_PRICES_UPDATED: &str = "bulk-prices-updated";
pub const TRADE_COMPLETED: &str = "trade-completed";
/// The trade log changed.
pub const TRADES_UPDATED: &str = "trades-updated";

pub const BLOB_STATUS: &str = "blob-status";
/// One new log entry for the activity console (main window only).
pub const DIAG_ENTRY: &str = "diag-entry";
pub const CACHE_STATUS: &str = "cache-status";
/// The item images were removed, so they have a new address.
pub const IMAGES_CLEARED: &str = "images-cleared";
pub const STATUS_LINE: &str = "status-line";
/// A Page Up/Page Down testing prompt shown over the game.
pub const TESTING_FEEDBACK: &str = "testing-feedback";
/// A reported testing flow could not be stored (`error`).
pub const TEST_REPORT: &str = "test-report";
/// How many reported testing flows wait for an export (a number).
pub const TEST_REPORT_FLOWS: &str = "test-report-flows";
/// A short in-game confirmation of an opt-in testing answer or report
/// (`text`, `tone`: "success" or "danger"), shown in the status window.
pub const TESTING_NOTICE: &str = "testing-notice";
/// How much of the OCR models is downloaded (`received`, `total`).
pub const OCR_MODEL_PROGRESS: &str = "ocr-model-progress";
pub const PLAYER_NAME: &str = "player-name";

/// The warframe.market session changed; the payload is the player and status,
/// or null when logged out.
pub const WFM_SESSION: &str = "wfm-session";
/// A trade whisper arrived; the payload is the whisper.
pub const WFM_WHISPER: &str = "wfm-whisper";
/// The trade whisper inbox changed; the payload is every whisper.
pub const WHISPERS_UPDATED: &str = "whispers-updated";
/// Sell orders changed after a sale.
pub const WFM_LISTING_CHANGES: &str = "wfm-listing-changes";
/// Sell orders could not be updated after a sale; the payload says why.
pub const WFM_LISTING_FAILED: &str = "wfm-listing-failed";
pub const WFM_PRICE_UPDATE: &str = "wfm-price-update";
/// A queued price lookup failed; carries its slug (`url_name`).
pub const WFM_PRICE_SKIPPED: &str = "wfm-price-skipped";
pub const WFM_TOP_PROGRESS: &str = "wfm-top-progress";
pub const WFM_TOP_UPDATED: &str = "wfm-top-updated";
