//! The trade whispers the Trading tab lists: which trade answers which
//! whisper, and how long an answered whisper stays.

use std::collections::VecDeque;

use serde::Serialize;

use crate::sale::RevertInfo;
use crate::Whisper;

/// How many whispers the inbox keeps; the oldest goes first.
pub const INBOX_SIZE: usize = 100;

/// How long an answered whisper stays in the list, in milliseconds.
pub const ANSWERED_STAYS_MS: i64 = 5 * 60_000;

/// One whisper in the inbox.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TradeWhisper {
    /// Unique within a run of the app.
    pub id: u64,
    pub from: String,
    /// The log line as the game wrote it.
    pub message: String,
    pub item: Option<String>,
    pub price: Option<u64>,
    /// When it arrived, as the clock showed it.
    pub timestamp: String,
    /// When a finished trade answered it, in Unix milliseconds.
    pub completed_at: Option<i64>,
    /// When it leaves the inbox: [`ANSWERED_STAYS_MS`] after `completed_at`.
    pub expires_at: Option<i64>,
    /// What undoes the order change its sale made.
    pub revert_info: Option<RevertInfo>,
}

/// The trade whispers of this run, oldest first.
#[derive(Debug, Default)]
pub struct WhisperInbox {
    list: VecDeque<TradeWhisper>,
    next_id: u64,
}

impl WhisperInbox {
    /// Every whisper, oldest first.
    pub fn whispers(&self) -> Vec<TradeWhisper> {
        self.list.iter().cloned().collect()
    }

    /// Adds a whisper that arrived at `timestamp`.
    pub fn add(&mut self, whisper: Whisper, message: &str, timestamp: String) -> TradeWhisper {
        if self.list.len() == INBOX_SIZE {
            self.list.pop_front();
        }
        self.next_id += 1;
        let entry = TradeWhisper {
            id: self.next_id,
            from: whisper.from,
            message: message.trim().to_string(),
            item: whisper.item,
            price: whisper.price,
            timestamp,
            completed_at: None,
            expires_at: None,
            revert_info: None,
        };
        self.list.push_back(entry.clone());
        entry
    }

    /// A trade with `player` finished at `now_ms`: it answers their oldest
    /// open whisper, which stays [`ANSWERED_STAYS_MS`] before it leaves.
    pub fn answer(&mut self, player: &str, now_ms: i64) -> Option<TradeWhisper> {
        let whisper = self
            .list
            .iter_mut()
            .find(|w| w.completed_at.is_none() && w.from.eq_ignore_ascii_case(player))?;
        whisper.completed_at = Some(now_ms);
        whisper.expires_at = Some(now_ms + ANSWERED_STAYS_MS);
        Some(whisper.clone())
    }

    /// Gives the latest answered whisper of `player` that has none yet what
    /// undoes its sale. False when there is no such whisper.
    pub fn attach_revert(&mut self, player: &str, revert: RevertInfo) -> bool {
        let Some(whisper) = self.list.iter_mut().rev().find(|w| {
            w.completed_at.is_some()
                && w.revert_info.is_none()
                && w.from.eq_ignore_ascii_case(player)
        }) else {
            return false;
        };
        whisper.revert_info = Some(revert);
        true
    }

    /// The sale of whisper `id` was undone.
    pub fn clear_revert(&mut self, id: u64) -> bool {
        self.list
            .iter_mut()
            .find(|w| w.id == id)
            .is_some_and(|w| w.revert_info.take().is_some())
    }

    /// Removes the answered whispers whose time is up at `now_ms`.
    pub fn expire(&mut self, now_ms: i64) -> bool {
        self.retain(|w| w.expires_at.is_none_or(|at| now_ms < at))
    }

    /// Removes whisper `id`.
    pub fn dismiss(&mut self, id: u64) -> bool {
        self.retain(|w| w.id != id)
    }

    /// Removes every whisper from `player`.
    pub fn dismiss_from(&mut self, player: &str) -> bool {
        self.retain(|w| !w.from.eq_ignore_ascii_case(player))
    }

    /// Removes every whisper.
    pub fn clear(&mut self) -> bool {
        self.retain(|_| false)
    }

    fn retain(&mut self, keep: impl FnMut(&TradeWhisper) -> bool) -> bool {
        let before = self.list.len();
        self.list.retain(keep);
        self.list.len() != before
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn whisper(from: &str, item: Option<&str>) -> Whisper {
        Whisper {
            from: from.to_string(),
            item: item.map(str::to_string),
            price: None,
        }
    }

    fn revert(order_id: &str) -> RevertInfo {
        RevertInfo {
            order_id: order_id.to_string(),
            item_id: "item".to_string(),
            platinum: 10,
            original_qty: 2,
            new_qty: 1,
            visible: true,
            details: Default::default(),
        }
    }

    fn inbox(senders: &[(&str, Option<&str>)]) -> WhisperInbox {
        let mut inbox = WhisperInbox::default();
        for (from, item) in senders {
            inbox.add(whisper(from, *item), "line", "12:00:00".to_string());
        }
        inbox
    }

    #[test]
    fn a_trade_answers_the_oldest_open_whisper_of_its_player() {
        let mut inbox = inbox(&[
            ("Buyer", Some("Lex Prime Set")),
            ("Other", None),
            ("buyer", Some("Serration")),
        ]);

        let first = inbox.answer("BUYER", 1_000).unwrap();
        assert_eq!(first.item.as_deref(), Some("Lex Prime Set"));
        assert_eq!(first.expires_at, Some(1_000 + ANSWERED_STAYS_MS));
        assert_eq!(
            inbox.answer("Buyer", 2_000).unwrap().item.as_deref(),
            Some("Serration")
        );
        assert_eq!(inbox.answer("Buyer", 3_000), None);
        assert_eq!(
            inbox.whispers().len(),
            3,
            "answered whispers stay for a while"
        );
    }

    #[test]
    fn answered_whispers_leave_when_their_time_is_up() {
        let mut inbox = inbox(&[("Buyer", None), ("Other", None)]);
        inbox.answer("Buyer", 1_000);

        assert!(!inbox.expire(1_000 + ANSWERED_STAYS_MS - 1));
        assert!(inbox.expire(1_000 + ANSWERED_STAYS_MS));
        let left: Vec<String> = inbox.whispers().into_iter().map(|w| w.from).collect();
        assert_eq!(left, ["Other"], "an open whisper never expires");
    }

    #[test]
    fn the_undo_goes_on_the_latest_answered_whisper_without_one() {
        let mut inbox = inbox(&[("Buyer", None), ("Buyer", None), ("Buyer", None)]);
        inbox.answer("Buyer", 1);
        inbox.answer("Buyer", 2);

        assert!(inbox.attach_revert("buyer", revert("a")));
        assert!(inbox.attach_revert("Buyer", revert("b")));
        assert!(
            !inbox.attach_revert("Buyer", revert("c")),
            "the open whisper gets none"
        );
        let list = inbox.whispers();
        assert_eq!(list[1].revert_info.as_ref().unwrap().order_id, "a");
        assert_eq!(list[0].revert_info.as_ref().unwrap().order_id, "b");

        assert!(inbox.clear_revert(list[1].id));
        assert!(!inbox.clear_revert(list[1].id));
    }

    #[test]
    fn whispers_are_dismissed_by_id_by_player_or_all() {
        let mut inbox = inbox(&[("A", None), ("B", None), ("b", None), ("C", None)]);
        let first = inbox.whispers()[0].id;

        assert!(inbox.dismiss(first));
        assert!(inbox.dismiss_from("B"));
        assert_eq!(inbox.whispers().len(), 1);
        assert!(inbox.clear());
        assert!(!inbox.clear());
    }

    #[test]
    fn only_the_oldest_whispers_are_dropped_when_full() {
        let mut inbox = WhisperInbox::default();
        for i in 0..=INBOX_SIZE {
            inbox.add(whisper(&format!("P{i}"), None), "line", String::new());
        }
        assert_eq!(inbox.whispers().len(), INBOX_SIZE);
        assert_eq!(inbox.answer("P0", 0), None);
        assert!(inbox.answer(&format!("P{INBOX_SIZE}"), 0).is_some());
    }
}
