//! Whether the game runs, from repeated looks at the process list.

/// How many looks in a row must miss the game before it counts as stopped.
/// A single miss happens while the launcher hands over to the game, or when a
/// process snapshot races a process that starts or exits.
const MISSES_TO_STOP: u32 = 2;

/// What one look changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Change {
    /// The game process changed: `(before, now)`. Set on every change of
    /// process id, also while the game still counts as running.
    pub process: Option<(Option<u32>, Option<u32>)>,
    /// The game started (`true`) or stopped (`false`).
    pub running: Option<bool>,
}

/// Tracks whether the game runs. One hit counts as running; it takes
/// [`MISSES_TO_STOP`] misses in a row to count as stopped, unless the look
/// was forced, which counts at once.
#[derive(Debug, Default)]
pub struct GamePresence {
    running: bool,
    misses: u32,
    pid: Option<u32>,
}

impl GamePresence {
    /// Whether the game counts as running.
    pub fn running(&self) -> bool {
        self.running
    }

    /// Takes one look: the game process id found, or `None`. A forced look
    /// is one the player asked for, so a miss counts at once.
    pub fn observe(&mut self, pid: Option<u32>, forced: bool) -> Change {
        let mut change = Change::default();
        if pid != self.pid {
            change.process = Some((self.pid, pid));
            self.pid = pid;
        }
        let running = if pid.is_some() {
            self.misses = 0;
            true
        } else if forced {
            self.misses = 0;
            false
        } else {
            self.misses = self.misses.saturating_add(1);
            self.running && self.misses < MISSES_TO_STOP
        };
        if running != self.running {
            self.running = running;
            change.running = Some(running);
        }
        change
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_hit_starts_the_game() {
        let mut presence = GamePresence::default();
        let change = presence.observe(Some(7), false);
        assert_eq!(change.running, Some(true));
        assert_eq!(change.process, Some((None, Some(7))));
        assert!(presence.running());
    }

    #[test]
    fn it_takes_two_misses_in_a_row_to_stop() {
        let mut presence = GamePresence::default();
        presence.observe(Some(7), false);
        let first = presence.observe(None, false);
        assert_eq!(first.running, None);
        assert_eq!(first.process, Some((Some(7), None)));
        assert!(presence.running());
        let second = presence.observe(None, false);
        assert_eq!(second.running, Some(false));
        assert_eq!(second.process, None);
        assert!(!presence.running());
    }

    #[test]
    fn a_hit_between_misses_keeps_it_running() {
        let mut presence = GamePresence::default();
        presence.observe(Some(7), false);
        presence.observe(None, false);
        assert_eq!(presence.observe(Some(7), false).running, None);
        assert_eq!(presence.observe(None, false).running, None);
        assert!(presence.running());
    }

    #[test]
    fn a_forced_miss_stops_at_once() {
        let mut presence = GamePresence::default();
        presence.observe(Some(7), false);
        assert_eq!(presence.observe(None, true).running, Some(false));
    }

    #[test]
    fn misses_while_stopped_change_nothing() {
        let mut presence = GamePresence::default();
        assert_eq!(presence.observe(None, false), Change::default());
        assert_eq!(presence.observe(None, true), Change::default());
    }

    #[test]
    fn a_new_process_while_running_is_reported_without_a_restart() {
        let mut presence = GamePresence::default();
        presence.observe(Some(7), false);
        let change = presence.observe(Some(9), false);
        assert_eq!(change.process, Some((Some(7), Some(9))));
        assert_eq!(change.running, None);
    }
}
