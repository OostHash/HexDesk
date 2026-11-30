//! WFCD warframe-items: the per-category item files.

use crate::types::WfcdItem;

pub(crate) fn strip_tags(s: &str) -> &str {
    if s.starts_with('<') {
        s.find('>').map(|i| s[i + 1..].trim()).unwrap_or(s.trim())
    } else {
        s.trim()
    }
}

pub(crate) fn wfcd_category_to_display(wfcd_cat: &str) -> &'static str {
    match wfcd_cat {
        "Misc" | "Resources" => "Resources",
        "Mods" => "Mods",
        "Relics" => "Relics",
        "Warframes" => "Warframes",
        "Primary" => "Primary",
        "Secondary" => "Secondary",
        "Melee" => "Melee",
        "Arcanes" => "Arcanes",
        "Sentinels" | "SentinelWeapons" | "Pets" => "Companions",
        "Archwing" | "Arch-Gun" | "Arch-Melee" => "Archwing",
        "Gear" | "Fish" => "Misc",
        "Sigils" => "Sigils",
        "Glyphs" => "Glyphs",
        "Skins" => "Skins",
        _ => "Misc",
    }
}

/// The few resources the app knows before any catalogue was built.
pub fn fallback_items() -> Vec<WfcdItem> {
    vec![
        (
            "/Lotus/Types/Items/MiscItems/OrokinCell",
            "Orokin Cell",
            "Resources",
        ),
        (
            "/Lotus/Types/Items/MiscItems/Neurodes",
            "Neurodes",
            "Resources",
        ),
        (
            "/Lotus/Types/Items/MiscItems/NeuralSensors",
            "Neural Sensors",
            "Resources",
        ),
        (
            "/Lotus/Types/Items/MiscItems/Morphics",
            "Morphics",
            "Resources",
        ),
        (
            "/Lotus/Types/Items/MiscItems/Tellurium",
            "Tellurium",
            "Resources",
        ),
        (
            "/Lotus/Types/Items/MiscItems/ArgonCrystal",
            "Argon Crystal",
            "Resources",
        ),
        (
            "/Lotus/Types/Items/MiscItems/ControlModule",
            "Control Module",
            "Resources",
        ),
        (
            "/Lotus/Types/Items/MiscItems/Gallium",
            "Gallium",
            "Resources",
        ),
        ("/Lotus/Types/Items/MiscItems/Oxium", "Oxium", "Resources"),
        ("/Lotus/Types/Items/MiscItems/Rubedo", "Rubedo", "Resources"),
        (
            "/Lotus/Types/Items/MiscItems/Ferrite",
            "Ferrite",
            "Resources",
        ),
        (
            "/Lotus/Types/Items/MiscItems/AlloyPlate",
            "Alloy Plate",
            "Resources",
        ),
        (
            "/Lotus/Types/Items/MiscItems/Circuits",
            "Circuits",
            "Resources",
        ),
        (
            "/Lotus/Types/Items/MiscItems/Salvage",
            "Salvage",
            "Resources",
        ),
        (
            "/Lotus/Types/Items/MiscItems/NanoSpores",
            "Nano Spores",
            "Resources",
        ),
    ]
    .into_iter()
    .map(|(u, n, c)| WfcdItem {
        unique_name: u.to_string(),
        name: n.to_string(),
        category: c.to_string(),
        item_type: String::new(),
        product_category: String::new(),
        image_name: None,
        vaulted: None,
        ducats: None,
        mastery_req: None,
        omega_attenuation: None,
        fusion_limit: None,
        max_level_cap: None,
        tradable: None,
        masterable: None,
    })
    .collect()
}
