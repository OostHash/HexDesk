//! Details of weapons, warframes and companions, read from WFCD's category
//! files (`Primary.json`, `Warframes.json`, `Pets.json`, ...).
//!
//! Field names follow warframe-items
//! (<https://github.com/WFCD/warframe-items/blob/master/index.d.ts>). Every
//! field is optional: an item shows what WFCD knows about it.

use serde::{Deserialize, Serialize};

use crate::text;

/// What crafting an item takes, from its blueprint.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Crafting {
    /// Parts and resources, in WFCD's order.
    pub components: Vec<Component>,
    /// Credits.
    pub build_price: Option<u64>,
    /// Seconds.
    pub build_time: Option<u64>,
    /// How many one build makes; `None` for one.
    pub build_quantity: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Component {
    /// The part or resource; the frontend names it from the catalogue.
    pub unique_name: String,
    pub count: u32,
}

/// Damage of one type in a weapon's base damage.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DamageShare {
    /// "Impact", "Heat", ...
    pub damage_type: String,
    pub amount: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct WeaponDetails {
    pub unique_name: String,
    pub name: String,
    /// "Rifle", "Shotgun", "Melee", "Arch-Gun", ...
    pub type_name: String,
    pub description: Option<String>,
    pub mastery_req: Option<u32>,
    pub polarities: Vec<String>,
    pub exilus_polarity: Option<String>,
    /// True for melee weapons: `fire_rate` is then the attack speed.
    pub melee: bool,
    /// Fraction, 0.3 is 30 %.
    pub critical_chance: Option<f64>,
    pub critical_multiplier: Option<f64>,
    /// Status chance as a fraction.
    pub status_chance: Option<f64>,
    pub fire_rate: Option<f64>,
    pub magazine_size: Option<u32>,
    /// Seconds.
    pub reload_time: Option<f64>,
    pub multishot: Option<f64>,
    pub trigger: Option<String>,
    pub total_damage: Option<f64>,
    /// Base damage per type, physical first; types without damage left out.
    pub damage: Vec<DamageShare>,
    /// Riven disposition, 1 to 5.
    pub disposition: Option<u32>,
    pub tradable: bool,
    pub crafting: Option<Crafting>,
    pub wiki_url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Ability {
    pub name: String,
    pub description: Option<String>,
}

/// A warframe, a necramech or an archwing.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FrameDetails {
    pub unique_name: String,
    pub name: String,
    /// "Warframe", "Necramech" or "Archwing".
    pub type_name: String,
    pub description: Option<String>,
    /// The passive, when WFCD has its full text. Many passives hold
    /// placeholders such as `|DAMAGE|` instead of values; those are left out.
    pub passive: Option<String>,
    pub mastery_req: Option<u32>,
    pub health: Option<u32>,
    pub shield: Option<u32>,
    pub armor: Option<u32>,
    pub energy: Option<u32>,
    pub sprint_speed: Option<f64>,
    /// Aura slot polarities; most frames have one, a few more.
    pub aura: Vec<String>,
    pub polarities: Vec<String>,
    pub abilities: Vec<Ability>,
    pub tradable: bool,
    pub crafting: Option<Crafting>,
    pub wiki_url: Option<String>,
}

/// A kubrow, kavat, other pet or a sentinel.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CompanionDetails {
    pub unique_name: String,
    pub name: String,
    /// "Sentinel", "Pets", ...
    pub type_name: String,
    pub description: Option<String>,
    pub mastery_req: Option<u32>,
    pub health: Option<u32>,
    pub shield: Option<u32>,
    pub armor: Option<u32>,
    pub energy: Option<u32>,
    pub polarities: Vec<String>,
    pub tradable: bool,
    pub crafting: Option<Crafting>,
    pub wiki_url: Option<String>,
}

/// Which details a WFCD category file holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GearKind {
    Weapon,
    Frame,
    Companion,
}

impl GearKind {
    /// The kind of a WFCD category file; `None` for files without these details.
    pub fn of_category(category: &str) -> Option<GearKind> {
        match category {
            "Primary" | "Secondary" | "Melee" | "Arch-Gun" | "Arch-Melee" | "SentinelWeapons" => {
                Some(GearKind::Weapon)
            }
            "Warframes" | "Archwing" => Some(GearKind::Frame),
            "Pets" | "Sentinels" => Some(GearKind::Companion),
            _ => None,
        }
    }
}

/// Base damage types in the order the game lists them, by WFCD's key.
const DAMAGE_KEYS: [(&str, &str); 15] = [
    ("impact", "Impact"),
    ("puncture", "Puncture"),
    ("slash", "Slash"),
    ("heat", "Heat"),
    ("cold", "Cold"),
    ("electricity", "Electricity"),
    ("toxin", "Toxin"),
    ("blast", "Blast"),
    ("corrosive", "Corrosive"),
    ("gas", "Gas"),
    ("magnetic", "Magnetic"),
    ("radiation", "Radiation"),
    ("viral", "Viral"),
    ("void", "Void"),
    ("tau", "Tau"),
];

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RawGear {
    pub(crate) unique_name: String,
    name: String,
    #[serde(rename = "type", default)]
    type_name: String,
    product_category: Option<String>,
    description: Option<String>,
    passive_description: Option<String>,
    mastery_req: Option<u32>,
    #[serde(default)]
    polarities: Vec<String>,
    exilus_polarity: Option<String>,
    #[serde(default, deserialize_with = "one_or_many")]
    aura: Vec<String>,
    critical_chance: Option<f64>,
    critical_multiplier: Option<f64>,
    proc_chance: Option<f64>,
    fire_rate: Option<f64>,
    magazine_size: Option<u32>,
    reload_time: Option<f64>,
    multishot: Option<f64>,
    trigger: Option<String>,
    total_damage: Option<f64>,
    damage: Option<serde_json::Map<String, serde_json::Value>>,
    disposition: Option<u32>,
    health: Option<f64>,
    shield: Option<f64>,
    armor: Option<f64>,
    power: Option<f64>,
    sprint_speed: Option<f64>,
    #[serde(default)]
    abilities: Vec<RawAbility>,
    #[serde(default)]
    components: Vec<RawComponent>,
    build_price: Option<u64>,
    build_time: Option<u64>,
    build_quantity: Option<u32>,
    #[serde(default)]
    tradable: bool,
    wikia_url: Option<String>,
}

#[derive(Deserialize)]
struct RawAbility {
    name: String,
    description: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RawComponent {
    unique_name: String,
    item_count: Option<u32>,
}

/// A string or a list of strings as a list: WFCD writes a frame's aura as one
/// polarity, or as a list for frames with more than one.
fn one_or_many<'de, D: serde::Deserializer<'de>>(de: D) -> Result<Vec<String>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum OneOrMany {
        One(String),
        Many(Vec<String>),
    }
    Ok(match Option::<OneOrMany>::deserialize(de)? {
        Some(OneOrMany::One(one)) => vec![one],
        Some(OneOrMany::Many(many)) => many,
        None => Vec::new(),
    })
}

/// One string of game text as one plain line; `None` when nothing is left.
fn plain(raw: Option<&str>) -> Option<String> {
    let joined = text::lines(raw?).join(" ");
    (!joined.is_empty()).then_some(joined)
}

/// Whole numbers stay exact; WFCD writes some counts as floats.
fn whole(v: Option<f64>) -> Option<u32> {
    v.filter(|n| n.is_finite() && *n >= 0.0)
        .map(|n| n.round() as u32)
}

/// What the blueprint of an item takes; `None` without components.
pub(crate) fn crafting_of(
    components: &[RawComponent],
    build_price: Option<u64>,
    build_time: Option<u64>,
    build_quantity: Option<u32>,
) -> Option<Crafting> {
    if components.is_empty() {
        return None;
    }
    Some(Crafting {
        components: components
            .iter()
            .map(|c| Component {
                unique_name: c.unique_name.clone(),
                count: c.item_count.unwrap_or(1),
            })
            .collect(),
        build_price,
        build_time,
        build_quantity: build_quantity.filter(|q| *q > 1),
    })
}

impl RawGear {
    fn crafting(&self) -> Option<Crafting> {
        crafting_of(
            &self.components,
            self.build_price,
            self.build_time,
            self.build_quantity,
        )
    }

    fn damage(&self) -> Vec<DamageShare> {
        let Some(map) = &self.damage else {
            return Vec::new();
        };
        DAMAGE_KEYS
            .iter()
            .filter_map(|(key, label)| {
                let amount = map.get(*key)?.as_f64()?;
                (amount > 0.0).then(|| DamageShare {
                    damage_type: (*label).to_string(),
                    amount,
                })
            })
            .collect()
    }

    fn melee(&self) -> bool {
        self.product_category.as_deref() == Some("Melee")
            || matches!(self.type_name.as_str(), "Melee" | "Arch-Melee")
    }

    pub(crate) fn into_weapon(self) -> WeaponDetails {
        WeaponDetails {
            melee: self.melee(),
            damage: self.damage(),
            crafting: self.crafting(),
            description: plain(self.description.as_deref()),
            unique_name: self.unique_name,
            name: self.name,
            type_name: self.type_name,
            mastery_req: self.mastery_req,
            polarities: self.polarities,
            exilus_polarity: self.exilus_polarity,
            critical_chance: self.critical_chance,
            critical_multiplier: self.critical_multiplier,
            status_chance: self.proc_chance,
            fire_rate: self.fire_rate,
            magazine_size: self.magazine_size,
            reload_time: self.reload_time,
            multishot: self.multishot,
            trigger: self.trigger,
            total_damage: self.total_damage,
            disposition: self.disposition,
            tradable: self.tradable,
            wiki_url: self.wikia_url,
        }
    }

    pub(crate) fn into_frame(self) -> FrameDetails {
        let passive = self
            .passive_description
            .as_deref()
            .filter(|p| !p.contains('|'))
            .and_then(|p| plain(Some(p)));
        FrameDetails {
            passive,
            crafting: self.crafting(),
            description: plain(self.description.as_deref()),
            abilities: self
                .abilities
                .iter()
                .map(|a| Ability {
                    name: a.name.clone(),
                    description: plain(a.description.as_deref()),
                })
                .collect(),
            unique_name: self.unique_name,
            name: self.name,
            type_name: self.type_name,
            mastery_req: self.mastery_req,
            health: whole(self.health),
            shield: whole(self.shield),
            armor: whole(self.armor),
            energy: whole(self.power),
            sprint_speed: self.sprint_speed,
            aura: self.aura,
            polarities: self.polarities,
            tradable: self.tradable,
            wiki_url: self.wikia_url,
        }
    }

    /// A companion; `None` for entries of a companion file that are no
    /// companion, such as pet parts and resources (they have no health).
    pub(crate) fn into_companion(self) -> Option<CompanionDetails> {
        self.health?;
        Some(CompanionDetails {
            crafting: self.crafting(),
            description: plain(self.description.as_deref()),
            unique_name: self.unique_name,
            name: self.name,
            type_name: self.type_name,
            mastery_req: self.mastery_req,
            health: whole(self.health),
            shield: whole(self.shield),
            armor: whole(self.armor),
            energy: whole(self.power),
            polarities: self.polarities,
            tradable: self.tradable,
            wiki_url: self.wikia_url,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn raw(value: serde_json::Value) -> RawGear {
        RawGear::deserialize(value).expect("test entry is valid")
    }

    #[test]
    fn weapons_keep_stats_damage_and_crafting() {
        let soma = raw(json!({
            "uniqueName": "/Lotus/Weapons/Tenno/Rifle/PrimeSoma",
            "name": "Soma Prime",
            "type": "Rifle",
            "productCategory": "LongGuns",
            "masteryReq": 7,
            "polarities": ["madurai", "madurai"],
            "criticalChance": 0.3,
            "criticalMultiplier": 3,
            "procChance": 0.1,
            "fireRate": 15,
            "magazineSize": 200,
            "reloadTime": 3,
            "trigger": "Auto",
            "totalDamage": 12,
            "damage": {"total": 12, "impact": 1.2, "puncture": 4.8, "slash": 6, "heat": 0, "true": 0},
            "disposition": 1,
            "components": [
                {"uniqueName": "/Lotus/Types/Recipes/Weapons/SomaPrimeBlueprint", "itemCount": 1},
                {"uniqueName": "/Lotus/Types/Items/MiscItems/OrokinCell", "itemCount": 10}
            ],
            "buildPrice": 15000,
            "buildTime": 43200,
            "buildQuantity": 1,
            "tradable": false
        }))
        .into_weapon();
        assert!(!soma.melee);
        assert_eq!(soma.mastery_req, Some(7));
        let damage: Vec<&str> = soma.damage.iter().map(|d| d.damage_type.as_str()).collect();
        assert_eq!(damage, vec!["Impact", "Puncture", "Slash"]);
        let crafting = soma.crafting.expect("Soma Prime has a blueprint");
        assert_eq!(crafting.components[1].count, 10);
        assert_eq!(crafting.build_quantity, None);
        assert_eq!(crafting.build_time, Some(43200));
    }

    #[test]
    fn melee_weapons_are_marked() {
        let nikana = raw(json!({"uniqueName": "/n", "name": "Nikana Prime", "type": "Melee", "productCategory": "Melee"})).into_weapon();
        assert!(nikana.melee);
        assert!(nikana.crafting.is_none());
    }

    #[test]
    fn frames_keep_abilities_and_drop_passives_with_placeholders() {
        let ash = raw(json!({
            "uniqueName": "/Lotus/Powersuits/Ninja/AshPrime",
            "name": "Ash Prime",
            "type": "Warframe",
            "health": 455,
            "shield": 365,
            "armor": 185,
            "power": 100,
            "aura": "madurai",
            "passiveDescription": "<DT_SLASH>Slash Status Effects do |DAMAGE|% more damage.",
            "abilities": [{"name": "Shuriken", "description": "Launches a spinning blade."}]
        }))
        .into_frame();
        assert_eq!(ash.health, Some(455));
        assert_eq!(ash.energy, Some(100));
        assert_eq!(ash.passive, None);
        assert_eq!(ash.abilities[0].name, "Shuriken");
        assert_eq!(ash.aura, vec!["madurai"]);
        let jade = raw(json!({"uniqueName": "/j", "name": "Jade", "aura": ["aura", "vazarin"]}))
            .into_frame();
        assert_eq!(jade.aura, vec!["aura", "vazarin"]);

        let full = raw(json!({"uniqueName": "/f", "name": "F", "passiveDescription": "Gains <DT_FIRE_COLOR>Heat resistance."})).into_frame();
        assert_eq!(full.passive.as_deref(), Some("Gains Heat resistance."));
    }

    #[test]
    fn companion_files_skip_entries_without_health() {
        assert!(raw(
            json!({"uniqueName": "/p", "name": "Kavat Genetic Code", "type": "Pet Resource"})
        )
        .into_companion()
        .is_none());
        let carrier = raw(
            json!({"uniqueName": "/c", "name": "Carrier Prime", "type": "Sentinel", "health": 650}),
        )
        .into_companion()
        .expect("a sentinel has health");
        assert_eq!(carrier.health, Some(650));
    }

    #[test]
    fn categories_map_to_their_kind() {
        assert_eq!(GearKind::of_category("Arch-Gun"), Some(GearKind::Weapon));
        assert_eq!(GearKind::of_category("Archwing"), Some(GearKind::Frame));
        assert_eq!(
            GearKind::of_category("Sentinels"),
            Some(GearKind::Companion)
        );
        assert_eq!(GearKind::of_category("Mods"), None);
    }
}
