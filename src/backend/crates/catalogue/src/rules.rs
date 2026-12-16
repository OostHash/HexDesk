//! Catalogue rules: display categories, name and category patches, known
//! path aliases and mastery overrides.

use hexdesk_model::{ItemId, ItemIndex};

use crate::types::WfcdItem;

/// Split a PascalCase path segment into space-separated words.
/// e.g. "GarudaSystemsBlueprint" → "Garuda Systems Blueprint"
///      "ChromaBeaconCComponent"  → "Chroma Beacon C Component"
pub fn camel_to_words(s: &str) -> String {
    let chars: Vec<char> = s.chars().collect();
    let mut out = String::with_capacity(s.len() + 8);
    for (i, &c) in chars.iter().enumerate() {
        let prev_lower = i > 0 && chars[i - 1].is_lowercase();
        let prev_up_next_lo = i > 0
            && chars[i - 1].is_uppercase()
            && i + 1 < chars.len()
            && chars[i + 1].is_lowercase();
        if c.is_uppercase() && i > 0 && (prev_lower || prev_up_next_lo) {
            out.push(' ');
        }
        out.push(c);
    }
    out
}

/// Determine the correct display category for an item, using all three WFCD fields
/// in priority order: type → productCategory → category (display) → name/path heuristics.
pub fn fix_category(
    name: &str,
    item_type: &str,
    product_category: &str,
    wfcd_cat: &str,
    path: &str,
) -> String {
    // ── Tier 0: explicit exclusions ────────────────────────────────────────────
    // Exalted Weapons are frame abilities, not player inventory items.
    if matches!(item_type, "Exalted Weapon" | "Node") {
        return "Excluded".to_string();
    }
    // Nightwave/Season challenge definitions leak from the account blob.
    // They have item_type="Rifle"/"Pistol" etc. which would wrongly place them
    // in weapon categories. Exclude them entirely — they are not inventory items.
    if path.contains("/Types/Challenges/") {
        return "Excluded".to_string();
    }

    // ── Tier 1: Mods and Arcanes ───────────────────────────────────────────────
    // Checked BEFORE the Blueprint name rule — some mods/arcanes have "Blueprint"
    // in their display name (e.g. "Balefire Surge Blueprint") and must not flip.
    if wfcd_cat == "Mods" {
        return "Mods".to_string();
    }
    if wfcd_cat == "Arcanes" {
        return "Arcanes".to_string();
    }

    // ── Tier 2: Blueprint name rule ────────────────────────────────────────────
    if name.contains("Blueprint") {
        return "Blueprints".to_string();
    }

    // ── Tier 3: type field — most reliable, covers all 17 000 items ───────────
    match item_type {
        "Warframe" => return "Warframes".to_string(),

        // Companion weapons MUST come before Primary/Secondary checks — WFCD stores
        // Sentinel weapons (Akaten, Sweeper, Verglas, etc.) with category=Primary.
        "Companion Weapon" => return "Companions".to_string(),

        "Rifle" | "Shotgun" | "Bow" | "Sniper" | "Launcher" | "Throwing" => {
            // Railjack turrets/crew weapons share weapon types with Primary weapons.
            if product_category == "CrewShipWeapons" {
                return "Railjack".to_string();
            }
            return "Primary".to_string();
        }

        "Pistol" | "Dual Pistols" => {
            // Amp Prisms (barrels) have type=Pistol but live under /OperatorAmplifiers/.
            if path.contains("/OperatorAmplifiers/") {
                return "Operator Weapons".to_string();
            }
            // Sirocco has type=Pistol but productCategory=OperatorAmps.
            if product_category == "OperatorAmps" {
                return "Operator Weapons".to_string();
            }
            if product_category != "SentinelWeapons" {
                return "Secondary".to_string();
            }
        }

        "Melee" => return "Melee".to_string(),
        "Sentinel" => return "Companions".to_string(),
        "Pets" => return "Companions".to_string(),
        "Archwing" => return "Archwing".to_string(),
        "Arch-Gun" => return "Archwing".to_string(),
        "Arch-Melee" => return "Archwing".to_string(),
        "Railjack Turret" => return "Railjack".to_string(),
        "Relic" => return "Relics".to_string(),

        // Modular weapon and companion components → Parts
        "Zaw Component" | "Kitgun Component" | "K-Drive Component" | "Amp" | "Pet Resource"
        | "Pet Parts" => return "Parts".to_string(),

        // Forma, Catalysts, Reactors, Arcane Adapters — consumable equipment items.
        // WFCD groups these under their slot category (Primary/Secondary/etc.) but
        // they are not weapons — treat them as Resources.
        "Equipment Adapter" => return "Resources".to_string(),

        // Stackable resources
        "Resource" | "Fish" | "Fish Part" | "Gem" | "Cut Gem" | "Plant" | "Alloy" | "Medallion"
        | "Ayatan Sculpture" | "Ayatan Star" | "Eidolon Shard" | "Gear" | "Key"
        | "Conservation Tag" | "Conservation Prey" | "Boosters" | "Focus Way" | "Focus Lens"
        | "Currency" | "Fish Bait" | "Specter" | "Extractor" => return "Resources".to_string(),

        // Cosmetics — Sigils and Glyphs get their own tabs
        "Sigil" => return "Sigils".to_string(),
        "Glyph" => return "Glyphs".to_string(),
        "Honoria" => return "Honoria".to_string(),

        "Skin" | "Emotes" | "Color Palette" | "Fur Color" | "Fur Pattern" | "Themes"
        | "Theme Background" | "Theme Sound" | "Ship Decoration" | "Syandana" | "Pet Collar"
        | "Captura" | "Simulacrum" | "Orbiter" | "Skins" => {
            if path.contains("/RailJack/") {
                return "Railjack".to_string();
            }
            return "Skins".to_string();
        }

        _ => {} // fall through to productCategory
    }

    // ── Tier 4: productCategory — very clean for the 1 137 items that have it ─
    match product_category {
        "Suits" | "MechSuits" => return "Warframes".to_string(),
        "LongGuns" => return "Primary".to_string(),
        "Melee" => return "Melee".to_string(),
        "SentinelWeapons" => return "Companions".to_string(),
        "OperatorAmps" => return "Operator Weapons".to_string(),
        "SpaceSuits" => return "Archwing".to_string(),
        "SpaceGuns" => return "Archwing".to_string(),
        "SpaceMelee" => return "Archwing".to_string(),
        "Sentinels" | "KubrowPets" => return "Companions".to_string(),
        "CrewShipWeapons" => return "Railjack".to_string(),
        _ => {}
    }

    // ── Tier 5: wfcd_cat display-category fallback ─────────────────────────────
    match wfcd_cat {
        "Companions" => return "Companions".to_string(),
        "Archwing" => return "Archwing".to_string(),
        "Railjack" => return "Railjack".to_string(),
        "Resources" => return "Resources".to_string(),
        // The catalogue builder sets category="Parts" for built recipe components
        // (warframe parts, weapon components). Trust that assignment here so they
        // never fall to the Miscellaneous catch-all.
        "Parts" => return "Parts".to_string(),
        "Primary" => return "Primary".to_string(),
        "Secondary" => return "Secondary".to_string(),
        "Warframes" => return "Warframes".to_string(),
        "Relics" => {
            // Guard against non-relic items WFCD mis-groups under Relics (segments, etc.)
            let n = name.to_lowercase();
            if n.ends_with("intact")
                || n.ends_with("exceptional")
                || n.ends_with("flawless")
                || n.ends_with("radiant")
            {
                return "Relics".to_string();
            }
        }
        "Sigils" => return "Sigils".to_string(),
        "Glyphs" => return "Glyphs".to_string(),
        _ => {}
    }

    // ── Tier 6: path guards for sub-components type/productCategory doesn't cover
    if path.contains("/MoaPetEngine")
        || path.contains("/MoaPetPayload")
        || path.contains("/MoaPetLeg")
        || path.contains("/ZanukaPetPartBody")
        || path.contains("/ZanukaPetPartLegs")
        || path.contains("/ZanukaPetPartTail")
        || path.contains("/CreaturePetParts/")
    {
        return "Parts".to_string();
    }

    // ── Tier 7: name-suffix fallback for direct-drop components ───────────────
    // Warframe-frame components (Chassis, Neuroptics, Systems) always carry
    // "Blueprint" in their name, caught above. These suffixes cover weapon parts
    // and companion components that drop pre-built.
    const PART_SUFFIXES: &[&str] = &[
        " receiver",
        " stock",
        " barrel",
        " blade",
        " handle",
        " guard",
        " hilt",
        " link",
        " gauntlet",
        " carapace",
        " cerebrum",
        " systems",
        " upper limb",
        " lower limb",
        " strike",
        " boot",
        " head",
        " grip",
        // Bow/thrown weapon components
        " string",
        " disc",
        " stars",
        // Modular companion (MOA) components — gyrome/loader/bracket are never the companion itself
        " gyrome",
        " loader",
        " bracket",
    ];
    let lower = name.to_lowercase();
    if PART_SUFFIXES.iter().any(|s| lower.ends_with(s)) {
        return "Parts".to_string();
    }

    // WFCD mis-tags some direct-drop components as "Blueprints" (no "Blueprint" in name).
    if wfcd_cat == "Blueprints" {
        return "Parts".to_string();
    }

    // ── Tier 8: path-prefix rules ──────────────────────────────────────────────
    // Bandaid categorization for paths WFCD doesn't cover. Items caught here still
    // land in the Unmatched Paths debug file (reason: "path_rule") so they can get
    // explicit name corrections in corrections.json in the future.
    if path.contains("/CosmeticEnhancers/Antiques/") {
        return "Arcanes".to_string();
    }
    if path.contains("/SentinelPrecepts/") {
        return "Mods".to_string();
    }
    if path.contains("/MeleeTrees/") {
        return "Mods".to_string();
    }

    // ── Catch-all ──────────────────────────────────────────────────────────────
    "Miscellaneous".to_string()
}

/// Categories whose items reach mastery rank 30 by default when WFCD sets no
/// higher cap.
const LEVELABLE: &[&str] = &[
    "Warframes",
    "Primary",
    "Secondary",
    "Melee",
    "Companions",
    "Archwing",
    "Operator Weapons",
];

/// The rank at which levelling an item is done: WFCD's cap when it sets one
/// above zero, else 30 for a levelable category, else `None`.
pub fn mastery_cap(category: &str, max_level_cap: Option<u32>) -> Option<u32> {
    match max_level_cap {
        Some(cap) if cap > 0 => Some(cap),
        _ if LEVELABLE.contains(&category) => Some(30),
        _ => None,
    }
}

/// The "X Prime" prefix (e.g. "Lex Prime") for a prime item name, or None.
pub fn prime_set_prefix(name: &str) -> Option<String> {
    let lower = name.to_lowercase();
    let pos = lower.find("prime")?;
    Some(name[..pos + 5].to_string()) // 5 = "prime".len()
}

/// Forma and Kuva drop from many relics and are crafted or farmed again and
/// again, so they are never "done"; the Relics and Foundry screens can count
/// them as done. Kuva counts only by its exact name, not Kuva weapons.
pub fn is_forma_or_kuva(name: &str) -> bool {
    name.contains("Forma") || name == "Kuva"
}

/// Riven mods: the game keeps every riven type under this path.
pub fn is_riven(unique_name: &str) -> bool {
    unique_name.contains("/Upgrades/Mods/Randomized/")
}

/// A veiled riven placeholder in the catalogue (".../Randomized/Raw...").
pub fn is_veiled_riven(unique_name: &str) -> bool {
    is_riven(unique_name) && unique_name.contains("/Randomized/Raw")
}

/// WFCD marks all Amp components as `masterable: false`, but Prisms (barrels)
/// DO grant mastery XP. Path-based overrides run first so they beat WFCD's value.
pub fn resolve_masterable(wfcd: Option<bool>, path: &str) -> Option<bool> {
    if !path.ends_with("Blueprint") {
        // Amp Prisms (barrels) grant mastery; WFCD incorrectly says false.
        if path.contains("/OperatorAmplifiers/") && path.contains("/Barrel/") {
            return Some(true);
        }
        // Operator amp weapons (Sirocco, etc.) grant mastery.
        if path.contains("/Operator/Pistols/") {
            return Some(true);
        }
    }
    wfcd
}

pub(crate) fn acquired_source_label(name: &str, path: &str) -> &'static str {
    if name.ends_with(" Prisma") || name.starts_with("Prisma ") {
        return "baro";
    }
    if name.ends_with(" Wraith") || name.ends_with(" Vandal") || name.starts_with("MK1-") {
        return "event";
    }
    if name.starts_with("Coda ") {
        return "duviri";
    }
    if path.contains("/ZawWeapon") || path.contains("Zaw/") {
        return "zaw";
    }
    if path.contains("/Amp/") {
        return "amp";
    }
    "acquired"
}

/// The WFCD items with their names and categories corrected and known alias
/// paths merged, as the rest of the app keeps them.
pub fn patch_items(items: Vec<WfcdItem>) -> Vec<WfcdItem> {
    let patched = items
        .into_iter()
        .map(|mut i| {
            i.name = patch_item_name(&i.unique_name, &i.name);
            i.category = patch_item_category(&i.name, &i.category, &i.unique_name);
            i
        })
        .collect();
    dedup_known_aliases(patched)
}

/// The name of `unique_name`, with the names WFCD gets wrong replaced: dual
/// pistol components carry their parent's name, and a few items are listed
/// under an internal name.
pub fn patch_item_name(unique_name: &str, name: &str) -> String {
    match unique_name {
        "/Lotus/Weapons/Tenno/Pistols/Magnum/Magnum" => "Magnus".into(),
        "/Lotus/Weapons/Tenno/Pistols/PrimeMagnus/PrimeMagnusWeapon" => "Magnus Prime".into(),
        "/Lotus/Weapons/Tenno/Pistol/BroncoPrime" => "Bronco Prime".into(),
        "/Lotus/Weapons/Tenno/Pistols/PrimeLex/PrimeLex" => "Lex Prime".into(),
        "/Lotus/Weapons/Tenno/Pistols/PrimeVasto/PrimeVastoPistol" => "Vasto Prime".into(),
        "/Lotus/Weapons/Tenno/Melee/Swords/KatanaAndWakizashi/Katana" => "Dragon Nikana".into(),
        "/Lotus/Types/Recipes/Weapons/WeaponParts/WarBlade" => "Broken War Blade".into(),
        "/Lotus/Types/Recipes/Weapons/WeaponParts/WarHilt" => "Broken War Hilt".into(),
        "/Lotus/Types/Recipes/Weapons/WeaponParts/ArchHeavyPistolsBarrel" => {
            "Dual Decurion Barrel".into()
        }
        "/Lotus/Types/Recipes/Weapons/WeaponParts/ArchHeavyPistolsReceiver" => {
            "Dual Decurion Receiver".into()
        }
        "/Lotus/Types/StoreItems/Boosters/AffinityBoosterStoreItem" => {
            "3 Day Affinity Booster".into()
        }
        "/Lotus/Types/StoreItems/Boosters/ModDropChanceBoosterStoreItem" => {
            "3 Day Mod Drop Chance Booster".into()
        }
        "/Lotus/Types/StoreItems/Boosters/ResourceDropChanceBoosterStoreItem" => {
            "3 Day Resource Drop Chance Booster".into()
        }
        _ => name.to_string(),
    }
}

/// The category of an item after the blueprint rule: a recipe path is a
/// blueprint or a part, and any name with "Blueprint" is a blueprint.
pub fn patch_item_category(name: &str, category: &str, unique_name: &str) -> String {
    if unique_name.contains("/Recipes/") {
        return if name.contains("Blueprint") {
            "Blueprints".to_string()
        } else {
            "Parts".to_string()
        };
    }
    if name.contains("Blueprint") {
        "Blueprints".to_string()
    } else {
        category.to_string()
    }
}

/// Alternate paths of one item, as (alias, canonical). The game lists a
/// dual-character warframe under both characters ("Orion & Sirius" and
/// "Sirius & Orion"); the catalogue keeps one. Extend this list whenever DE
/// adds another such warframe.
const KNOWN_ALIASES: &[(&str, &str)] = &[
    (
        "/Lotus/Powersuits/SiriusOrion/OrionSuit",
        "/Lotus/Powersuits/SiriusOrion/SiriusSuit",
    ),
    (
        "/Lotus/Powersuits/SiriusOrion/OrionSuitBlueprint",
        "/Lotus/Types/Recipes/WarframeRecipes/SiriusOrionBlueprint",
    ),
];

/// Drops the items whose path is a known alias of another item in the list.
pub fn dedup_known_aliases(mut items: Vec<WfcdItem>) -> Vec<WfcdItem> {
    let mut index = ItemIndex::new(
        items
            .iter()
            .map(|i| (i.unique_name.as_str(), i.name.as_str())),
    );
    for (alias, canonical) in KNOWN_ALIASES {
        index.add_alias(alias, canonical);
    }
    items.retain(|i| !index.is_alias_of_known(&ItemId::from_path(&i.unique_name)));
    items
}

#[cfg(test)]
mod tests {
    use super::is_forma_or_kuva;

    #[test]
    fn kuva_counts_only_by_its_exact_name() {
        assert!(is_forma_or_kuva("Kuva"));
        assert!(is_forma_or_kuva("2X Forma Blueprint"));
        assert!(!is_forma_or_kuva("Kuva Bramma"));
    }
}
