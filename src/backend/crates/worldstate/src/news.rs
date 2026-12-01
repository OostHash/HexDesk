//! The official announcements on Steam.

/// Whether `answer` is a Steam `GetNewsForApp` answer that lists news.
pub fn is_news(answer: &serde_json::Value) -> bool {
    answer["appnews"]["newsitems"].is_array()
}

/// The news items of a Steam `GetNewsForApp` answer: official announcements
/// only, in the shape the frontend expects.
pub fn parse_news(answer: &serde_json::Value) -> Vec<serde_json::Value> {
    answer["appnews"]["newsitems"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .filter(|item| item["feed_type"].as_i64().unwrap_or(0) == 1)
        .map(|item| {
            let title = item["title"].as_str().unwrap_or("").to_string();
            let lower = title.to_lowercase();
            let ts_ms = item["date"].as_i64().unwrap_or(0) * 1000;
            serde_json::json!({
                "message":     title,
                "link":        item["url"].as_str().unwrap_or(""),
                "date":        ts_ms,
                "stream":      false,
                "primeAccess": lower.contains("prime access") || lower.contains("prime "),
                "update":      lower.contains("update") || lower.contains("patch notes"),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_an_answer_with_a_news_list_is_news() {
        assert!(is_news(&json!({ "appnews": { "newsitems": [] } })));
        assert!(!is_news(&json!({ "appnews": { "newsitems": "none" } })));
        assert!(!is_news(&json!({})));
    }
}
