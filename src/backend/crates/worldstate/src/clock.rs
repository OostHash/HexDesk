//! Timers that follow the clock instead of the worldstate: the Duviri Spiral
//! and the daily and weekly resets.

const HOUR_MS: i64 = 3_600_000;
const DAY_MS: i64 = 24 * HOUR_MS;

/// The Spiral's moods in the order they follow each other.
const DUVIRI_MOODS: [&str; 5] = ["Joy", "Anger", "Envy", "Sorrow", "Fear"];

/// A Joy mood began at 2023-03-22T02:00:00Z; every mood lasts two hours.
const DUVIRI_EPOCH_MS: i64 = 1_679_450_400_000;
const DUVIRI_MOOD_MS: i64 = 2 * HOUR_MS;

/// The Duviri Spiral at one moment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DuviriCycle {
    pub mood: &'static str,
    /// The mood that comes after `mood`.
    pub next: &'static str,
    /// When `mood` ends, in Unix milliseconds.
    pub expiry_ms: i64,
}

/// The mood the Spiral has `step` moods after the epoch.
fn duviri_mood(step: i64) -> &'static str {
    DUVIRI_MOODS[step.rem_euclid(DUVIRI_MOODS.len() as i64) as usize]
}

/// The Spiral's mood at `now_ms`.
pub fn duviri_cycle(now_ms: i64) -> DuviriCycle {
    let step = (now_ms - DUVIRI_EPOCH_MS).div_euclid(DUVIRI_MOOD_MS);
    DuviriCycle {
        mood: duviri_mood(step),
        next: duviri_mood(step + 1),
        expiry_ms: DUVIRI_EPOCH_MS + (step + 1) * DUVIRI_MOOD_MS,
    }
}

/// The moods after the current one, with when each begins, until the Spiral is
/// back at the mood it has at `now_ms`.
pub fn duviri_upcoming(now_ms: i64) -> Vec<(&'static str, i64)> {
    let step = (now_ms - DUVIRI_EPOCH_MS).div_euclid(DUVIRI_MOOD_MS);
    (step + 1..step + DUVIRI_MOODS.len() as i64)
        .map(|step| (duviri_mood(step), DUVIRI_EPOCH_MS + step * DUVIRI_MOOD_MS))
        .collect()
}

/// The next daily reset after `now_ms`: 00:00 UTC.
pub fn next_daily_reset(now_ms: i64) -> i64 {
    (now_ms.div_euclid(DAY_MS) + 1) * DAY_MS
}

/// The next weekly reset after `now_ms`: Monday 00:00 UTC, a week ahead on a
/// Monday itself.
pub fn next_weekly_reset(now_ms: i64) -> i64 {
    let day = now_ms.div_euclid(DAY_MS);
    // 1970-01-01, day 0, was a Thursday: three days after a Monday.
    let since_monday = (day + 3).rem_euclid(7);
    (day + 7 - since_monday) * DAY_MS
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 2026-11-11T15:30:00Z, a Wednesday.
    const WEDNESDAY: i64 = 1_794_411_000_000;

    #[test]
    fn the_daily_reset_is_the_next_utc_midnight() {
        // 2026-11-12T00:00:00Z
        assert_eq!(next_daily_reset(WEDNESDAY), 1_794_441_600_000);
        assert_eq!(
            next_daily_reset(1_794_441_600_000),
            1_794_441_600_000 + DAY_MS
        );
    }

    #[test]
    fn the_weekly_reset_is_the_next_monday() {
        // 2026-11-16T00:00:00Z
        let monday = 1_794_787_200_000;
        assert_eq!(next_weekly_reset(WEDNESDAY), monday);
        assert_eq!(next_weekly_reset(monday - 1), monday, "Sunday 23:59:59.999");
        assert_eq!(next_weekly_reset(monday), monday + 7 * DAY_MS);
    }

    #[test]
    fn the_spiral_cycles_through_five_moods_of_two_hours() {
        let start = duviri_cycle(DUVIRI_EPOCH_MS);
        assert_eq!(
            start,
            DuviriCycle {
                mood: "Joy",
                next: "Anger",
                expiry_ms: DUVIRI_EPOCH_MS + DUVIRI_MOOD_MS,
            }
        );
        let last = duviri_cycle(DUVIRI_EPOCH_MS + 4 * DUVIRI_MOOD_MS);
        assert_eq!((last.mood, last.next), ("Fear", "Joy"));
        assert_eq!(
            duviri_cycle(DUVIRI_EPOCH_MS + 5 * DUVIRI_MOOD_MS).mood,
            "Joy"
        );
        assert_eq!(
            duviri_cycle(DUVIRI_EPOCH_MS - 1).mood,
            "Fear",
            "before the epoch"
        );
    }

    #[test]
    fn the_upcoming_moods_are_the_other_four_with_their_start() {
        let upcoming = duviri_upcoming(DUVIRI_EPOCH_MS + 1);
        let moods: Vec<_> = upcoming.iter().map(|(mood, _)| *mood).collect();
        assert_eq!(moods, ["Anger", "Envy", "Sorrow", "Fear"]);
        assert_eq!(upcoming[0].1, duviri_cycle(DUVIRI_EPOCH_MS + 1).expiry_ms);
        assert_eq!(upcoming[3].1, DUVIRI_EPOCH_MS + 4 * DUVIRI_MOOD_MS);
    }

    #[test]
    fn the_spiral_has_the_mood_the_game_shows() {
        // WFCD and browse.wf both gave Joy until 2026-12-14T22:00:00Z.
        let cycle = duviri_cycle(1_797_284_000_000);
        assert_eq!((cycle.mood, cycle.next), ("Joy", "Anger"));
        assert_eq!(cycle.expiry_ms, 1_797_285_600_000);
    }
}
