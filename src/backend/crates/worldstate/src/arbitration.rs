//! The arbitrations of browse.wf: the node of every hour, which the worldstate
//! of the game does not list.
//!
//! The source is a schedule of one line per hour, `<unix seconds>,<node id>`,
//! made in advance for years.

use serde_json::{json, Value};

use crate::check::AnswerError;
use crate::parse::ms_to_iso;
use crate::Names;

const HOUR_MS: i64 = 60 * 60 * 1000;
/// More hours than this is not the schedule; it holds a few years.
const MAX_HOURS: usize = 200_000;
const MAX_NODE: usize = 64;
/// How many arbitrations after the current one are listed.
const UPCOMING: usize = 5;
const SHAPE: &str = "a schedule of arbitrations";

/// The arbitration of every hour.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Arbitrations {
    /// When each begins, in milliseconds since the Unix epoch, rising by one
    /// hour, with its node.
    hours: Vec<(i64, String)>,
}

fn hour(line: &str) -> Option<(i64, String)> {
    let (start, node) = line.split_once(',')?;
    if start.is_empty() || !start.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let start = start.parse::<i64>().ok()?.checked_mul(1000)?;
    let is_node =
        (1..=MAX_NODE).contains(&node.len()) && node.bytes().all(|b| b.is_ascii_alphanumeric());
    is_node.then(|| (start, node.to_string()))
}

impl Arbitrations {
    /// The schedule an answer holds. Refused when a line is not an hour with
    /// its node, when the hours do not follow each other, or when it has no
    /// entry for the hour of `now_ms`.
    pub fn from_answer(answer: &[u8], now_ms: i64) -> Result<Arbitrations, AnswerError> {
        let text = std::str::from_utf8(answer).map_err(|_| AnswerError::Shape(SHAPE))?;
        let hours: Vec<(i64, String)> = text
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .map(hour)
            .collect::<Option<_>>()
            .ok_or(AnswerError::Shape(SHAPE))?;
        let follows = hours
            .windows(2)
            .all(|pair| pair[1].0 - pair[0].0 == HOUR_MS);
        if hours.is_empty() || hours.len() > MAX_HOURS || !follows {
            return Err(AnswerError::Shape(SHAPE));
        }
        let arbitrations = Arbitrations { hours };
        if !arbitrations.covers(now_ms) {
            return Err(AnswerError::Shape(
                "a schedule with the current arbitration",
            ));
        }
        Ok(arbitrations)
    }

    /// Whether the schedule has the hour of `now_ms`.
    pub fn covers(&self, now_ms: i64) -> bool {
        self.position(now_ms).is_some()
    }

    fn position(&self, now_ms: i64) -> Option<usize> {
        let index = self.hours.partition_point(|(start, _)| *start <= now_ms);
        let current = index.checked_sub(1)?;
        (now_ms < self.hours[current].0 + HOUR_MS).then_some(current)
    }

    /// The arbitration of the hour of `now_ms` with its node, mission type and
    /// faction, when it ends, and the ones after it; null when the schedule
    /// lacks the hour.
    pub fn at(&self, now_ms: i64, names: &Names) -> Value {
        let Some(current) = self.position(now_ms) else {
            return Value::Null;
        };
        let mission = |(start, id): &(i64, String)| {
            let node = names.node(id);
            json!({
                "start": ms_to_iso(*start),
                "node": names.node_name(id),
                "type": node.map(|n| n.mission_type.as_str()).filter(|t| !t.is_empty()),
                "faction": node.map(|n| n.enemy.as_str()).filter(|f| !f.is_empty()),
            })
        };
        let upcoming: Vec<Value> = self.hours[current + 1..]
            .iter()
            .take(UPCOMING)
            .map(mission)
            .collect();
        json!({
            "expiry": ms_to_iso(self.hours[current].0 + HOUR_MS),
            "current": mission(&self.hours[current]),
            "upcoming": upcoming,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOUR_S: i64 = 3600;
    const NOW: i64 = (2 * HOUR_S + 100) * 1000;

    fn read(lines: &[String]) -> Result<Arbitrations, AnswerError> {
        Arbitrations::from_answer(lines.join("\n").as_bytes(), NOW)
    }

    fn line(hour: i64, node: &str) -> String {
        format!("{},{node}", hour * HOUR_S)
    }

    #[test]
    fn a_schedule_gives_the_current_arbitration_and_the_next() {
        let lines: Vec<String> = (1..=9).map(|h| line(h, &format!("SolNode{h}"))).collect();
        let schedule = read(&lines).unwrap();
        let names = Names::new(
            &json!({}),
            &json!({ "SolNode2": { "value": "Tessera (Venus)", "enemy": "Corpus", "type": "Defense" } }),
        );
        let now = schedule.at(NOW, &names);
        assert_eq!(now["expiry"], ms_to_iso(3 * HOUR_S * 1000));
        assert_eq!(
            now["current"],
            json!({
                "start": ms_to_iso(2 * HOUR_S * 1000),
                "node": "Tessera (Venus)", "type": "Defense", "faction": "Corpus",
            })
        );
        let next: Vec<&Value> = now["upcoming"]
            .as_array()
            .unwrap()
            .iter()
            .map(|mission| &mission["node"])
            .collect();
        // Nodes the names lack show their id.
        assert_eq!(
            next,
            ["SolNode3", "SolNode4", "SolNode5", "SolNode6", "SolNode7"]
        );
        assert_eq!(schedule.at(10 * HOUR_S * 1000, &names), Value::Null);
        assert_eq!(schedule.at(0, &names), Value::Null);
    }

    #[test]
    fn a_schedule_that_is_not_complete_or_has_ended_is_refused() {
        assert!(read(&[line(1, "SolNode1"), line(2, "SolNode2"), String::new()]).is_ok());
        assert!(
            read(&[line(2, "SolNode1"), line(4, "SolNode2")]).is_err(),
            "an hour is missing"
        );
        assert!(
            read(&[line(2, "SolNode1"), line(2, "SolNode2")]).is_err(),
            "an hour twice"
        );
        assert!(read(&[line(2, "Sol Node")]).is_err());
        assert!(read(&[line(2, "SolNode1,SolNode2")]).is_err());
        assert!(read(&[line(2, "")]).is_err());
        assert!(
            read(&[line(1, "SolNode1")]).is_err(),
            "the current hour is not in it"
        );
        assert!(read(&["<html>".to_string()]).is_err());
        assert!(read(&[]).is_err());
        assert!(Arbitrations::from_answer(&[0xff, 0xfe], NOW).is_err());
    }
}
