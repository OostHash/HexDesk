//! The rivens the player owns, as the screens show them and as
//! warframe.market lists them.
//!
//! Stat values follow calamity-inc/warframe-riven-info (RivenParser.js):
//!
//! ```text
//! buff  =  cap * (1.5 * disposition * 10) * 1.25^curses * roll * BUFF[buffs] * (rank + 1)
//! curse = -cap * (1.5 * disposition * 10) * roll * CURSE[buffs] * BUFF[curses] * (rank + 1)
//! ```
//!
//! where `roll` runs from 0.9 to 1.1 over the stat's raw value and `cap` is the
//! value the game data gives the stat for the riven's type ([`RivenStats`]).

use std::collections::HashMap;

use hexdesk_model::{RivenStat, RivenStats};
use serde::Serialize;

/// The largest raw stat value; a roll of 1.1.
const RAW_MAX: f64 = 0x3fff_ffff as f64;
const BUFF_ATTEN: [f64; 6] = [0.0, 1.0, 0.66000003, 0.5, 0.40000001, 0.34999999];
const CURSE_ATTEN: [f64; 6] = [0.0, 1.0, 0.33000001, 0.5, 1.25, 1.5];

/// The disposition of a weapon the game data gives none. Since the game retired
/// riven dispositions every weapon has this one.
pub const DISPOSITION: f64 = 1.2;

/// The highest rank a riven reaches.
pub const RIVEN_MAX_RANK: u32 = 8;

/// Where a riven is in being unlocked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum RivenStage {
    /// Only the weapon class is known.
    Unrevealed,
    /// The challenge is known, the weapon not yet.
    Revealed,
    /// The weapon and stats are known.
    Unlocked,
}

/// One stat of a riven as the game stores it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawStat {
    pub tag: String,
    pub value: i64,
}

/// One owned riven as the inventory holds it, with what the caller knows
/// about its weapon.
#[derive(Debug, Clone, PartialEq)]
pub struct OwnedRiven {
    pub item_id: String,
    /// The riven type's unique name; it names the weapon class.
    pub item_type: String,
    pub stage: RivenStage,
    /// The weapon's display name; `None` when the riven has no weapon yet.
    pub weapon: Option<String>,
    /// The weapon's riven disposition; [`DISPOSITION`] when unknown.
    pub disposition: f64,
    pub challenge_type: Option<String>,
    pub challenge_complication: Option<String>,
    pub lvl_req: Option<u32>,
    /// The game's polarity, such as `AP_ATTACK`.
    pub polarity: Option<String>,
    pub buffs: Vec<RawStat>,
    pub curses: Vec<RawStat>,
    pub rank: u32,
    pub count: u32,
    pub rerolls: u32,
}

/// One stat as the screens show it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct StatView {
    /// "+85.3% Critical Chance", "x1.07 Damage to Grineer", "-12.0% Zoom".
    pub label: String,
    pub positive: bool,
}

/// One stat as warframe.market lists it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct WfmAttribute {
    pub url_name: &'static str,
    pub positive: bool,
    /// A % stat signed (9.5, -6.0); a multiplier in full (1.07, or 0.97 for a
    /// curse).
    pub value: f64,
}

/// One owned riven with everything the screens show of it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RivenView {
    pub item_id: String,
    pub item_type: String,
    pub stage: RivenStage,
    /// "Rifle", "Pistol", "Melee", "Shotgun", "Arch-gun", "Kitgun", "Zaw",
    /// "Companion" or "Riven".
    pub category: String,
    /// "Soma Critacron" for an unlocked riven, else "Rifle Riven Mod".
    pub name: String,
    pub weapon: Option<String>,
    /// The weapon as warframe.market names it in riven auctions.
    pub weapon_slug: Option<String>,
    /// Lower case, as warframe.market writes it; empty when not known.
    pub mod_name: String,
    /// "Madurai"; `None` without a polarity.
    pub polarity: Option<&'static str>,
    /// The polarity as warframe.market writes it; Madurai when not known.
    pub wfm_polarity: &'static str,
    pub lvl_req: Option<u32>,
    pub rank: u32,
    /// The rank it can reach: [`RIVEN_MAX_RANK`].
    pub max_rank: u32,
    /// Revealed or unlocked and below its max rank. An unrevealed riven
    /// cannot be ranked, so it is never incomplete.
    pub incomplete: bool,
    pub rerolls: u32,
    pub count: u32,
    /// The challenge of a revealed riven.
    pub challenge: Option<String>,
    /// Buffs first, then curses.
    pub stats: Vec<StatView>,
    /// The stats warframe.market has an attribute for.
    pub attributes: Vec<WfmAttribute>,
    /// Stats left out of `attributes`.
    pub unmapped: usize,
    /// The warframe.market item for an unrevealed riven of this class.
    pub veiled_slug: Option<&'static str>,
}

/// How many rivens the Rivens navigator entry shows and how many you own.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct RivenCounts {
    /// Revealed and unlocked cards, plus veiled types you have.
    pub owned: u32,
    /// Every riven card and veiled placeholder the entry lists.
    pub total: u32,
}

/// The rivens the player owns, and how many unrevealed rivens of each type.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct OwnedRivens {
    /// Unlocked rivens first, then revealed and unrevealed ones.
    pub rivens: Vec<RivenView>,
    /// Unrevealed rivens per riven type.
    pub veiled: HashMap<String, VeiledRivens>,
    /// The Rivens navigator entry, once the catalogue placeholders are known.
    pub counts: RivenCounts,
    /// Unrevealed rivens in `rivens`, every copy counted.
    pub unrevealed: u32,
}

/// The unrevealed rivens of one type.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct VeiledRivens {
    pub count: u32,
    /// Always 0: an unrevealed riven cannot be ranked.
    pub rank: u32,
    /// Always false, for the same reason.
    pub incomplete: bool,
}

impl OwnedRivens {
    /// Adds the veiled `placeholders` of the catalogue, each with the
    /// quantity the inventory counts of it, and works out the Rivens
    /// navigator entry: the revealed and unlocked cards plus every
    /// placeholder.
    ///
    /// The riven list and the inventory quantity come from the same scans
    /// but are stored apart, so right after a scan one of them can lag. A
    /// type counts the higher of the two, and every screen reads that count.
    pub fn with_placeholders<'a>(
        &mut self,
        placeholders: impl IntoIterator<Item = (&'a str, u32)>,
    ) {
        let cards = self
            .rivens
            .iter()
            .filter(|r| r.stage != RivenStage::Unrevealed)
            .count() as u32;
        let (mut owned, mut total) = (cards, cards);
        for (name, quantity) in placeholders {
            let veiled = self.veiled.entry(name.to_string()).or_default();
            veiled.count = veiled.count.max(quantity);
            owned += u32::from(veiled.count > 0);
            total += 1;
        }
        self.counts = RivenCounts { owned, total };
    }
}

/// The weapon class a riven type is for.
pub fn riven_category(item_type: &str) -> &'static str {
    // Kitguns and Zaws first: their types also name the pistol and the melee.
    [
        ("ModularPistol", "Kitgun"),
        ("ModularMelee", "Zaw"),
        ("SentinelWeapon", "Companion"),
        ("Archgun", "Arch-gun"),
        ("Shotgun", "Shotgun"),
        ("Melee", "Melee"),
        ("Pistol", "Pistol"),
        ("Rifle", "Rifle"),
    ]
    .into_iter()
    .find(|(kind, _)| item_type.contains(kind))
    .map_or("Riven", |(_, category)| category)
}

/// A weapon's name as warframe.market writes it in riven auctions:
/// "Ack & Brunt" → "ack_and_brunt".
pub fn riven_weapon_slug(name: &str) -> String {
    let mut slug = String::new();
    let lower = name
        .to_lowercase()
        .replace(['\'', '’'], "")
        .replace('&', "and");
    for c in lower.chars() {
        if c.is_ascii_alphanumeric() {
            slug.push(c);
        } else if !slug.ends_with('_') {
            slug.push('_');
        }
    }
    slug.trim_matches('_').to_string()
}

/// The rivens the player owns, unlocked first, with their values and names
/// worked out from the `stats` of the game data.
pub fn owned_rivens(list: Vec<OwnedRiven>, stats: &RivenStats) -> OwnedRivens {
    let mut veiled: HashMap<String, VeiledRivens> = HashMap::new();
    let mut rivens: Vec<RivenView> = Vec::with_capacity(list.len());
    for stage in [
        RivenStage::Unlocked,
        RivenStage::Revealed,
        RivenStage::Unrevealed,
    ] {
        for riven in list.iter().filter(|r| r.stage == stage) {
            if stage == RivenStage::Unrevealed {
                veiled.entry(riven.item_type.clone()).or_default().count += riven.count;
            }
            let known = stats.get(&riven.item_type).map_or(&[][..], Vec::as_slice);
            rivens.push(riven_view(riven, known));
        }
    }
    let cards = rivens
        .iter()
        .filter(|r| r.stage != RivenStage::Unrevealed)
        .count() as u32;
    let unrevealed = rivens
        .iter()
        .filter(|r| r.stage == RivenStage::Unrevealed)
        .map(|r| r.count)
        .sum();
    OwnedRivens {
        rivens,
        veiled,
        counts: RivenCounts {
            owned: cards,
            total: cards,
        },
        unrevealed,
    }
}

fn riven_view(r: &OwnedRiven, known: &[RivenStat]) -> RivenView {
    let category = riven_category(&r.item_type);
    let mod_name = riven_name(&r.buffs, known);
    let ctx = Ctx {
        known,
        disposition: r.disposition,
        buffs: r.buffs.len(),
        curses: r.curses.len(),
        rank: r.rank,
    };
    let unlocked = r.stage == RivenStage::Unlocked;
    let name = match (&r.weapon, unlocked) {
        (Some(weapon), true) => format!("{weapon} {}", title_case(&mod_name))
            .trim()
            .to_string(),
        _ => format!("{category} Riven Mod"),
    };
    let signed = || {
        r.buffs
            .iter()
            .map(|s| (s, true))
            .chain(r.curses.iter().map(|s| (s, false)))
    };
    let stats = signed()
        .map(|(s, positive)| StatView {
            label: stat_label(s, positive, &ctx),
            positive,
        })
        .collect();
    let all: Vec<Option<WfmAttribute>> = signed()
        .map(|(s, positive)| {
            Some(WfmAttribute {
                url_name: wfm_attribute(&s.tag)?,
                positive,
                value: wfm_value(s, positive, &ctx)?,
            })
        })
        .collect();
    let attributes: Vec<WfmAttribute> = all.iter().flatten().cloned().collect();
    let polarity = r.polarity.as_deref().and_then(polarity);
    RivenView {
        item_id: r.item_id.clone(),
        item_type: r.item_type.clone(),
        stage: r.stage,
        category: category.to_string(),
        name,
        weapon: r.weapon.clone(),
        weapon_slug: r.weapon.as_deref().map(riven_weapon_slug),
        mod_name,
        polarity: polarity.map(|(name, _)| name),
        wfm_polarity: polarity.map_or("madurai", |(_, wfm)| wfm),
        lvl_req: r.lvl_req,
        rank: r.rank,
        max_rank: RIVEN_MAX_RANK,
        incomplete: r.stage != RivenStage::Unrevealed && r.rank < RIVEN_MAX_RANK,
        rerolls: r.rerolls,
        count: r.count,
        challenge: (r.stage == RivenStage::Revealed).then(|| {
            challenge_text(
                r.challenge_type.as_deref(),
                r.challenge_complication.as_deref(),
            )
        }),
        stats,
        unmapped: all.len() - attributes.len(),
        attributes,
        veiled_slug: veiled_slug(&r.item_type),
    }
}

fn title_case(s: &str) -> String {
    let mut chars = s.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// The card shows efficiency as a gain, while the game data gives it as ammo
/// that is not used.
const SHOWN_AS_GAIN: &str = "WeaponAmmoEfficiency";

#[derive(Debug, Clone, Copy, PartialEq)]
enum Unit {
    Percent,
    Multiplier,
    Seconds,
    Plain,
}

/// How the card shows a stat: its unit and its name, from a text such as
/// "|val|% Critical Chance" or "|val| Damage to Corpus". Notes such as
/// "(x2 for Bows)" are left out of the name.
fn shown_as(stat: &RivenStat) -> (Unit, &str) {
    let text = stat.text.rsplit('|').next().unwrap_or(&stat.text);
    let (unit, name) = if let Some(name) = text.strip_prefix("% ") {
        (Unit::Percent, name)
    } else if let Some(name) = text.strip_prefix("s ") {
        (Unit::Seconds, name)
    } else if text.trim_start().starts_with("Damage to") {
        (Unit::Multiplier, text)
    } else {
        (Unit::Plain, text)
    };
    (unit, name.split(" (").next().unwrap_or(name).trim())
}

/// The name the game gives a riven for its buffs, in lower case: the highest
/// roll first and the lowest last, "magna-acrides". Empty without the stats.
fn riven_name(buffs: &[RawStat], known: &[RivenStat]) -> String {
    let mut sorted: Vec<&RawStat> = buffs.iter().collect();
    sorted.sort_by_key(|buff| std::cmp::Reverse(buff.value));
    let parts: Option<Vec<&RivenStat>> = sorted
        .iter()
        .map(|buff| {
            known
                .iter()
                .find(|stat| stat.tag == buff.tag && !stat.prefix.is_empty())
        })
        .collect();
    match parts.as_deref() {
        Some([first, middle @ .., last]) => {
            let middle: String = middle.iter().map(|s| format!("-{}", s.prefix)).collect();
            format!("{}{middle}{}", first.prefix, last.suffix)
        }
        Some([only]) => format!("{}{}", only.prefix, only.suffix),
        _ => String::new(),
    }
}

/// The warframe.market attribute of a stat, as its list of riven attributes
/// names it (<https://api.warframe.market/v2/riven/attributes>).
fn wfm_attribute(tag: &str) -> Option<&'static str> {
    Some(match tag {
        "WeaponAmmoEfficiency" => "ammo_efficiency",
        "WeaponAmmoMaxMod" => "ammo_maximum",
        "WeaponDamageAmountMod" | "WeaponMeleeDamageMod" => "base_damage_/_melee_damage",
        "WeaponBlastDamageMod" => "blast",
        "WeaponMeleeComboPointsOnHitMod" => "chance_to_gain_combo_count",
        "WeaponMeleeComboBonusOnHitMod" => "chance_to_gain_extra_combo_count",
        "WeaponMeleeComboInitialBonusMod" => "channeling_damage",
        "WeaponMeleeComboEfficiencyMod" => "channeling_efficiency",
        "WeaponFreezeDamageMod" => "cold_damage",
        "ComboDurationMod" => "combo_duration",
        "WeaponCorrosiveDamageMod" => "corrosive",
        "WeaponCritChanceMod" => "critical_chance",
        "SlideAttackCritChanceMod" => "critical_chance_on_slide_attack",
        "WeaponCritDamageMod" => "critical_damage",
        "WeaponFactionDamageOrokin" => "damage_to_orokin",
        "WeaponFactionDamageScaldra" => "damage_to_scaldra",
        "WeaponFactionDamageTechrot" => "damage_to_techrot",
        "WeaponFactionDamageCorpus" | "WeaponMeleeFactionDamageCorpus" => "damage_vs_corpus",
        "WeaponFactionDamageGrineer" | "WeaponMeleeFactionDamageGrineer" => "damage_vs_grineer",
        "WeaponFactionDamageInfested" | "WeaponMeleeFactionDamageInfested" => "damage_vs_infested",
        "WeaponElectricityDamageMod" => "electric_damage",
        "WeaponMeleeFinisherDamageMod" => "finisher_damage",
        "WeaponFireRateMod" => "fire_rate_/_attack_speed",
        "WeaponGasDamageMod" => "gas",
        "WeaponFireDamageMod" => "heat_damage",
        "WeaponMeleeHeavyAttackChargeMod" => "heavy_attack_wind_up_speed",
        "WeaponImpactDamageMod" => "impact_damage",
        "WeaponClipMaxMod" => "magazine_capacity",
        "WeaponMagazineReloadHolstered" => "magazine_reloaded_s_when_holstered",
        "WeaponMagneticDamageMod" => "magnetic",
        "WeaponMeleeHeavyAttackDamageMod" => "melee_damage_on_heavy_attack",
        "WeaponFireIterationsMod" => "multishot",
        "WeaponMeleeParryAngleMod" => "parry_angle",
        "WeaponProjectileSpeedMod" => "projectile_speed",
        "WeaponPunctureDepthMod" => "punch_through",
        "WeaponArmorPiercingDamageMod" => "puncture_damage",
        "WeaponRadiationDamageMod" => "radiation",
        "WeaponMeleeRangeIncMod" => "range",
        "WeaponRecoilReductionMod" => "recoil",
        "WeaponReloadSpeedMod" => "reload_speed",
        "WeaponMeleeSlamDamageMod" => "slam_attack_damage",
        "WeaponSlashDamageMod" => "slash_damage",
        "WeaponStunChanceMod" => "status_chance",
        "WeaponStatusDamage" => "status_damage",
        "WeaponProcTimeMod" => "status_duration",
        "WeaponToxinDamageMod" => "toxin_damage",
        "WeaponViralDamageMod" => "viral",
        "WeaponWeakpointCriticalChance" => "weak_point_critical_chance",
        "WeaponWeakpointDamage" => "weak_point_damage",
        "WeaponZoomFovMod" => "zoom",
        _ => return None,
    })
}

/// A polarity's name and how warframe.market writes it.
fn polarity(game: &str) -> Option<(&'static str, &'static str)> {
    Some(match game {
        "AP_ATTACK" => ("Madurai", "madurai"),
        "AP_DEFENSE" => ("Vazarin", "vazarin"),
        "AP_TACTIC" => ("Naramon", "naramon"),
        "AP_WARD" => ("Unairu", "unairu"),
        "AP_POWER" => ("Zenurik", "zenurik"),
        "AP_UMBRA" => ("Umbra", "umbra"),
        "AP_PRECEPT" => ("Penjaga", "penjaga"),
        _ => return None,
    })
}

/// The warframe.market item an unrevealed riven of this type is listed as.
fn veiled_slug(item_type: &str) -> Option<&'static str> {
    // Kitguns and Zaws first: their types also name the pistol and the melee.
    [
        ("ModularPistol", "kitgun_riven_mod_veiled"),
        ("ModularMelee", "zaw_riven_mod_veiled"),
        ("SentinelWeapon", "companion_weapon_riven_mod_veiled"),
        ("Archgun", "archgun_riven_mod_veiled"),
        ("Shotgun", "shotgun_riven_mod_veiled"),
        ("Melee", "melee_riven_mod_veiled"),
        ("Pistol", "pistol_riven_mod_veiled"),
        ("Rifle", "rifle_riven_mod_veiled"),
    ]
    .into_iter()
    .find(|(kind, _)| item_type.contains(kind))
    .map(|(_, slug)| slug)
}

fn challenge(path: &str) -> Option<&'static str> {
    let name = path.strip_prefix("/Lotus/Types/Challenges/")?;
    Some(match name {
        "RandomizedFinisherKill" => "Kill X enemies with Finishers",
        "RandomizedStyleKill" => "Kill X enemies while Sliding",
        "RandomizedHeadshot" => "Kill X enemies with Headshots",
        "RandomizedHeadshotUnawareBallistas" => "Kill X unalerted Tusk Ballistas with a Headshot",
        "RandomizedLongRangeSniper" => "Kill X enemies with Headshots from 75m+",
        "RandomizedKillPassengers" => "Kill X enemies on a Dropship",
        "RandomizedFisherman" => "Catch X fish without missing a throw",
        "PlainsTimedVariety" => "Catch 1 fish, mine 1 gem, kill 1 enemy in 30s",
        "HighPerfectDefense" => "Defense (lvl 30+) without objective taking damage",
        "HighExterminationUndetected" => "Extermination (lvl 30+) undetected",
        "HighSoloInterceptionHobbled" => "Solo Interception (lvl 30+) with Hobbled Key",
        "HighSurvivalPacifist" => "Survival (lvl 30+) without killing anyone",
        "RandomizedSkiffArcher" => "Destroy X Dargyns with a bow",
        "RandomizedAntiAntiAir" => "Destroy X Vruush Turrets in Archwing",
        "RandomizedFindCaches" => "Find X caches",
        "RandomizedFindRareMedallions" => "Find X Syndicate Medallions",
        "RandomizedHeadshotGlide" => "3 headshot kills in a single Aim Glide",
        "RandomizedWallClingKillstreak" => "Kill X enemies while wall dashing/clinging",
        "RandomizedKillSentients" => "Kill X Sentients",
        "RandomizedKillFallingPilots" => "Kill X Dargyn Pilots before they hit the ground",
        "RandomizedKill" => "Kill X enemies",
        "RandomizedFlyingHeadshotSeries" => "X consecutive headshots in Archwing (Plains)",
        "SustainMeleeComboThree" => "Sustain a 6x melee combo for 30 seconds",
        "LimitedSynthesis" => "Synthesize a Simaris target (no traps/abilities, Hobbled Key)",
        _ => return None,
    })
}

fn complication(path: &str) -> Option<&'static str> {
    let name = path.strip_prefix("/Lotus/Types/Challenges/Complications/")?;
    Some(match name {
        "Undetected" => "while undetected",
        "Sliding" => "while sliding",
        "AimGliding" => "while Aim Gliding",
        "ResetOnDamageTaken" => "without taking damage",
        "ResetOnDowned" => "without dying or becoming downed",
        "PetPresent" => "with an active pet present",
        "SentinelPresent" => "with an active sentinel present",
        "SoloPlayer" => "while alone or in Solo Mode",
        "ResetOnMissionFailure" => "without failing a mission",
        "ResetOnAlarmRaised" => "without raising any alarms",
        "ResetOnDisrupt" => "without being disrupted by Magnetic Damage",
        "ResetOnProc" => "without getting afflicted by a Status Effect",
        "ResetOnAllyDowned" => "without an ally becoming downed",
        "Invisible" => "while invisible",
        "EquippedDamageDebuffKey" => "with an Extinguished Dragon Key",
        "EquippedHealthDebuffKey" => "with a Bleeding Dragon Key",
        "EquippedShieldDebuffKey" => "with a Decaying Dragon Key",
        "EquippedSpeedDebuffKey" => "with a Hobbled Dragon Key",
        "ResetOnGearCipher" => "without using ciphers",
        "ResetOnGearAirSupport" => "without using air support",
        "ResetOnGearHealthRestores" => "without using health consumables",
        "ResetOnGearShieldRestores" => "without using shield-restoring consumables",
        "ResetOnGearAmmoRestores" => "without using ammo consumables",
        "ResetOnGearEnergyRestores" => "without using energy consumables",
        "ResetOnNewDay" => "in one day",
        _ => return None,
    })
}

/// The last part of a path as words: ".../RandomizedKill" → "Randomized Kill".
fn split_words(path: &str) -> String {
    let last = path.rsplit('/').next().unwrap_or(path);
    let mut words = String::new();
    for c in last.chars() {
        if c.is_ascii_uppercase() && !words.is_empty() {
            words.push(' ');
        }
        words.push(c);
    }
    words.trim().to_string()
}

/// A revealed riven's challenge: "Kill X enemies, while sliding".
pub fn challenge_text(kind: Option<&str>, complication_path: Option<&str>) -> String {
    let base = match kind {
        Some(path) => challenge(path).map_or_else(
            || {
                Some(split_words(path))
                    .filter(|w| !w.is_empty())
                    .unwrap_or_else(|| "Unknown challenge".into())
            },
            str::to_string,
        ),
        None => "Unknown challenge".to_string(),
    };
    let Some(path) = complication_path.filter(|p| !p.is_empty()) else {
        return base;
    };
    let extra = complication(path).map_or_else(|| split_words(path), str::to_string);
    if extra.is_empty() {
        base
    } else {
        format!("{base}, {extra}")
    }
}

struct Ctx<'a> {
    known: &'a [RivenStat],
    disposition: f64,
    buffs: usize,
    curses: usize,
    rank: u32,
}

/// The stat and its value as the card shows it, a fraction for a % stat;
/// `None` for a stat the game data does not give this riven type.
fn raw_value<'a>(
    stat_value: &RawStat,
    positive: bool,
    ctx: &Ctx<'a>,
) -> Option<(&'a RivenStat, f64)> {
    let stat = ctx.known.iter().find(|stat| stat.tag == stat_value.tag)?;
    let roll = 0.9 + (stat_value.value as f64 / RAW_MAX) * 0.2;
    let buffs = ctx.buffs.min(BUFF_ATTEN.len() - 1);
    let curses = ctx.curses.min(BUFF_ATTEN.len() - 1);
    let atten = 1.5 * ctx.disposition * 10.0;
    let rank = f64::from(ctx.rank + 1);
    let value = if positive {
        stat.value * atten * 1.25_f64.powi(ctx.curses as i32) * roll * BUFF_ATTEN[buffs] * rank
    } else {
        -(stat.value * atten * roll * CURSE_ATTEN[buffs] * BUFF_ATTEN[curses] * rank)
    };
    let reversed = stat.reversed || stat.tag == SHOWN_AS_GAIN;
    Some((stat, if reversed { -value } else { value }))
}

/// A number rounded to `digits` decimals as text would show it.
fn rounded(value: f64, digits: usize) -> f64 {
    format!("{value:.digits$}").parse().unwrap_or(value)
}

fn stat_label(stat_value: &RawStat, positive: bool, ctx: &Ctx) -> String {
    let Some((stat, v)) = raw_value(stat_value, positive, ctx) else {
        let tag = stat_value.tag.strip_prefix("Weapon");
        let name = split_words(tag.unwrap_or(&stat_value.tag));
        let sign = if positive { "+" } else { "-" };
        return format!("{sign}? {}", name.strip_suffix(" Mod").unwrap_or(&name));
    };
    let (unit, name) = shown_as(stat);
    match unit {
        Unit::Percent => format!("{:+.1}% {name}", v * 100.0),
        Unit::Multiplier => format!("x{:.2} {name}", 1.0 + v),
        Unit::Seconds => format!("{v:+.1}s {name}"),
        Unit::Plain => format!("{v:+.1} {name}"),
    }
}

/// The value as warframe.market lists it; `None` when it is not known.
fn wfm_value(stat_value: &RawStat, positive: bool, ctx: &Ctx) -> Option<f64> {
    let (stat, v) = raw_value(stat_value, positive, ctx)?;
    Some(match shown_as(stat).0 {
        Unit::Percent => rounded(v * 100.0, 1),
        Unit::Multiplier => rounded(1.0 + v, 2),
        Unit::Seconds | Unit::Plain => rounded(v, 1),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stat_of(tag: &str, value: i64) -> RawStat {
        RawStat {
            tag: tag.to_string(),
            value,
        }
    }

    const RIFLE: &str = "/Lotus/Upgrades/Mods/Randomized/LotusRifleRandomModRare";
    const PISTOL: &str = "/Lotus/Upgrades/Mods/Randomized/LotusPistolRandomModRare";
    const MELEE: &str = "/Lotus/Upgrades/Mods/Randomized/PlayerMeleeWeaponRandomModRare";

    /// The stats the tests use, as the game data of Update 45 gives them.
    fn game_stats() -> RivenStats {
        let stat = |tag: &str, text: &str, value: f64, prefix: &str, suffix: &str| RivenStat {
            tag: tag.into(),
            text: text.into(),
            value,
            reversed: tag == "WeaponMeleeComboPointsOnHitMod",
            prefix: prefix.into(),
            suffix: suffix.into(),
        };
        let ranged = |chance, damage, multishot, base, zoom| {
            vec![
                stat(
                    "WeaponCritChanceMod",
                    "|val|% Critical Chance",
                    chance,
                    "crita",
                    "cron",
                ),
                stat(
                    "WeaponCritDamageMod",
                    "|val|% Critical Damage",
                    damage,
                    "acri",
                    "tis",
                ),
                stat(
                    "WeaponFireIterationsMod",
                    "|val|% Multishot",
                    multishot,
                    "sati",
                    "can",
                ),
                stat(
                    "WeaponDamageAmountMod",
                    "|val|% Damage",
                    base,
                    "visi",
                    "ata",
                ),
                stat("WeaponZoomFovMod", "|val|% Zoom", zoom, "hera", "lis"),
                stat(
                    "WeaponImpactDamageMod",
                    "|val|% Impact",
                    0.02,
                    "magna",
                    "ton",
                ),
                stat(
                    "WeaponProcTimeMod",
                    "|val|% Status Duration",
                    0.01111,
                    "deci",
                    "des",
                ),
                stat(
                    "WeaponFireRateMod",
                    "|val|% Fire Rate (x2 for Bows)",
                    0.00667,
                    "croni",
                    "dra",
                ),
                stat(
                    "WeaponRecoilReductionMod",
                    "|val|% Weapon Recoil",
                    -0.01,
                    "zeti",
                    "mag",
                ),
                stat(
                    "WeaponAmmoEfficiency",
                    "|val|% Ammo Efficiency",
                    -0.005,
                    "parci",
                    "pia",
                ),
                stat(
                    "WeaponFactionDamageGrineer",
                    "|val| Damage to Grineer",
                    0.005,
                    "argi",
                    "con",
                ),
                stat(
                    "WeaponElectricityDamageMod",
                    "|val|% Electricity",
                    0.01,
                    "vexi",
                    "tio",
                ),
            ]
        };
        RivenStats::from([
            (
                RIFLE.into(),
                ranged(0.016666, 0.013333, 0.01, 0.018333, 0.006666),
            ),
            (
                PISTOL.into(),
                ranged(0.016666, 0.01, 0.0133, 0.0244, 0.0089),
            ),
            (
                MELEE.into(),
                vec![
                    stat(
                        "WeaponMeleeFactionDamageGrineer",
                        "|val| Damage to Grineer",
                        0.005,
                        "argi",
                        "con",
                    ),
                    stat(
                        "WeaponMeleeComboInitialBonusMod",
                        "|val| Initial Combo",
                        0.27224,
                        "para",
                        "um",
                    ),
                    stat(
                        "WeaponMeleeComboPointsOnHitMod",
                        "|val|% Chance to Gain Combo Count",
                        -0.01165,
                        "",
                        "",
                    ),
                    stat(
                        "ComboDurationMod",
                        "|val|s Combo Duration",
                        0.09,
                        "tempi",
                        "nem",
                    ),
                ],
            ),
        ])
    }

    fn rivens(list: Vec<OwnedRiven>) -> OwnedRivens {
        owned_rivens(list, &game_stats())
    }

    fn soma() -> OwnedRiven {
        OwnedRiven {
            item_id: "a1".into(),
            item_type: "/Lotus/Upgrades/Mods/Randomized/LotusRifleRandomModRare".into(),
            stage: RivenStage::Unlocked,
            weapon: Some("Soma".into()),
            disposition: 0.5,
            challenge_type: None,
            challenge_complication: None,
            lvl_req: Some(10),
            polarity: Some("AP_ATTACK".into()),
            buffs: vec![
                stat_of("WeaponCritChanceMod", 0x3fff_ffff),
                stat_of("WeaponCritDamageMod", 0),
            ],
            curses: vec![
                stat_of("WeaponZoomFovMod", 0),
                stat_of("UnknownMod", 0x1fff_ffff),
            ],
            rank: 8,
            count: 1,
            rerolls: 3,
        }
    }

    #[test]
    fn every_unrevealed_riven_type_has_its_market_item() {
        for (kind, slug) in [
            ("Rifle", "rifle"),
            ("Shotgun", "shotgun"),
            ("Pistol", "pistol"),
            ("Melee", "melee"),
            ("Archgun", "archgun"),
            ("ModularPistol", "kitgun"),
            ("ModularMelee", "zaw"),
            ("SentinelWeapon", "companion_weapon"),
        ] {
            assert_eq!(
                veiled_slug(&format!(
                    "/Lotus/Upgrades/Mods/Randomized/Raw{kind}RandomMod"
                )),
                Some(format!("{slug}_riven_mod_veiled").as_str()),
            );
        }
        assert_eq!(veiled_slug("/Lotus/Upgrades/Mods/Randomized/Other"), None);
    }

    #[test]
    fn categories_follow_the_riven_type() {
        assert_eq!(
            riven_category("/Lotus/Upgrades/Mods/Randomized/LotusPistolRandomModRare"),
            "Pistol"
        );
        assert_eq!(
            riven_category("/Lotus/Upgrades/Mods/Randomized/LotusModularPistolRandomModRare"),
            "Kitgun"
        );
        assert_eq!(
            riven_category("/Lotus/Upgrades/Mods/Randomized/PlayerMeleeWeaponRandomModRare"),
            "Melee"
        );
        assert_eq!(
            riven_category("/Lotus/Upgrades/Mods/Randomized/LotusModularMeleeRandomModRare"),
            "Zaw"
        );
        assert_eq!(
            riven_category("/Lotus/Upgrades/Mods/Randomized/LotusArchgunRandomModRare"),
            "Arch-gun"
        );
        assert_eq!(
            riven_category("/Lotus/Upgrades/Mods/Randomized/Other"),
            "Riven"
        );
    }

    #[test]
    fn an_unlocked_riven_has_its_stats_and_listing() {
        let view = rivens(vec![soma()]).rivens.remove(0);
        assert_eq!(view.name, "Soma Critatis");
        assert_eq!(view.category, "Rifle");
        assert_eq!(view.weapon_slug.as_deref(), Some("soma"));
        assert_eq!(
            (view.polarity, view.wfm_polarity),
            (Some("Madurai"), "madurai")
        );
        // 0.016666 × 7.5 × 1.25² × 1.1 × 0.66 × 9.
        let labels: Vec<_> = view.stats.iter().map(|s| s.label.as_str()).collect();
        assert_eq!(labels[0], "+127.6% Critical Chance");
        assert_eq!(labels[1], "+83.5% Critical Damage");
        assert_eq!(labels[2], "-8.8% Zoom");
        assert_eq!(labels[3], "-? Unknown");
        assert_eq!(view.unmapped, 1);
        let values: Vec<_> = view
            .attributes
            .iter()
            .map(|a| (a.url_name, a.positive, a.value))
            .collect();
        assert_eq!(
            values,
            vec![
                ("critical_chance", true, 127.6),
                ("critical_damage", true, 83.5),
                ("zoom", false, -8.8)
            ]
        );
        assert_eq!(view.challenge, None);
    }

    /// The share of the largest raw value, as the game rolls it.
    fn share(tag: &str, f: f64) -> RawStat {
        stat_of(tag, (RAW_MAX * f).round() as i64)
    }

    #[test]
    fn stats_match_the_riven_formula() {
        let mut rifle = soma();
        rifle.disposition = 0.65;
        rifle.buffs = vec![
            share("WeaponCritDamageMod", 0.8),
            share("WeaponFireIterationsMod", 0.6),
        ];
        rifle.curses = vec![share("WeaponZoomFovMod", 0.4)];
        let view = rivens(vec![rifle]).rivens.remove(0);
        let labels: Vec<_> = view.stats.iter().map(|s| s.label.as_str()).collect();
        assert_eq!(
            labels,
            vec!["+102.3% Critical Damage", "+73.8% Multishot", "-18.9% Zoom"]
        );
        let values: Vec<_> = view.attributes.iter().map(|a| a.value).collect();
        assert_eq!(values, vec![102.3, 73.8, -18.9]);

        let mut pistol = soma();
        pistol.item_type = "/Lotus/Upgrades/Mods/Randomized/LotusPistolRandomModRare".into();
        pistol.disposition = 1.45;
        pistol.buffs = vec![
            share("WeaponDamageAmountMod", 0.9),
            share("WeaponCritChanceMod", 0.5),
            share("WeaponFactionDamageGrineer", 0.3),
        ];
        pistol.curses = vec![];
        let view = rivens(vec![pistol]).rivens.remove(0);
        assert_eq!(view.stats[2].label, "x1.47 Damage to Grineer");
        assert_eq!(view.attributes[2].value, 1.47);
    }

    /// A Seer riven and what its card in the game says.
    #[test]
    fn a_riven_reads_as_its_card_in_the_game() {
        let mut seer = soma();
        seer.weapon = Some("Seer".into());
        seer.item_type = PISTOL.into();
        seer.disposition = DISPOSITION;
        seer.rank = 0;
        // Rolls that give +19.5%, +9.3% and +9.6%.
        seer.buffs = vec![
            share("WeaponImpactDamageMod", 0.92),
            share("WeaponProcTimeMod", 0.15),
            share("WeaponCritDamageMod", 0.83),
        ];
        seer.curses = vec![];
        let view = rivens(vec![seer]).rivens.remove(0);
        assert_eq!(view.name, "Seer Magna-acrides");
        let labels: Vec<_> = view.stats.iter().map(|s| s.label.as_str()).collect();
        assert_eq!(
            labels,
            [
                "+19.5% Impact",
                "+9.3% Status Duration",
                "+9.6% Critical Damage"
            ]
        );
    }

    #[test]
    fn each_unit_is_shown_and_listed_its_own_way() {
        let mut melee = soma();
        melee.item_type = MELEE.into();
        melee.disposition = DISPOSITION;
        melee.rank = 0;
        melee.buffs = vec![
            stat_of("WeaponMeleeFactionDamageGrineer", 0),
            stat_of("WeaponMeleeComboInitialBonusMod", 0),
        ];
        melee.curses = vec![
            stat_of("WeaponMeleeComboPointsOnHitMod", 0),
            stat_of("ComboDurationMod", 0),
        ];
        let view = rivens(vec![melee.clone()]).rivens.remove(0);
        let labels: Vec<_> = view.stats.iter().map(|s| s.label.as_str()).collect();
        assert_eq!(
            labels,
            [
                "x1.08 Damage to Grineer",
                "+4.5 Initial Combo",
                "-4.1% Chance to Gain Combo Count",
                "-0.3s Combo Duration",
            ]
        );
        let listed: Vec<_> = view
            .attributes
            .iter()
            .map(|a| (a.url_name, a.value))
            .collect();
        assert_eq!(
            listed,
            [
                ("damage_vs_grineer", 1.08),
                ("channeling_damage", 4.5),
                ("chance_to_gain_combo_count", -4.1),
                ("combo_duration", -0.3),
            ]
        );

        // A multiplier that does harm is below 1.
        melee.buffs = vec![stat_of("ComboDurationMod", 0)];
        melee.curses = vec![stat_of("WeaponMeleeFactionDamageGrineer", 0)];
        let view = rivens(vec![melee]).rivens.remove(0);
        assert_eq!(view.stats[1].label, "x0.92 Damage to Grineer");
        assert_eq!(view.attributes[1].value, 0.92);
    }

    #[test]
    fn efficiency_is_a_gain_and_recoil_a_loss() {
        let mut rifle = soma();
        rifle.disposition = DISPOSITION;
        rifle.buffs = vec![
            stat_of("WeaponAmmoEfficiency", 0),
            stat_of("WeaponRecoilReductionMod", 0),
            stat_of("WeaponFireRateMod", 0),
        ];
        rifle.curses = vec![stat_of("WeaponElectricityDamageMod", 0)];
        let view = rivens(vec![rifle]).rivens.remove(0);
        let labels: Vec<_> = view.stats.iter().map(|s| s.label.as_str()).collect();
        // The lowest roll of three buffs and a curse at the highest rank, as in
        // <https://wiki.warframe.com/w/Riven_Mods>.
        assert_eq!(labels[0], "+45.6% Ammo Efficiency");
        assert_eq!(labels[1], "-91.1% Weapon Recoil");
        assert_eq!(labels[2], "+60.8% Fire Rate");
        assert_eq!(labels[3], "-72.9% Electricity");
        assert_eq!(view.attributes[0].url_name, "ammo_efficiency");
        assert_eq!(view.attributes[3].url_name, "electric_damage");
    }

    #[test]
    fn without_the_game_data_a_riven_shows_its_stats_without_values() {
        let view = owned_rivens(vec![soma()], &RivenStats::new())
            .rivens
            .remove(0);
        assert_eq!(view.name, "Soma");
        assert_eq!(view.stats[0].label, "+? Crit Chance");
        assert!(view.attributes.is_empty());
        assert_eq!(view.unmapped, 4);
    }

    #[test]
    fn revealed_and_unrevealed_rivens() {
        let mut revealed = soma();
        revealed.stage = RivenStage::Revealed;
        revealed.weapon = None;
        revealed.rank = 0;
        revealed.challenge_type = Some("/Lotus/Types/Challenges/RandomizedKill".into());
        revealed.challenge_complication =
            Some("/Lotus/Types/Challenges/Complications/Sliding".into());
        let mut veiled = soma();
        veiled.stage = RivenStage::Unrevealed;
        veiled.weapon = None;
        veiled.count = 3;
        let owned = rivens(vec![veiled.clone(), revealed, veiled]);
        assert_eq!(owned.rivens[0].stage, RivenStage::Revealed);
        assert_eq!(owned.rivens[0].name, "Rifle Riven Mod");
        assert_eq!(
            owned.rivens[0].challenge.as_deref(),
            Some("Kill X enemies, while sliding")
        );
        assert_eq!(owned.rivens[1].veiled_slug, Some("rifle_riven_mod_veiled"));
        assert_eq!(
            owned.veiled["/Lotus/Upgrades/Mods/Randomized/LotusRifleRandomModRare"].count,
            6
        );
        assert_eq!(owned.unrevealed, 6);
        assert!(owned.rivens[0].incomplete, "a revealed riven is rank 0");
        assert!(
            !owned.rivens[1].incomplete,
            "an unrevealed riven cannot be ranked"
        );
    }

    #[test]
    fn an_unlocked_riven_is_complete_at_its_max_rank() {
        let mut maxed = soma();
        maxed.rank = RIVEN_MAX_RANK;
        let mut ranking = soma();
        ranking.rank = 3;
        let owned = rivens(vec![maxed, ranking]);

        assert_eq!(owned.rivens[0].max_rank, 8);
        assert!(!owned.rivens[0].incomplete);
        assert!(owned.rivens[1].incomplete);
    }

    #[test]
    fn counts_cover_cards_and_owned_veiled_placeholders() {
        let unlocked = soma();
        let mut revealed = soma();
        revealed.stage = RivenStage::Revealed;
        revealed.weapon = None;
        let rifle = "/Lotus/Upgrades/Mods/Randomized/LotusRifleRandomModRare";
        let pistol = "/Lotus/Upgrades/Mods/Randomized/RawPistolRandomMod";
        let shotgun = "/Lotus/Upgrades/Mods/Randomized/RawShotgunRandomMod";
        let mut veiled_rifle = soma();
        veiled_rifle.stage = RivenStage::Unrevealed;
        veiled_rifle.weapon = None;
        veiled_rifle.count = 3;
        let mut veiled_pistol = soma();
        veiled_pistol.item_type = pistol.into();
        veiled_pistol.stage = RivenStage::Unrevealed;
        veiled_pistol.weapon = None;
        let mut owned = rivens(vec![unlocked, revealed, veiled_rifle, veiled_pistol]);

        owned.with_placeholders([(rifle, 0), (pistol, 0), (shotgun, 0)]);

        assert_eq!(owned.counts, RivenCounts { owned: 4, total: 5 });
        assert_eq!(owned.veiled[shotgun].count, 0);
    }

    #[test]
    fn a_veiled_type_counts_the_higher_of_list_and_inventory() {
        let rifle = "/Lotus/Upgrades/Mods/Randomized/RawRifleRandomMod";
        let shotgun = "/Lotus/Upgrades/Mods/Randomized/RawShotgunRandomMod";
        let mut veiled_rifle = soma();
        veiled_rifle.item_type = rifle.into();
        veiled_rifle.stage = RivenStage::Unrevealed;
        veiled_rifle.weapon = None;
        veiled_rifle.count = 3;
        let mut owned = rivens(vec![veiled_rifle]);

        owned.with_placeholders([(rifle, 1), (shotgun, 2)]);

        assert_eq!(owned.veiled[rifle].count, 3, "the list counts more");
        assert_eq!(
            owned.veiled[shotgun].count, 2,
            "only the inventory has them"
        );
        assert_eq!(owned.counts, RivenCounts { owned: 2, total: 2 });
    }

    #[test]
    fn unknown_challenges_read_their_path() {
        assert_eq!(
            challenge_text(
                Some("/Lotus/Types/Challenges/NewThing"),
                Some("/Lotus/Types/Challenges/Complications/OddRule")
            ),
            "New Thing, Odd Rule"
        );
        assert_eq!(challenge_text(None, None), "Unknown challenge");
    }

    #[test]
    fn weapon_slugs_spell_out_ampersands() {
        assert_eq!(riven_weapon_slug("Ack & Brunt"), "ack_and_brunt");
        assert_eq!(riven_weapon_slug("Kuva Bramma"), "kuva_bramma");
        assert_eq!(riven_weapon_slug("Dex Sybaris'"), "dex_sybaris");
    }
}
