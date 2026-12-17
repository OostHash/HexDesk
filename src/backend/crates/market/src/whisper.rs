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
    let item = raw.split_once("want to buy").and_then(|(_, rest)| {
        let (item, _) = rest.split_once(" for ")?;
        Some(sanitize_item_name(item)).filter(|item| !item.is_empty())
    });
    let price: Option<u64> = raw.find(" for ").and_then(|i| {
        let rest = &raw[i + 5..];
        rest.find(" platinum")
            .and_then(|j| rest[..j].trim().parse().ok())
    });
    Whisper { from, item, price }
}

/// The item of a buy request without the colon and quotes around it and
/// without control and private-use glyphs. A rank, which the glyphs encode or
/// "(rank 5)" spells out, becomes "(R5)".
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
        .collect::<String>();
    let clean = clean
        .trim_start_matches([':', ' '])
        .trim()
        .trim_matches('"');
    let spelled = clean
        .strip_suffix(')')
        .and_then(|c| c.rsplit_once(" (rank "))
        .and_then(|(name, rank)| Some((name, rank.trim().parse::<usize>().ok()?)));
    match spelled {
        Some((name, rank)) => format!("{name} (R{rank})"),
        None if rank > 0 => format!("{clean} (R{rank})"),
        None => clean.to_string(),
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
    fn a_warframe_market_whisper_names_the_item_without_its_quotes() {
        let read = |item: &str| {
            whisper(&format!(
                "1.0 IRC [Info]: @From Buyer : Hi! I want to buy: \"{item}\" for 16 platinum. (warframe.market)"
            ))
        };
        let set = read("Ash Prime Set");
        assert_eq!(set.item.as_deref(), Some("Ash Prime Set"));
        assert_eq!(set.price, Some(16));
        assert_eq!(
            read("Arcane Energize (rank 5)").item.as_deref(),
            Some("Arcane Energize (R5)")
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
