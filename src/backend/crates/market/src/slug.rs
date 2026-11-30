//! Slugs and display names.

/// A display name as a warframe.market URL slug, such as
/// "Ash Prime Neuroptics Blueprint" → "ash_prime_neuroptics_blueprint".
pub fn to_wfm_slug(name: &str) -> String {
    name.to_lowercase()
        .chars()
        .map(|c| if c == ' ' { '_' } else { c })
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_')
        .collect()
}

/// A display name without the Private Use Area glyphs Warframe uses for rank
/// pips: standard UI fonts render them as boxes.
pub fn sanitize_display_name(name: &str) -> String {
    name.chars()
        .filter(|&c| !('\u{E000}'..='\u{F8FF}').contains(&c) && !c.is_control())
        .collect::<String>()
        .trim()
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slug_lowercases_spaces_and_strips_punctuation() {
        assert_eq!(
            to_wfm_slug("Ash Prime Neuroptics Blueprint"),
            "ash_prime_neuroptics_blueprint"
        );
        // Apostrophes and other punctuation are dropped, not replaced.
        assert_eq!(to_wfm_slug("Vay Hek's Frequency"), "vay_heks_frequency");
        assert_eq!(to_wfm_slug("Já Prime"), "j_prime");
    }

    #[test]
    fn rank_glyphs_are_dropped_from_names() {
        assert_eq!(
            sanitize_display_name(" Serration\u{E000}\u{E000} "),
            "Serration"
        );
    }
}
