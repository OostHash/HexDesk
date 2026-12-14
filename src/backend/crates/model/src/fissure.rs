//! Void fissure tiers.

/// The tiers of a fissure, in the game's order.
pub const FISSURE_TIERS: [&str; 6] = ["Lith", "Meso", "Neo", "Axi", "Requiem", "Omnia"];

/// Whether a relic of `relic_tier` opens in a fissure of `fissure_tier`: in one
/// of its own tier, and in an Omnia fissure when it is not a Requiem relic.
pub fn fissure_accepts(fissure_tier: &str, relic_tier: &str) -> bool {
    fissure_tier == relic_tier
        || (fissure_tier == "Omnia" && matches!(relic_tier, "Lith" | "Meso" | "Neo" | "Axi"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_omnia_fissure_takes_every_relic_but_requiem() {
        for tier in ["Lith", "Meso", "Neo", "Axi"] {
            assert!(fissure_accepts("Omnia", tier), "{tier}");
            assert!(fissure_accepts(tier, tier), "{tier}");
            assert!(!fissure_accepts("Requiem", tier), "{tier}");
        }
        assert!(!fissure_accepts("Omnia", "Requiem"));
        assert!(fissure_accepts("Requiem", "Requiem"));
        assert!(!fissure_accepts("Lith", "Axi"));
    }
}
