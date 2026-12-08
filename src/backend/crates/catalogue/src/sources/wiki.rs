//! The relic reward names on the Warframe Wiki, used as a name-based whitelist
//! for the overlay catalogue so a path mismatch between the sources never
//! excludes a valid reward.

use std::collections::HashSet;

/// The MediaWiki API answer holding the `Module:Void` Lua table.
pub const VOID_MODULE_URL: &str = "https://wiki.warframe.com/api.php?                                   action=parse&page=Module:Void&prop=wikitext&format=json";
/// The MediaWiki API answer holding the rendered `Void_Relic/ByRelic` page.
pub const BY_RELIC_URL: &str = "https://wiki.warframe.com/api.php?                                action=parse&page=Void_Relic/ByRelic&prop=text&format=json";

/// The lower-cased relic reward names in the wiki's `Module:Void` and
/// `Void_Relic/ByRelic` API answers. A missing answer adds nothing.
pub fn parse_reward_names(void_module: Option<&str>, by_relic: Option<&str>) -> HashSet<String> {
    let mut names: HashSet<String> = HashSet::new();

    // ── Source A: Module:Void wikitext ────────────────────────────────────────
    // Structured Lua table with Item + Part fields per relic reward entry.
    if let Some(body) = void_module {
        let wikitext = serde_json::from_str::<serde_json::Value>(body)
            .ok()
            .and_then(|v| v["parse"]["wikitext"]["*"].as_str().map(|s| s.to_string()))
            .unwrap_or_default();

        let item_re = regex::Regex::new(r#"Item\s*=\s*"([^"]+)""#).unwrap();
        let part_re = regex::Regex::new(r#"Part\s*=\s*"([^"]+)""#).unwrap();
        let block_re = regex::Regex::new(r"\{([^}]+)\}").unwrap();
        for block in block_re.captures_iter(&wikitext) {
            let content = &block[1];
            if let (Some(im), Some(pm)) = (item_re.captures(content), part_re.captures(content)) {
                let item = im[1].trim();
                let part = pm[1].trim();
                let full = if part == "Blueprint" {
                    format!("{} Blueprint", item)
                } else {
                    format!("{} {}", item, part)
                };
                names.insert(full.to_lowercase());
            }
        }
    }

    // ── Source B: Void_Relic/ByRelic rendered HTML ────────────────────────────
    // This page lists every relic with its Common / Uncommon / Rare reward columns.
    // We extract all linked item names from the rendered HTML — these are the
    // canonical display names used on the reward selection screen.
    if let Some(html) = by_relic.and_then(|b| {
        serde_json::from_str::<serde_json::Value>(b)
            .ok()
            .and_then(|v| v["parse"]["text"]["*"].as_str().map(|s| s.to_string()))
    }) {
        // Extract text from anchor tags inside table cells.
        // Reward names appear as <a ...>Item Name</a> in the Common/Uncommon/Rare columns.
        // We capture every linked name that looks like a relic reward:
        //   • contains "Prime"
        //   • starts with "Forma"
        //   • ends with "Blueprint" or a known component suffix
        let link_re = regex::Regex::new(r#">([^<]{4,60})</a>"#).unwrap();
        for cap in link_re.captures_iter(&html) {
            let text = cap[1].trim();
            let lower = text.to_lowercase();
            let is_reward = lower.contains("prime")
                || lower.starts_with("forma")
                || lower.ends_with("blueprint")
                || lower.ends_with("neuroptics")
                || lower.ends_with("chassis")
                || lower.ends_with("systems")
                || lower.ends_with("barrel")
                || lower.ends_with("receiver")
                || lower.ends_with("stock")
                || lower.ends_with("handle")
                || lower.ends_with("blade")
                || lower.ends_with("carapace")
                || lower.ends_with("cerebrum")
                || lower.ends_with("disc")
                || lower.ends_with("pouch")
                || lower.ends_with("gauntlet")
                || lower.ends_with("wings");
            if is_reward {
                names.insert(lower);
            }
        }
    }

    names
}
