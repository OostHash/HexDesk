//! Background refresh supervision.
//!
//! Every task runs on its own thread, so a slow or hanging source never delays
//! another. When a task is due and how it backs off after failures is decided
//! by [`hexdesk_data::Schedule`].

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use hexdesk_data::{CacheStatus, Schedule, Task};
use tauri::{AppHandle, Emitter, Manager};
use tracing::warn;

use crate::app::{clock, events, state::AppState};

/// How often a task thread checks whether it is due or forced.
const TICK: Duration = Duration::from_secs(5);

type Refresh = fn(&AppHandle, bool) -> Result<(), String>;

/// The function that refreshes `task`; `force` asks it to ignore its ETag.
fn refresh_of(task: Task) -> Refresh {
    match task {
        Task::Worldstate => crate::runtime::worldstate::refresh,
        Task::WorldstateNames => crate::runtime::worldstate::refresh_names,
        Task::BountyCycle => crate::runtime::worldstate::refresh_bounty_cycle,
        Task::Incursions => crate::runtime::worldstate::refresh_incursions,
        Task::Arbitrations => crate::runtime::worldstate::refresh_arbitrations,
        Task::News => crate::runtime::worldstate::refresh_news,
        Task::BulkPrices => crate::runtime::market::bulk::refresh,
        Task::Catalogue => crate::runtime::catalogue::refresh,
        Task::MarketItems => crate::runtime::market::items::refresh,
        Task::RivenDb => crate::runtime::rivens::refresh,
        Task::MarketTop => crate::runtime::market::top::refresh,
        Task::ImageManifest => crate::runtime::images::refresh,
    }
}

/// Raised by every manual refresh. A task thread that sees a number it has
/// not run for yet runs at once and tells its task to ignore its ETag.
static FORCE_GENERATION: AtomicU64 = AtomicU64::new(0);

/// Asks every task to refresh at its next tick, ignoring its ETag.
pub fn force_all() {
    FORCE_GENERATION.fetch_add(1, Ordering::SeqCst);
}

/// Starts one thread per task.
pub fn spawn(app: AppHandle) {
    let launch = Instant::now();
    for task in Task::ALL {
        let app = app.clone();
        let spawned = std::thread::Builder::new()
            .name(format!("refresh-{}", task.name()))
            .spawn(move || run_task(&app, task, Schedule::new(task, launch)));
        if let Err(e) = spawned {
            warn!(task = task.name(), error = %e, "refresh thread could not be started");
        }
    }
}

/// Runs `task` whenever it is due or a manual refresh asks for it, forever.
fn run_task(app: &AppHandle, task: Task, mut schedule: Schedule) {
    let state = app.state::<AppState>();
    let name = task.name();
    let refresh = refresh_of(task);
    let mut seen_generation = FORCE_GENERATION.load(Ordering::SeqCst);
    loop {
        std::thread::sleep(TICK);
        let generation = FORCE_GENERATION.load(Ordering::SeqCst);
        let force = generation != seen_generation;
        seen_generation = generation;
        if !force && !schedule.is_due(Instant::now()) {
            continue;
        }

        let before = state.cache.mark_refreshing(name);
        let _ = app.emit(events::CACHE_STATUS, state.cache.statuses());

        // A panic in the fetcher must not end this task's refreshes for the
        // rest of the session.
        let result = catch_unwind(AssertUnwindSafe(|| refresh(app, force)))
            .unwrap_or_else(|_| Err(format!("{name} refresh panicked")));

        let wait = schedule.finished(result.is_ok(), Instant::now());
        let now = clock::now_unix();
        let after = state.cache.finish(name, &result, now + wait.as_secs(), now);
        log_outcome(name, &result, before.as_ref(), &after, wait);

        let _ = app.emit(events::CACHE_STATUS, state.cache.statuses());
    }
}

/// Logs a failed refresh, and a source whose availability changed; a refresh
/// that leaves it as it was is logged at debug level only.
fn log_outcome(
    name: &str,
    result: &Result<(), String>,
    before: Option<&CacheStatus>,
    after: &CacheStatus,
    wait: Duration,
) {
    let state = format!("{:?}", after.state).to_lowercase();
    let next_in_s = wait.as_secs();
    if let Err(error) = result {
        hexdesk_diag::warn!(app, source = name, state = %state, next_in_s, error = %error, "Data source refresh failed");
    } else if before.map(|b| b.state) != Some(after.state) {
        hexdesk_diag::info!(app, source = name, state = %state, next_in_s, "Data source is {state}");
    } else {
        hexdesk_diag::debug!(app, source = name, state = %state, next_in_s, "Data source refreshed");
    }
}
