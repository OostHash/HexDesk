//! Whether an answer is complete and plausible enough to publish.

use std::fmt;

use hexdesk_model::{Bounds, Implausible};
use serde_json::Value;

use crate::{is_news, is_worldstate};

/// Why an answer is refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AnswerError {
    /// It is not JSON.
    Syntax(String),
    /// It is JSON of another kind.
    Shape(&'static str),
    /// More than one record in a hundred lacks what every record has.
    Records {
        what: &'static str,
        invalid: usize,
        total: usize,
    },
    Count(Implausible),
}

impl fmt::Display for AnswerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AnswerError::Syntax(error) => write!(f, "not JSON: {error}"),
            AnswerError::Shape(expected) => write!(f, "not {expected}"),
            AnswerError::Records {
                what,
                invalid,
                total,
            } => write!(f, "{invalid} of {total} {what} are invalid"),
            AnswerError::Count(error) => error.fmt(f),
        }
    }
}

/// The lists a worldstate always has, and how many entries each may hold.
/// Syndicate missions always run; the other lists can be empty for a while.
const LISTS: &[(&str, Bounds)] = &[
    ("SyndicateMissions", Bounds::new(1, 500)),
    ("ActiveMissions", Bounds::new(0, 500)),
    ("Sorties", Bounds::new(0, 50)),
    ("Invasions", Bounds::new(0, 500)),
    ("VoidTraders", Bounds::new(0, 50)),
];

/// The Steam request asks for ten items.
const NEWS: Bounds = Bounds::new(1, 100);

/// Fails unless `raw` is a worldstate with the lists it always has.
pub fn check_worldstate(raw: &Value) -> Result<(), AnswerError> {
    if !is_worldstate(raw) || raw["Time"].as_i64().is_some_and(|time| time <= 0) {
        return Err(AnswerError::Shape("a worldstate"));
    }
    for (name, bounds) in LISTS {
        let list = raw[*name]
            .as_array()
            .filter(|list| list.iter().all(Value::is_object))
            .ok_or(AnswerError::Shape("a worldstate with its lists"))?;
        bounds.check(name, list.len()).map_err(AnswerError::Count)?;
    }
    Ok(())
}

/// Fails unless `answer` lists news with a title and a link.
pub fn check_news(answer: &Value) -> Result<(), AnswerError> {
    if !is_news(answer) {
        return Err(AnswerError::Shape("a news list"));
    }
    let items = answer["appnews"]["newsitems"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default();
    NEWS.check("news items", items.len())
        .map_err(AnswerError::Count)?;
    let valid = |item: &&Value| {
        item["title"].is_string() && item["url"].is_string() && item["date"].is_i64()
    };
    require(
        "news items",
        items.len(),
        items.iter().filter(valid).count(),
    )
}

/// The WFCD names file an answer holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NamesKind {
    Languages,
    SolNodes,
}

impl NamesKind {
    fn bounds(self) -> Bounds {
        match self {
            NamesKind::Languages => Bounds::around(6477),
            NamesKind::SolNodes => Bounds::around(452),
        }
    }
}

/// Fails unless `body` is a names file with about as many names as it has.
pub fn check_names(kind: NamesKind, body: &str) -> Result<(), AnswerError> {
    let json: Value =
        serde_json::from_str(body).map_err(|error| AnswerError::Syntax(error.to_string()))?;
    let names = json.as_object().ok_or(AnswerError::Shape("names by key"))?;
    let valid = names.values().filter(|v| v["value"].is_string()).count();
    require("names", names.len(), valid)?;
    kind.bounds()
        .check("names", valid)
        .map_err(AnswerError::Count)
}

fn require(what: &'static str, total: usize, valid: usize) -> Result<(), AnswerError> {
    let invalid = total - valid;
    if invalid * 100 > total {
        return Err(AnswerError::Records {
            what,
            invalid,
            total,
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn worldstate() -> Value {
        json!({
            "Time": 1_764_000_000,
            "SyndicateMissions": [{}],
            "ActiveMissions": [],
            "Sorties": [],
            "Invasions": [],
            "VoidTraders": [],
        })
    }

    #[test]
    fn a_worldstate_with_its_lists_is_accepted() {
        assert_eq!(check_worldstate(&worldstate()), Ok(()));
    }

    #[test]
    fn a_partial_or_wrong_worldstate_is_refused() {
        for (key, value) in [
            ("Time", json!(0)),
            ("Invasions", json!(null)),
            ("Invasions", json!({})),
            ("Invasions", json!(["x"])),
            ("SyndicateMissions", json!([])),
            ("ActiveMissions", json!(vec![json!({}); 501])),
        ] {
            let mut raw = worldstate();
            raw[key] = value;
            assert!(check_worldstate(&raw).is_err(), "{key}");
        }
        assert!(check_worldstate(&json!({ "error": "unavailable" })).is_err());
    }

    #[test]
    fn news_without_items_or_links_is_refused() {
        let answer = |items: Value| json!({ "appnews": { "newsitems": items } });
        let item = json!({ "title": "A", "url": "https://example/", "date": 1 });
        assert_eq!(check_news(&answer(json!([item]))), Ok(()));
        for items in [
            json!([]),
            json!("none"),
            json!([{ "title": "A" }]),
            json!(vec![item.clone(); 101]),
        ] {
            assert!(check_news(&answer(items)).is_err());
        }
    }

    #[test]
    fn names_that_are_partial_malformed_or_oversized_are_refused() {
        let names = |count: usize| {
            let map: serde_json::Map<String, Value> = (0..count)
                .map(|i| (format!("SolNode{i}"), json!({ "value": "Name" })))
                .collect();
            Value::from(map).to_string()
        };
        let check = |body: &str| check_names(NamesKind::SolNodes, body);
        assert_eq!(check(&names(452)), Ok(()));
        assert!(matches!(check(&names(3)), Err(AnswerError::Count(_))));
        assert!(matches!(check(&names(5000)), Err(AnswerError::Count(_))));
        assert!(matches!(check("{\"a\":"), Err(AnswerError::Syntax(_))));
        assert!(matches!(check("[]"), Err(AnswerError::Shape(_))));
        let wrong = names(452).replace("value", "text");
        assert!(matches!(check(&wrong), Err(AnswerError::Records { .. })));
    }
}
