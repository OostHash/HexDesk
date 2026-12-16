//! When each data source is refreshed, time passed in.
//!
//! Every [`Task`] has its own interval. A task that fails climbs a backoff
//! ladder instead of retrying on its normal schedule, so an outage costs a
//! handful of requests rather than one per interval. A success drops the task
//! back to the ladder's foot.

use std::time::{Duration, Instant};

/// Seconds to wait after the 1st, 2nd, 3rd and any later consecutive failure.
const BACKOFF: [u64; 4] = [5, 30, 120, 300];

const HOUR: u64 = 3600;
const DAY: u64 = 24 * HOUR;

/// A data source that is refreshed in the background.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Task {
    Worldstate,
    WorldstateNames,
    BountyCycle,
    Incursions,
    Arbitrations,
    News,
    BulkPrices,
    Catalogue,
    MarketItems,
    RivenDb,
    MarketTop,
    ImageManifest,
}

impl Task {
    /// Every task, in the order they start.
    pub const ALL: [Task; 12] = [
        Task::Worldstate,
        Task::WorldstateNames,
        Task::BountyCycle,
        Task::Incursions,
        Task::Arbitrations,
        Task::News,
        Task::BulkPrices,
        Task::Catalogue,
        Task::MarketItems,
        Task::RivenDb,
        Task::MarketTop,
        Task::ImageManifest,
    ];

    /// The name the task's [`crate::CacheStatus`] is kept under, which the
    /// frontend reads.
    pub const fn name(self) -> &'static str {
        match self {
            Task::Worldstate => "worldstate",
            Task::WorldstateNames => "worldstate-names",
            Task::BountyCycle => "bounty-cycle",
            Task::Incursions => "incursions",
            Task::Arbitrations => "arbitrations",
            Task::News => "news",
            Task::BulkPrices => "bulk-prices",
            Task::Catalogue => "catalogue",
            Task::MarketItems => "market-items",
            Task::RivenDb => "riven-db",
            Task::MarketTop => "wfm-top",
            Task::ImageManifest => "image-manifest",
        }
    }

    /// How long after a successful refresh the next one is due.
    pub const fn interval(self) -> Duration {
        Duration::from_secs(match self {
            // Just under the 60s frontend poll, so a window's own tick is
            // served from the cache this fills rather than from the network.
            Task::Worldstate => 55,
            // Only looks whether the cycle has ended; a request is made once
            // per cycle of 150 minutes.
            Task::BountyCycle => 60,
            // Only looks whether the stored schedule has today; it holds years.
            Task::Incursions => HOUR,
            // Only looks whether the stored schedule is a day old or lacks the
            // current hour.
            Task::Arbitrations => HOUR,
            Task::News => 30 * 60,
            Task::BulkPrices => HOUR,
            Task::MarketTop => 3 * HOUR,
            Task::WorldstateNames
            | Task::Catalogue
            | Task::MarketItems
            | Task::RivenDb
            | Task::ImageManifest => DAY,
        })
    }

    /// Whether the first refresh runs at launch rather than one full interval
    /// later. The catalogue waits: the frontend probes all its sources itself
    /// at mount, and a second pass seconds later would only walk them again.
    const fn due_at_launch(self) -> bool {
        !matches!(self, Task::Catalogue)
    }
}

/// When one task is next due, and how many times in a row it has failed.
#[derive(Debug, Clone)]
pub struct Schedule {
    task: Task,
    due: Instant,
    failures: usize,
}

impl Schedule {
    /// The schedule of `task` for an app launched at `launch`.
    pub fn new(task: Task, launch: Instant) -> Schedule {
        let due = if task.due_at_launch() {
            launch
        } else {
            launch + task.interval()
        };
        Schedule {
            task,
            due,
            failures: 0,
        }
    }

    /// Whether the task should run at `now`.
    pub fn is_due(&self, now: Instant) -> bool {
        now >= self.due
    }

    /// Records a refresh that finished at `now`. Returns how long until the
    /// next one: the interval after a success, the next backoff rung after a
    /// failure.
    pub fn finished(&mut self, succeeded: bool, now: Instant) -> Duration {
        let wait = if succeeded {
            self.failures = 0;
            self.task.interval()
        } else {
            let wait = backoff_delay(self.failures);
            self.failures = self.failures.saturating_add(1);
            wait
        };
        self.due = now + wait;
        wait
    }
}

/// How long to wait after `failures` consecutive failures, the last rung
/// repeating for as long as the outage lasts.
fn backoff_delay(failures: usize) -> Duration {
    Duration::from_secs(BACKOFF[failures.min(BACKOFF.len() - 1)])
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

    #[test]
    fn only_the_catalogue_waits_one_interval_after_launch() {
        let launch = Instant::now();
        for task in Task::ALL {
            let schedule = Schedule::new(task, launch);
            assert_eq!(schedule.is_due(launch), task != Task::Catalogue, "{task:?}");
        }
        let catalogue = Schedule::new(Task::Catalogue, launch);
        assert!(catalogue.is_due(launch + Task::Catalogue.interval()));
    }

    #[test]
    fn failures_back_off_and_a_success_resets_the_ladder() {
        let launch = Instant::now();
        let mut schedule = Schedule::new(Task::News, launch);

        assert_eq!(schedule.finished(false, launch), Duration::from_secs(5));
        assert_eq!(schedule.finished(false, launch), Duration::from_secs(30));
        assert!(!schedule.is_due(launch + Duration::from_secs(29)));
        assert!(schedule.is_due(launch + Duration::from_secs(30)));

        assert_eq!(schedule.finished(true, launch), Task::News.interval());
        assert_eq!(schedule.finished(false, launch), Duration::from_secs(5));
    }

    #[test]
    fn task_names_are_unique() {
        let mut names: Vec<_> = Task::ALL.iter().map(|t| t.name()).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), Task::ALL.len());
    }
}
