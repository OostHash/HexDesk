//! The Steel Path Incursions of browse.wf: the six missions of each day, which
//! the worldstate of the game does not list.
//!
//! The source is a schedule of one line per day at 00:00 UTC,
//! `<unix seconds>;<node id>,<node id>,…`, made in advance for years.

use serde_json::{json, Value};

use crate::check::AnswerError;
use crate::parse::ms_to_iso;
use crate::Names;

const DAY_MS: i64 = 24 * 60 * 60 * 1000;
/// More days than this is not the schedule; it holds a few years.
const MAX_DAYS: usize = 10_000;
/// More missions on one day than this is not an incursion list.
const MAX_NODES: usize = 10;
const MAX_NODE: usize = 64;
const SHAPE: &str = "a schedule of Steel Path Incursions";

/// The incursions per day.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Incursions {
    /// When each day begins, in milliseconds since the Unix epoch, rising by
    /// one day, with the nodes of that day.
    days: Vec<(i64, Vec<String>)>,
}

fn is_node(text: &str) -> bool {
    (1..=MAX_NODE).contains(&text.len()) && text.bytes().all(|b| b.is_ascii_alphanumeric())
}

fn day(line: &str) -> Option<(i64, Vec<String>)> {
    let (start, nodes) = line.split_once(';')?;
    if start.is_empty() || !start.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let start = start.parse::<i64>().ok()?.checked_mul(1000)?;
    let nodes: Vec<String> = nodes.split(',').map(str::to_string).collect();
    let valid = (1..=MAX_NODES).contains(&nodes.len()) && nodes.iter().all(|n| is_node(n));
    valid.then_some((start, nodes))
}

impl Incursions {
    /// The schedule an answer holds. Refused when a line is not a day with its
    /// nodes, when the days do not follow each other, or when it has no entry
    /// for the day of `now_ms`.
    pub fn from_answer(answer: &[u8], now_ms: i64) -> Result<Incursions, AnswerError> {
        let text = std::str::from_utf8(answer).map_err(|_| AnswerError::Shape(SHAPE))?;
        let days: Vec<(i64, Vec<String>)> = text
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .map(day)
            .collect::<Option<_>>()
            .ok_or(AnswerError::Shape(SHAPE))?;
        let follows = days.windows(2).all(|pair| pair[1].0 - pair[0].0 == DAY_MS);
        if days.is_empty() || days.len() > MAX_DAYS || !follows {
            return Err(AnswerError::Shape(SHAPE));
        }
        let incursions = Incursions { days };
        if !incursions.covers(now_ms) {
            return Err(AnswerError::Shape(
                "a schedule with today's Steel Path Incursions",
            ));
        }
        Ok(incursions)
    }

    /// Whether the schedule has the day of `now_ms`.
    pub fn covers(&self, now_ms: i64) -> bool {
        self.today(now_ms).is_some()
    }

    fn today(&self, now_ms: i64) -> Option<&(i64, Vec<String>)> {
        self.days
            .iter()
            .find(|(start, _)| (*start..start + DAY_MS).contains(&now_ms))
    }

    /// The missions of the day of `now_ms` with their node, mission type and
    /// faction, and when the day ends; null when the schedule lacks the day.
    pub fn of_today(&self, now_ms: i64, names: &Names) -> Value {
        let Some((start, nodes)) = self.today(now_ms) else {
            return Value::Null;
        };
        let missions: Vec<Value> = nodes
            .iter()
            .map(|id| {
                let node = names.node(id);
                json!({
                    "node": names.node_name(id),
                    "type": node.map(|n| n.mission_type.as_str()).filter(|t| !t.is_empty()),
                    "faction": node.map(|n| n.enemy.as_str()).filter(|f| !f.is_empty()),
                })
            })
            .collect();
        json!({ "expiry": ms_to_iso(start + DAY_MS), "missions": missions })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DAY_S: i64 = 86_400;

    fn schedule(lines: &[String]) -> Vec<u8> {
        lines.join("\n").into_bytes()
    }

    fn line(day: i64, nodes: &str) -> String {
        format!("{};{nodes}", day * DAY_S)
    }

    #[test]
    fn a_schedule_gives_the_missions_of_today() {
        let body = schedule(&[
            line(1, "SolNode1"),
            line(2, "SolNode39,ClanNode23"),
            line(3, "SolNode2"),
        ]);
        let now = (2 * DAY_S + 100) * 1000;
        let incursions = Incursions::from_answer(&body, now).unwrap();
        let names = Names::new(
            &json!({}),
            &json!({ "SolNode39": { "value": "Everest (Earth)", "enemy": "Grineer", "type": "Excavation" } }),
        );
        assert_eq!(
            incursions.of_today(now, &names),
            json!({
                "expiry": ms_to_iso(3 * DAY_S * 1000),
                "missions": [
                    { "node": "Everest (Earth)", "type": "Excavation", "faction": "Grineer" },
                    { "node": "ClanNode23", "type": null, "faction": null },
                ],
            })
        );
        assert_eq!(incursions.of_today(10 * DAY_S * 1000, &names), Value::Null);
    }

    #[test]
    fn a_schedule_that_is_not_complete_or_has_ended_is_refused() {
        let now = (2 * DAY_S + 100) * 1000;
        let refused = |lines: &[String]| Incursions::from_answer(&schedule(lines), now).is_err();
        assert!(
            refused(&[line(1, "SolNode1"), line(3, "SolNode2")]),
            "a day is missing"
        );
        assert!(refused(&[line(2, "SolNode1"), "garbage".to_string()]));
        assert!(refused(&[line(2, "Sol Node 1")]));
        assert!(refused(&[line(2, "")]));
        assert!(refused(&[line(2, &["SolNode1"; 11].join(","))]));
        assert!(refused(&[format!("-{};SolNode1", 2 * DAY_S)]));
        assert!(refused(&[line(1, "SolNode1")]), "today is not in it");
        assert!(refused(&[]));
        assert!(Incursions::from_answer(&[0xff, 0xfe], now).is_err());
        assert!(
            !refused(&[line(2, "SolNode1"), String::new()]),
            "a last empty line is fine"
        );
    }
}
