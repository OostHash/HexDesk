import type { CommandArgs } from "../../api/commands";
import {
  parseRollStats,
  splitSigns,
  type OwnedRivens,
  type RivenAlternative,
  type RivenAnalysis,
  type RollStatInfo,
  type SavedRiven,
  type VerdictLevel,
} from "../../domain/rivens";
import type { Fixture } from "./scenario";

/**
 * Rivens: a small weapon database, a deterministic analyzer, saved rolls in
 * memory, and owned rivens of every kind (two unveiled with stats, one
 * revealed with a challenge, unrevealed ×3). Soma and Lato exist in the
 * inventory catalogue, so their names resolve.
 */
const WEAPONS = ["soma", "soma prime", "braton", "braton prime", "lato", "kronen prime", "ignis wraith", "rubico prime", "nikana prime"];
const WANTED: Readonly<Record<string, readonly string[]>> = {
  soma: ["Critical Damage", "Critical Chance", "Multishot"],
  "soma prime": ["Critical Damage", "Critical Chance", "Multishot"],
  "rubico prime": ["Critical Damage", "Multishot", "Base Damage"],
};
const HARMFUL = new Set(["Critical Damage", "Critical Chance", "Multishot", "Base Damage", "Fire Rate"]);

function analyze({ weapon, positives, negatives }: { weapon: string; positives: string[]; negatives: string[] }): RivenAnalysis {
  const wanted = WANTED[weapon] ?? ["Critical Chance", "Base Damage", "Status Chance"];
  const alt = (label: string, list: readonly string[]): RivenAlternative => {
    const matched = list.filter((w) => positives.includes(w));
    const unneeded = positives.filter((p) => !list.includes(p));
    // As the backend: two wanted stats, a harmless negative and no dead weight make a good roll.
    const harmless = negatives.length > 0 && !negatives.some((n) => HARMFUL.has(n));
    const level: VerdictLevel =
      matched.length < 2 ? "bad" : !harmless || unneeded.length > 0 ? "mediocre" : matched.length === list.length ? "great" : "good";
    const verdict = { great: "GREAT — sell it", good: "GOOD — usable", mediocre: "MEDIOCRE — reroll", bad: "BAD — reroll" }[level];
    return {
      label,
      matched: [...matched],
      missing: list.filter((w) => !positives.includes(w)),
      unneeded,
      wanted: list.length,
      score: matched.length / list.length,
      verdict,
      level,
    };
  };
  const alternatives =
    weapon.includes("prime") || weapon === "soma"
      ? [alt("Crit build", wanted), alt("Status build", ["Status Chance", "Multishot", "Toxicity"])]
      : [alt("Build", wanted)];
  const first = alternatives[0] ?? alt("Build", wanted);
  return {
    weapon,
    safe_negatives_present: negatives.filter((n) => !HARMFUL.has(n)),
    harmful_negatives: negatives.filter((n) => HARMFUL.has(n)),
    harmless_negatives: ["Zoom", "Recoil", "Impact"],
    score: first.score,
    verdict: first.verdict,
    level: first.level,
    notes: weapon === "soma" ? "Puncture helps." : "",
    alternatives,
  };
}

const initialSaved = (): SavedRiven[] => [
  {
    id: "r1",
    weapon: "soma",
    label: "Soma · 2 Nov 2026",
    stats_json: JSON.stringify([
      { name: "Critical Damage", value: "112", positive: true },
      { name: "Multishot", value: "88", positive: true },
      { name: "Zoom", value: "-34", positive: false },
    ]),
    verdict: "GREAT — sell it",
    level: "great",
    score: 0.92,
    saved_at: "2026-11-02T18:00:00Z",
  },
  {
    id: "r2",
    weapon: "soma",
    label: "Soma · 5 Nov 2026",
    stats_json: JSON.stringify([
      { name: "Critical Chance", value: "130", positive: true },
      { name: "Heat", value: "60", positive: true },
      { name: "Fire Rate", value: "-20", positive: false },
    ]),
    verdict: "MEDIOCRE — reroll",
    level: "mediocre",
    score: 0.42,
    saved_at: "2026-11-05T20:00:00Z",
  },
];

let saved = initialSaved();
let seq = 3;

export function resetMockRivens() {
  saved = initialSaved();
  seq = 3;
}

/** The analyzer stats as get_riven_roll_stats gives them (`ROLL_STATS` in src/backend/crates/rivens/src/analysis.rs). */
const ROLL_STATS: RollStatInfo[] = [
  { name: "Critical Damage", multiplier: false },
  { name: "Critical Chance", multiplier: false },
  { name: "Multishot", multiplier: false },
  { name: "Base Damage", multiplier: false },
  { name: "Fire Rate", multiplier: false },
  { name: "Status Chance", multiplier: false },
  { name: "Status Damage", multiplier: false },
  { name: "Status Duration", multiplier: false },
  { name: "Toxicity", multiplier: false },
  { name: "Heat", multiplier: false },
  { name: "Electricity", multiplier: false },
  { name: "Cold", multiplier: false },
  { name: "Corrosive", multiplier: false },
  { name: "Viral", multiplier: false },
  { name: "Blast", multiplier: false },
  { name: "Gas", multiplier: false },
  { name: "Magnetic", multiplier: false },
  { name: "Radiation", multiplier: false },
  { name: "Weak Point Damage", multiplier: false },
  { name: "Weak Point Critical Chance", multiplier: false },
  { name: "Punch Through", multiplier: false },
  { name: "Reload Speed", multiplier: false },
  { name: "Magazine Reloaded when Holstered", multiplier: false },
  { name: "Magazine Size", multiplier: false },
  { name: "Ammo Maximum", multiplier: false },
  { name: "Ammo Efficiency", multiplier: false },
  { name: "Projectile Flight Speed", multiplier: false },
  { name: "Damage to Infested", multiplier: true },
  { name: "Damage to Grineer", multiplier: true },
  { name: "Damage to Corpus", multiplier: true },
  { name: "Damage to Orokin", multiplier: true },
  { name: "Damage to Scaldra", multiplier: true },
  { name: "Damage to Techrot", multiplier: true },
  { name: "Attack Speed", multiplier: false },
  { name: "Range", multiplier: false },
  { name: "Combo Count Chance", multiplier: false },
  { name: "Combo Duration", multiplier: false },
  { name: "Initial Combo", multiplier: false },
  { name: "Heavy Attack Efficiency", multiplier: false },
  { name: "Heavy Attack Damage", multiplier: false },
  { name: "Heavy Attack Wind Up Speed", multiplier: false },
  { name: "Slam Attack Damage", multiplier: false },
  { name: "Finisher Damage", multiplier: false },
  { name: "Slide Critical Chance", multiplier: false },
  { name: "Parry Angle", multiplier: false },
  { name: "Zoom", multiplier: false },
  { name: "Recoil", multiplier: false },
  { name: "Puncture", multiplier: false },
  { name: "Impact", multiplier: false },
  { name: "Slash", multiplier: false },
];

/** The rivens as get_rivens gives them; the stats as `hexdesk-rivens` works them out for these rolls. */
export const OWNED_RIVENS: OwnedRivens = {
  rivens: [
    {
      item_id: "riv1",
      item_type: "/Lotus/Upgrades/Mods/Randomized/LotusRifleRandomModRare",
      stage: "unlocked",
      category: "Rifle",
      name: "Soma Acrican",
      weapon: "Soma",
      weapon_slug: "soma",
      mod_name: "acrican",
      polarity: "Madurai",
      wfm_polarity: "madurai",
      lvl_req: 12,
      rank: 8,
      max_rank: 8,
      incomplete: false,
      rerolls: 14,
      count: 1,
      challenge: null,
      stats: [
        {
          label: "+102.3% Critical Damage",
          positive: true,
        },
        {
          label: "+73.8% Multishot",
          positive: true,
        },
        {
          label: "-18.9% Zoom",
          positive: false,
        },
      ],
      attributes: [
        {
          url_name: "critical_damage",
          positive: true,
          value: 102.3,
        },
        {
          url_name: "multishot",
          positive: true,
          value: 73.8,
        },
        {
          url_name: "zoom",
          positive: false,
          value: -18.9,
        },
      ],
      unmapped: 0,
      veiled_slug: "rifle_riven_mod_veiled",
    },
    {
      item_id: "riv2",
      item_type: "/Lotus/Upgrades/Mods/Randomized/LotusPistolRandomModRare",
      stage: "unlocked",
      category: "Pistol",
      name: "Lato Visi-crita-tis",
      weapon: "Lato",
      weapon_slug: "lato",
      mod_name: "visi-crita-tis",
      polarity: "Naramon",
      wfm_polarity: "naramon",
      lvl_req: 9,
      rank: 8,
      max_rank: 8,
      incomplete: false,
      rerolls: 0,
      count: 1,
      challenge: null,
      stats: [
        {
          label: "+257.9% Damage",
          positive: true,
        },
        {
          label: "+163.1% Critical Chance",
          positive: true,
        },
        {
          label: "x1.47 Damage to Grineer",
          positive: true,
        },
      ],
      attributes: [
        {
          url_name: "base_damage_/_melee_damage",
          positive: true,
          value: 257.9,
        },
        {
          url_name: "critical_chance",
          positive: true,
          value: 163.1,
        },
        {
          url_name: "damage_vs_grineer",
          positive: true,
          value: 1.47,
        },
      ],
      unmapped: 0,
      veiled_slug: "pistol_riven_mod_veiled",
    },
    {
      item_id: "riv3",
      item_type: "/Lotus/Upgrades/Mods/Randomized/LotusMeleeRandomModRare",
      stage: "revealed",
      category: "Melee",
      name: "Melee Riven Mod",
      weapon: null,
      weapon_slug: null,
      mod_name: "",
      polarity: null,
      wfm_polarity: "madurai",
      lvl_req: null,
      rank: 0,
      max_rank: 8,
      incomplete: true,
      rerolls: 0,
      count: 1,
      challenge: "Kill X enemies with Headshots, while sliding",
      stats: [],
      attributes: [],
      unmapped: 0,
      veiled_slug: "melee_riven_mod_veiled",
    },
    {
      item_id: "",
      item_type: "/Lotus/Upgrades/Mods/Randomized/RawShotgunRandomMod",
      stage: "unrevealed",
      category: "Shotgun",
      name: "Shotgun Riven Mod",
      weapon: null,
      weapon_slug: null,
      mod_name: "",
      polarity: null,
      wfm_polarity: "madurai",
      lvl_req: null,
      rank: 0,
      max_rank: 8,
      incomplete: false,
      rerolls: 0,
      count: 3,
      challenge: null,
      stats: [],
      attributes: [],
      unmapped: 0,
      veiled_slug: "shotgun_riven_mod_veiled",
    },
  ],
  veiled: {
    "/Lotus/Upgrades/Mods/Randomized/RawRifleRandomMod": { count: 0, rank: 0, incomplete: false },
    "/Lotus/Upgrades/Mods/Randomized/RawShotgunRandomMod": { count: 3, rank: 0, incomplete: false },
  },
  // Three revealed or unlocked cards, and the Rifle and Shotgun placeholders of the market fixture, one of them owned.
  counts: { owned: 4, total: 5 },
  unrevealed: 3,
};

/** Rated when asked for, as the backend does. */
function rated(roll: SavedRiven): SavedRiven {
  const { positives, negatives } = splitSigns(parseRollStats(roll.stats_json));
  const { verdict, level, score } = analyze({ weapon: roll.weapon, positives, negatives });
  return { ...roll, verdict, level, score };
}

export const rivenFixtures = {
  get_riven_weapons: { default: () => WEAPONS, empty: () => [] } satisfies Fixture<string[]>,
  get_riven_roll_stats: { default: () => ROLL_STATS, empty: () => [] } satisfies Fixture<RollStatInfo[]>,
  reload_riven_database: { default: () => WEAPONS.length } satisfies Fixture<number>,
  analyze_riven: { alwaysDefault: true, default: analyze } satisfies Fixture<
    RivenAnalysis | null,
    { weapon: string; positives: string[]; negatives: string[] }
  >,
  get_saved_riven_rolls: { default: () => saved.map(rated), empty: () => [] } satisfies Fixture<SavedRiven[]>,
  save_riven_roll: {
    alwaysDefault: true,
    default: ({ weapon, label, statsJson }) => {
      const id = `r${String(seq++)}`;
      saved = [...saved, { id, weapon, label, stats_json: statsJson, verdict: "", level: "bad", score: 0, saved_at: "2026-11-12T12:00:00Z" }];
      return id;
    },
  } satisfies Fixture<string, { weapon: string; label: string; statsJson: string }>,
  update_saved_riven_roll: {
    alwaysDefault: true,
    default: ({ id, label, statsJson }) => {
      saved = saved.map((r) => (r.id === id ? { ...r, label, stats_json: statsJson } : r));
      return null;
    },
  } satisfies Fixture<null, { id: string; label: string; statsJson: string }>,
  delete_saved_riven_roll: {
    alwaysDefault: true,
    default: ({ id }) => {
      saved = saved.filter((r) => r.id !== id);
      return null;
    },
  } satisfies Fixture<null, { id: string }>,
  rename_saved_riven_roll: {
    alwaysDefault: true,
    default: ({ id, label }) => {
      saved = saved.map((r) => (r.id === id ? { ...r, label } : r));
      return null;
    },
  } satisfies Fixture<null, { id: string; label: string }>,
  get_rivens: {
    default: () => OWNED_RIVENS,
    empty: () => ({ rivens: [], veiled: {}, counts: { owned: 0, total: 0 }, unrevealed: 0 }),
  } satisfies Fixture<OwnedRivens>,
  wfm_create_riven_auction: {
    alwaysDefault: true,
    default: ({ params }) => {
      if (params.buyoutPrice !== null && params.buyoutPrice < params.startingPrice) {
        throw new Error("Buyout price must be at least the starting price.");
      }
      return { id: "auction-new" };
    },
  } satisfies Fixture<unknown, CommandArgs<"wfm_create_riven_auction">>,
};
