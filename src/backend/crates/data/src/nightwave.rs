//! How far the player is in the Nightwave challenges.

use std::collections::{BTreeMap, HashMap};

use hexdesk_model::NightwaveChallenge;
use serde::Serialize;

/// How far the player is in one Nightwave challenge.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct ChallengeProgress {
    pub progress: u32,
    /// How often the task has to be done; `None` when the export does not say.
    pub required: Option<u32>,
    /// Whether the progress reaches what is required.
    pub done: bool,
}

/// The progress of every known challenge the scan has progress for, by its
/// path. The scan names a challenge by the last part of its path. A challenge
/// the player has not started is left out.
pub fn challenge_progress(
    challenges: &HashMap<String, NightwaveChallenge>,
    progress: &BTreeMap<String, u32>,
) -> BTreeMap<String, ChallengeProgress> {
    challenges
        .iter()
        .filter_map(|(path, challenge)| {
            let name = path.rsplit('/').next()?;
            let done_so_far = *progress.get(name)?;
            let progress = ChallengeProgress {
                progress: done_so_far,
                required: challenge.required,
                done: challenge.required.is_some_and(|n| done_so_far >= n),
            };
            Some((path.clone(), progress))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn challenge(required: Option<u32>) -> NightwaveChallenge {
        NightwaveChallenge {
            name: String::new(),
            task: String::new(),
            standing: 1000,
            required,
        }
    }

    #[test]
    fn a_challenge_is_done_once_its_progress_reaches_what_it_requires() {
        let challenges = HashMap::from([
            ("/Daily/SeasonDailyArtist".to_string(), challenge(Some(1))),
            (
                "/Weekly/SeasonWeeklyRifleOffense".to_string(),
                challenge(Some(150)),
            ),
            (
                "/Weekly/SeasonWeeklyUnknownCount".to_string(),
                challenge(None),
            ),
            (
                "/Weekly/SeasonWeeklyNotStarted".to_string(),
                challenge(Some(3)),
            ),
        ]);
        let progress = BTreeMap::from([
            ("SeasonDailyArtist".to_string(), 1),
            ("SeasonWeeklyRifleOffense".to_string(), 116),
            ("SeasonWeeklyUnknownCount".to_string(), 9),
            ("SeasonDailyNotInTheExport".to_string(), 5),
        ]);
        let found = challenge_progress(&challenges, &progress);
        let summary: Vec<(&str, u32, bool)> = found
            .iter()
            .map(|(path, p)| (path.as_str(), p.progress, p.done))
            .collect();
        assert_eq!(
            summary,
            [
                ("/Daily/SeasonDailyArtist", 1, true),
                ("/Weekly/SeasonWeeklyRifleOffense", 116, false),
                ("/Weekly/SeasonWeeklyUnknownCount", 9, false),
            ]
        );
        assert_eq!(
            found["/Weekly/SeasonWeeklyRifleOffense"].required,
            Some(150)
        );
    }
}
