//! Reading a warframe.market whisper from EE.log.

/// A whisper EE.log reported.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Whisper {
    /// The player who sent it, or "Unknown".
    pub from: String,
    /// The item after "want to buy", when the whisper is a buy request.
    pub item: Option<String>,
    /// The platinum price before "platinum", when there is one.
    pub price: Option<u64>,
}

/// Read a warframe.market whisper line.
pub fn whisper(log_line: &str) -> Whisper {
    let raw = log_line;
    let from = raw
        .find("@From ")
        .map(|i| &raw[i + 6..])
        .and_then(|s| s.split(" :").next())
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|| "Unknown".to_string());
    let item = {
        let prefix = "want to buy ";
        let suffix = " for ";
        raw.find(prefix).and_then(|i| {
            let rest = &raw[i + prefix.len()..];
            rest.find(suffix).map(|j| sanitize_item_name(&rest[..j]))
        })
    };
    let price: Option<u64> = raw.find(" for ").and_then(|i| {
        let rest = &raw[i + 5..];
        rest.find(" platinum")
            .and_then(|j| rest[..j].trim().parse().ok())
    });
    Whisper { from, item, price }
}

/// Strip control and private-use glyphs from a chat item, keeping the mod rank
/// the glyphs encode.
fn sanitize_item_name(value: &str) -> String {
    let rank = value
        .chars()
        .filter(|&character| ('\u{E000}'..='\u{F8FF}').contains(&character))
        .count();
    let clean = value
        .chars()
        .filter(|&character| {
            !('\u{E000}'..='\u{F8FF}').contains(&character) && !character.is_control()
        })
        .collect::<String>()
        .trim()
        .to_string();
    if rank > 0 {
        format!("{clean} (R{rank})")
    } else {
        clean
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whisper_item_name_keeps_the_rank_encoded_by_private_glyphs() {
        assert_eq!(
            sanitize_item_name("Serration\u{E000}\u{E001}\r\n"),
            "Serration (R2)"
        );
    }

    #[test]
    fn a_buy_whisper_gives_the_sender_item_and_price() {
        let line =
            "1.0 IRC [Info]: @From Buyer.Two : Hi! I want to buy Ash Prime Set for 120 platinum";
        assert_eq!(
            whisper(line),
            Whisper {
                from: "Buyer.Two".to_string(),
                item: Some("Ash Prime Set".to_string()),
                price: Some(120),
            }
        );
    }
}
