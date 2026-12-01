//! Background refresh.
//!
//! Every task in a fixed table runs on its own thread with its own interval,
//! so a slow or hanging source never delays another. A task that fails climbs
//! a backoff ladder instead of retrying on its normal schedule. An outage then
//! costs a handful of requests rather than one per interval. A success drops
//! the task back to the ladder's foot.

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use hexdesk_data::CacheStatus;
use tauri::{AppHandle, Emitter, Manager};
use tracing::warn;

use crate::app::{clock, events, state::AppState};

/// Seconds to wait after the 1st, 2nd, 3rd and any later consecutive failure.
const BACKOFF: [u64; 4] = [5, 30, 120, 300];

const TICK: Duration = Duration::from_secs(5);

/// How long to wait after `failures` consecutive failures, the last rung
/// repeating for as long as the outage lasts.
fn backoff_delay(failures: usize) -> Duration {
    Duration::from_secs(BACKOFF[failures.min(BACKOFF.len() - 1)])
}

struct Task {
    name: &'static str,
    interval: Duration,
    /// `false` = the first run is one full `interval` after launch instead of at
    /// the launch tick. The catalogue is the only such task: the frontend probes
    /// all 25 sources itself at mount, and a second pass seconds later would
    /// only walk them again.
    due_at_launch: bool,
    run: fn(&AppHandle, bool) -> Result<(), String>,
}

/// When `task` first becomes due, measured from launch.
fn first_due(task: &Task, now: Instant) -> Instant {
    if task.due_at_launch {
        now
    } else {
        now + task.interval
    }
}

const TASKS: &[Task] = &[
    // Just under the 60s frontend poll, so a window's own tick is served from
    // the cache this fills rather than from the network.
    Task {
        name: "worldstate",
        interval: Duration::from_secs(55),
        due_at_launch: true,
        run: crate::runtime::worldstate::refresh_worldstate,
    },
    Task {
        name: "worldstate-names",
        interval: Duration::from_secs(24 * 3600),
        due_at_launch: true,
        run: crate::runtime::worldstate::refresh_worldstate_names,
    },
    Task {
        name: "news",
        interval: Duration::from_secs(30 * 60),
        due_at_launch: true,
        run: crate::runtime::worldstate::refresh_news,
    },
    Task {
        name: "bulk-prices",
        interval: Duration::from_secs(3600),
        due_at_launch: true,
        run: crate::runtime::market::refresh_bulk_prices,
    },
    Task {
        name: "catalogue",
        interval: Duration::from_secs(24 * 3600),
        due_at_launch: false,
        run: crate::runtime::catalogue::refresh_catalogue,
    },
    Task {
        name: "market-items",
        interval: Duration::from_secs(24 * 3600),
        due_at_launch: true,
        run: crate::runtime::market::refresh_market_items,
    },
    Task {
        name: "riven-db",
        interval: Duration::from_secs(24 * 3600),
        due_at_launch: true,
        run: crate::runtime::rivens::refresh_riven_db_task,
    },
    Task {
        name: "wfm-top",
        interval: Duration::from_secs(3 * 3600),
        due_at_launch: true,
        run: crate::runtime::market::refresh_wfm_top,
    },
];

/// Raised by every manual refresh. A task thread that sees a number it has
/// not run for yet runs at once and tells its task to ignore its ETag.
static FORCE_GENERATION: AtomicU64 = AtomicU64::new(0);

pub fn force_all() {
    FORCE_GENERATION.fetch_add(1, Ordering::SeqCst);
}

/// Starts one thread per task.
pub fn spawn(app: AppHandle) {
    let launch = Instant::now();
    for task in TASKS {
        let app = app.clone();
        let spawned = std::thread::Builder::new()
            .name(format!("refresh-{}", task.name))
            .spawn(move || run_task(&app, task, first_due(task, launch)));
        if let Err(e) = spawned {
            warn!(task = task.name, error = %e, "refresh thread could not be started");
        }
    }
}

/// Runs `task` whenever it is due or a manual refresh asks for it, forever.
fn run_task(app: &AppHandle, task: &'static Task, mut due: Instant) {
    let state = app.state::<AppState>();
    let mut failures = 0usize;
    let mut seen_generation = FORCE_GENERATION.load(Ordering::SeqCst);
    loop {
        std::thread::sleep(TICK);
        let generation = FORCE_GENERATION.load(Ordering::SeqCst);
        let force = generation != seen_generation;
        seen_generation = generation;
        if !force && Instant::now() < due {
            continue;
        }

        let before = state.cache.mark_refreshing(task.name);
        let _ = app.emit(events::CACHE_STATUS, state.cache.statuses());

        // A panic in the fetcher must not end this task's refreshes for the
        // rest of the session.
        let result = catch_unwind(AssertUnwindSafe(|| (task.run)(app, force)))
            .unwrap_or_else(|_| Err(format!("{} refresh panicked", task.name)));

        let wait = match &result {
            Ok(()) => {
                failures = 0;
                task.interval
            }
            Err(_) => {
                let wait = backoff_delay(failures);
                failures = failures.saturating_add(1);
                wait
            }
        };
        due = Instant::now() + wait;
        let now = clock::now_unix();
        let after = state
            .cache
            .finish(task.name, &result, now + wait.as_secs(), now);
        log_outcome(task.name, &result, before.as_ref(), &after, wait);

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ladder_climbs_once_and_then_holds() {
        assert_eq!(backoff_delay(0), Duration::from_secs(5));
        assert_eq!(backoff_delay(3), Duration::from_secs(300));
        assert_eq!(backoff_delay(99), Duration::from_secs(300));
    }
}
