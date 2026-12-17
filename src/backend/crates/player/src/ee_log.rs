//! EE.log lines about the player: trade dialogs and squad member names.
//!
//! The game writes a trade confirmation as one multi-line log entry and squad
//! members in `AddSquadMember:` and avatar lines. These functions only read
//! text; the application keeps the buffers and applies the results.

use std::collections::HashMap;

/// A trade confirmation dialog read from EE.log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TradeDialog {
    pub with_player: String,
    pub trade_type: String,
    pub offered_items: Vec<(String, i64)>,
    pub offered_plat: i64,
    pub received_items: Vec<(String, i64)>,
    pub received_plat: i64,
}

const MAX_TRADE_BUFFER_BYTES: usize = 256 * 1024;
const TRADE_SUCCESS_MARKER: &str = "the trade was successful";
const LOGGED_IN_MARKER: &str = "]: Logged in ";

/// The glyphs for a reached rank: of a mod and of an arcane.
const RANK_REACHED: [char; 2] = ['\u{E114}', '\u{E0AB}'];
/// The glyphs for a rank still to reach: of a mod and of an arcane.
const RANK_OPEN: [char; 2] = ['\u{E112}', '\u{E0AC}'];

/// Clean a single item line from a trade dialog: the glyphs for its rank
/// become "(R3)", as does a rank the game spells out.
fn clean_trade_item(raw: &str) -> String {
    let raw = raw.trim();
    let is_rank = |c: char| RANK_REACHED.contains(&c) || RANK_OPEN.contains(&c);
    let filled = raw.chars().filter(|c| RANK_REACHED.contains(c)).count();
    if raw.contains(is_rank) {
        let base: String = raw.chars().take_while(|&c| !is_rank(c)).collect();
        let base = base.trim();
        return if filled == 0 {
            format!("{} (R0)", base)
        } else {
            format!("{} (R{})", base, filled)
        };
    }
    if let Some(p) = raw.find(" (") {
        let inside = &raw[p + 2..];
        if let Some(r) = inside.to_lowercase().find("rank ") {
            let rank_n = inside[r + 5..].trim_end_matches(')').trim();
            return format!("{} (R{})", &raw[..p], rank_n);
        }
        return raw[..p].trim().to_string();
    }
    raw.to_string()
}

/// Parse all items from one section of a trade dialog (offered or received).
/// Handles both repeated-line stacking and "Item x N" inline quantities.
fn extract_trade_items(section: &str) -> Vec<(String, i64)> {
    let mut order: Vec<String> = Vec::new();
    let mut counts: HashMap<String, i64> = HashMap::new();
    for line in section.lines() {
        let raw = line.trim();
        if raw.is_empty() || raw.to_lowercase().contains("platinum") {
            continue;
        }
        let (raw_name, qty) = if let Some(x_pos) = raw.rfind(" x ") {
            let qty_part = raw[x_pos + 3..].trim();
            if let Ok(n) = qty_part.parse::<i64>() {
                (&raw[..x_pos], n)
            } else {
                (raw, 1i64)
            }
        } else {
            (raw, 1i64)
        };
        let name = clean_trade_item(raw_name);
        if !name.is_empty() {
            if !counts.contains_key(&name) {
                order.push(name.clone());
            }
            *counts.entry(name).or_insert(0) += qty;
        }
    }
    order
        .into_iter()
        .map(|k| {
            let q = counts[&k];
            (k, q)
        })
        .collect()
}

/// Parse the full trade confirmation dialog from EE.log. Returns None if the
/// dialog doesn't contain the expected markers.
pub fn parse_trade_dialog(raw: &str) -> Option<TradeDialog> {
    // Player names in this dialog are sometimes suffixed by a private-use-area
    // glyph (e.g. U+E000, an in-game rank/status icon) with no preceding space —
    // strip trailing PUA codepoints so `with_player` doesn't carry it along.
    let with_player = raw.find("will receive from ").and_then(|i| {
        let a = &raw[i + 18..];
        a.find(" the following").map(|j| {
            a[..j]
                .trim()
                .trim_end_matches(|c: char| ('\u{E000}'..='\u{F8FF}').contains(&c))
                .trim()
                .to_string()
        })
    })?;
    let offered_raw = raw
        .find("You are offering:")
        .and_then(|i| {
            let a = &raw[i + 17..];
            a.find("and will receive from")
                .map(|j| a[..j].trim().to_string())
        })
        .unwrap_or_default();
    let received_raw = raw
        .find("the following:")
        .and_then(|i| {
            let a = &raw[i + 14..];
            a.find(", title=").map(|j| a[..j].trim().to_string())
        })
        .unwrap_or_default();

    let parse_plat = |s: &str| -> i64 {
        s.find("Platinum x ")
            .and_then(|i| s[i + 11..].split(|c: char| !c.is_ascii_digit()).next())
            .and_then(|n| n.parse().ok())
            .unwrap_or(0)
    };

    let offered_plat = parse_plat(&offered_raw);
    let received_plat = parse_plat(&received_raw);
    let offered_items = extract_trade_items(&offered_raw);
    let received_items = extract_trade_items(&received_raw);

    if offered_items.is_empty()
        && received_items.is_empty()
        && offered_plat == 0
        && received_plat == 0
    {
        return None;
    }

    let trade_type = if offered_plat > 0 {
        "purchase"
    } else if received_plat > 0 {
        "sale"
    } else {
        "trade"
    };

    Some(TradeDialog {
        with_player,
        trade_type: trade_type.to_string(),
        offered_items,
        offered_plat,
        received_items,
        received_plat,
    })
}

/// Keep enough raw EE.log text to reconstruct a trade dialog when Windows wakes
/// the tailer while Warframe is still writing the multi-line log entry.
pub fn collect_trade_completion(
    buf: &str,
    trade_buffer: &mut String,
) -> (bool, Option<TradeDialog>) {
    trade_buffer.push_str(buf);
    if trade_buffer.len() > MAX_TRADE_BUFFER_BYTES {
        let mut start = trade_buffer.len() - MAX_TRADE_BUFFER_BYTES;
        while !trade_buffer.is_char_boundary(start) {
            start += 1;
        }
        trade_buffer.drain(..start);
    }

    let mut scan_start = trade_buffer
        .len()
        .saturating_sub(buf.len() + TRADE_SUCCESS_MARKER.len());
    while !trade_buffer.is_char_boundary(scan_start) {
        scan_start += 1;
    }
    if !trade_buffer[scan_start..]
        .to_ascii_lowercase()
        .contains(TRADE_SUCCESS_MARKER)
    {
        return (false, None);
    }

    let lower = trade_buffer.to_ascii_lowercase();
    let trade = lower
        .rfind("dialog::createokcancel")
        .and_then(|start| parse_trade_dialog(&trade_buffer[start..]));
    trade_buffer.clear();
    (true, trade)
}

/// The local player name from the last `]: Logged in NAME` line, if any.
///
/// The account-login line has exactly one token after "Logged in" and nothing
/// more. Lines like "Logged in to region server" have multiple tokens and are
/// skipped.
pub fn logged_in_name(text: &str) -> Option<String> {
    for line in text.lines().rev() {
        let Some(pos) = line.find(LOGGED_IN_MARKER) else {
            continue;
        };
        let after = line[pos + LOGGED_IN_MARKER.len()..].trim();
        let name: String = after.chars().take_while(|c| !c.is_whitespace()).collect();
        // Skip if anything follows the name — that means it's "Logged in to X",
        // not an account.
        let remainder = after[name.len()..].trim();
        if name.len() < 3 || !remainder.is_empty() {
            continue;
        }
        return Some(name);
    }
    None
}

/// Every distinct squad member name in the text, in the order the log names
/// them, from `AddSquadMember:` and avatar-change lines.
pub fn squad_names(text: &str) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for line in text.lines() {
        let name = if let Some(after) = line.find("AddSquadMember: ").map(|i| &line[i + 16..]) {
            after
                .split(',')
                .next()
                .map(str::trim)
                .filter(|name| !name.is_empty())
        } else if line.contains(" - new avatar: ") {
            line.find("]: ")
                .map(|i| &line[i + 3..])
                .and_then(|after| after.split(" - new avatar:").next())
                .map(str::trim)
                .filter(|name| name.len() >= 3 && !name.contains(' '))
        } else {
            None
        };
        if let Some(name) = name {
            if !names.iter().any(|existing| existing == name) {
                names.push(name.to_string());
            }
        }
    }
    names
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Player-redacted EE.log dialog where the local player sold four
    /// blueprints. The player name has a private-use-area glyph without a
    /// preceding space, and item lines start with a bare carriage return.
    #[test]
    fn trade_sale_for_platinum_extracts_received_plat_and_offered_items() {
        let raw = "1037.335 Script [Info]: Dialog.lua: Dialog::CreateOkCancel(description=Are you sure you want to accept this trade? You are offering:\n\rSevagoth Prime Chassis Blueprint\n\rSevagoth Prime Neuroptics Blueprint\n\rSevagoth Prime Systems Blueprint\n\rSevagoth Prime Blueprint\r\n\r\nand will receive from Winter.Mine\u{E000} the following:\n\rPlatinum x 33, title= leftItem=/Menu/Confirm_Item_Ok, rightItem=/Menu/Confirm_Item_Cancel)\n";

        let parsed = parse_trade_dialog(raw).expect("dialog should parse");
        assert_eq!(
            parsed.with_player, "Winter.Mine",
            "trailing PUA glyph should be stripped from the player name"
        );
        assert_eq!(parsed.trade_type, "sale");
        assert_eq!(
            parsed.received_plat, 33,
            "platinum received must survive the received_raw extraction"
        );
        assert_eq!(parsed.offered_plat, 0);
        assert!(parsed.received_items.is_empty());
        assert_eq!(
            parsed.offered_items,
            vec![
                ("Sevagoth Prime Chassis Blueprint".to_string(), 1),
                ("Sevagoth Prime Neuroptics Blueprint".to_string(), 1),
                ("Sevagoth Prime Systems Blueprint".to_string(), 1),
                ("Sevagoth Prime Blueprint".to_string(), 1),
            ]
        );
    }

    #[test]
    fn a_traded_mod_or_arcane_keeps_its_rank() {
        assert_eq!(
            clean_trade_item("Primed Continuity \u{E114}\u{E114}\u{E112}"),
            "Primed Continuity (R2)"
        );
        assert_eq!(
            clean_trade_item("Secondary Deadhead \u{E0AB}\u{E0AB}\u{E0AB}\u{E0AC}\u{E0AC}"),
            "Secondary Deadhead (R3)"
        );
        assert_eq!(
            clean_trade_item("Arcane Energize \u{E0AC}\u{E0AC}\u{E0AC}\u{E0AC}\u{E0AC}"),
            "Arcane Energize (R0)"
        );
    }

    /// A purchase (offering platinum, receiving an item) must also keep its
    /// received side — this was silently empty under the same bug, which meant
    /// `useOverlays.ts`'s `tradeType === "purchase"` branch had nothing to log.
    #[test]
    fn trade_purchase_extracts_received_items() {
        let raw = "Dialog::CreateOkCancel(description=Are you sure you want to accept this trade? You are offering:\r\nPlatinum x 20\r\n\r\nand will receive from Buyer123 the following:\r\nAyatan Anasa Sculpture, title= leftItem=/Menu/Confirm_Item_Ok, rightItem=/Menu/Confirm_Item_Cancel)";

        let parsed = parse_trade_dialog(raw).expect("dialog should parse");
        assert_eq!(parsed.trade_type, "purchase");
        assert_eq!(parsed.offered_plat, 20);
        assert_eq!(
            parsed.received_items,
            vec![("Ayatan Anasa Sculpture".to_string(), 1)]
        );
    }

    #[test]
    fn trade_completion_reassembles_split_log_reads() {
        let chunks = [
            "unrelated log text\nDialog::CreateOkCan",
            "cel(description=Are you sure? You are off",
            "ering:\r\nSaryn Prime Chassis Blueprint\r\n\r\nand will receive from Buyer123 the follow",
            "ing:\r\nPlatinum x 15, title= leftItem=/Menu/Confirm_Item_Ok)\nThe trade was succ",
            "essful\n",
        ];
        let mut trade_buffer = String::new();
        let mut result = None;

        for chunk in chunks {
            let (_, parsed) = collect_trade_completion(chunk, &mut trade_buffer);
            if parsed.is_some() {
                result = parsed;
            }
        }

        let parsed = result.expect("split dialog and completion should be reconstructed");
        assert_eq!(parsed.with_player, "Buyer123");
        assert_eq!(parsed.trade_type, "sale");
        assert_eq!(parsed.received_plat, 15);
        assert_eq!(
            parsed.offered_items,
            vec![("Saryn Prime Chassis Blueprint".to_string(), 1)]
        );
        assert!(trade_buffer.is_empty());
    }

    #[test]
    fn only_a_complete_account_login_names_the_player() {
        let text = "1.0 Sys [Info]: Logged in to region server\n\
                    2.0 Sys [Info]: Logged in Sikewyrm\n";
        assert_eq!(logged_in_name(text), Some("Sikewyrm".to_string()));
        assert_eq!(
            logged_in_name("1.0 Sys [Info]: Logged in to region server"),
            None
        );
    }

    #[test]
    fn squad_names_come_from_member_and_avatar_lines() {
        let text = "1.0 Net [Info]: AddSquadMember: Ash, /Lotus/...\n\
                    2.0 Sys [Info]: Winter.Mine - new avatar: /Lotus/...\n\
                    3.0 Net [Info]: AddSquadMember: Ash, /Lotus/...\n\
                    4.0 Sys [Info]: Some Long Name - new avatar: /Lotus/...\n";
        assert_eq!(squad_names(text), ["Ash", "Winter.Mine"]);
    }
}

/// One row of the trade log: one item that changed hands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TradeRow {
    /// "sold", "bought", "traded-out" or "traded-in".
    pub direction: &'static str,
    pub item_name: String,
    pub quantity: i64,
    pub platinum: i64,
}

/// The trade-log rows of a finished trade. A sale is one "sold" row per
/// item offered, a purchase one "bought" row per item received, each with
/// the platinum on the first row only, so a log sums to the platinum that
/// changed hands. A swap is a "traded-out" row per item offered and a
/// "traded-in" row per item received, without platinum.
pub fn trade_rows(trade: &TradeDialog) -> Vec<TradeRow> {
    let rows = |direction: &'static str, items: &[(String, i64)], platinum: i64| {
        items
            .iter()
            .enumerate()
            .map(|(i, (name, qty))| TradeRow {
                direction,
                item_name: name.clone(),
                quantity: *qty,
                platinum: if i == 0 { platinum } else { 0 },
            })
            .collect::<Vec<_>>()
    };
    match trade.trade_type.as_str() {
        "sale" => rows("sold", &trade.offered_items, trade.received_plat),
        "purchase" => rows("bought", &trade.received_items, trade.offered_plat),
        _ => {
            let mut out = rows("traded-out", &trade.offered_items, 0);
            out.extend(rows("traded-in", &trade.received_items, 0));
            out
        }
    }
}

#[cfg(test)]
mod trade_row_tests {
    use super::*;

    fn trade(kind: &str) -> TradeDialog {
        TradeDialog {
            with_player: "Someone".into(),
            trade_type: kind.into(),
            offered_items: vec![
                ("Ash Prime Systems".into(), 1),
                ("Ash Prime Chassis".into(), 2),
            ],
            offered_plat: 30,
            received_items: vec![("Lex Prime Barrel".into(), 1)],
            received_plat: 75,
        }
    }

    fn summary(rows: &[TradeRow]) -> Vec<(&str, &str, i64, i64)> {
        rows.iter()
            .map(|r| (r.direction, r.item_name.as_str(), r.quantity, r.platinum))
            .collect()
    }

    #[test]
    fn a_sale_puts_the_platinum_on_the_first_item() {
        assert_eq!(
            summary(&trade_rows(&trade("sale"))),
            vec![
                ("sold", "Ash Prime Systems", 1, 75),
                ("sold", "Ash Prime Chassis", 2, 0)
            ]
        );
    }

    #[test]
    fn a_purchase_lists_what_was_received() {
        assert_eq!(
            summary(&trade_rows(&trade("purchase"))),
            vec![("bought", "Lex Prime Barrel", 1, 30)]
        );
    }

    #[test]
    fn a_swap_lists_both_sides_without_platinum() {
        assert_eq!(
            summary(&trade_rows(&trade("trade"))),
            vec![
                ("traded-out", "Ash Prime Systems", 1, 0),
                ("traded-out", "Ash Prime Chassis", 2, 0),
                ("traded-in", "Lex Prime Barrel", 1, 0)
            ]
        );
    }
}
