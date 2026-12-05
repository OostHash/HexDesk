import type { CardMeta, ItemDetails, ModDetails, RankStats, UseView } from "../../domain/items";
import type { Fixture } from "./scenario";

/**
 * Card facts for the mods and arcanes of the inventory and market fixtures,
 * and full details for Serration (a mod) and Arcane Energize (an arcane).
 */
const mod = (compat: string, polarity: string, rarity: string, maxRank: number, typeName: string): CardMeta => ({
  rarity,
  polarity,
  compat,
  type_name: typeName,
  max_rank: maxRank,
  augment: false,
  exilus: false,
  utility: false,
  damage_types: [],
  effect: [],
});

const ARCANE = { augment: false, exilus: false, utility: false, damage_types: [], effect: [] };

const META: Record<string, CardMeta> = {
  "/Mods/Serration": mod("Rifle", "madurai", "Uncommon", 10, "Primary Mod"),
  "/Mods/Vitality": mod("Warframe", "vazarin", "Common", 10, "Warframe Mod"),
  "/Mods/BlindRage": mod("Warframe", "madurai", "Rare", 10, "Warframe Mod"),
  "/Mods/PrimedContinuity": mod("Warframe", "madurai", "Legendary", 10, "Warframe Mod"),
  "/Arcanes/Energize": { rarity: "Legendary", polarity: null, compat: null, type_name: "Warframe Arcane", max_rank: 5, ...ARCANE },
  "/Arcanes/Grace": { rarity: "Legendary", polarity: null, compat: null, type_name: "Warframe Arcane", max_rank: 5, ...ARCANE },
  // Syndicate store mods (src/frontend/src/dev/fixtures/completionist.ts), so their cards show a mod's subline and rarity.
  "/Mods/Syndicate/Meridian/Battle": mod("Hek", "madurai", "Rare", 3, "Shotgun Mod"),
  "/Mods/Syndicate/Meridian/Justice": mod("Dual Cleavers", "madurai", "Rare", 3, "Melee Mod"),
};

const perRank = (maxRank: number, text: (rank: number) => string[]): RankStats[] =>
  Array.from({ length: maxRank + 1 }, (_, rank) => ({ lines: text(rank), text_rank: rank }));

const SERRATION: ModDetails = {
  kind: "mod",
  unique_name: "/Mods/Serration",
  name: "Serration",
  type_name: "Primary Mod",
  rarity: "Uncommon",
  polarity: "madurai",
  compat: "Rifle",
  max_rank: 10,
  drain_by_rank: Array.from({ length: 11 }, (_, rank) => 4 + rank),
  stats_by_rank: perRank(10, (rank) => [`+${String(15 * (rank + 1))}% Damage`]),
  augment: false,
  exilus: false,
  utility: false,
  damage_types: [],
  tradable: true,
  drops: [
    { location: "Ceres/Hapke (Spy), Rotation C", variant: null, chance: 8.6, rarity: "Rare" },
    { location: "Earth/Cambria (Spy), Rotation C", variant: null, chance: 8.6, rarity: "Rare" },
    { location: "Kuva Scorpion", variant: null, chance: 0.22, rarity: "Rare" },
    { location: "Electric Crawler", variant: null, chance: 0.17, rarity: "Rare" },
    { location: "Scaldra Dedicant", variant: "Spectral Serration", chance: 0.1, rarity: "Rare" },
    { location: "Scaldra Eradicator", variant: "Spectral Serration", chance: 0.09, rarity: "Rare" },
  ],
  wiki_url: "https://wiki.warframe.com/w/Serration",
};

const ENERGIZE: ItemDetails = {
  kind: "arcane",
  unique_name: "/Arcanes/Energize",
  name: "Arcane Energize",
  type_name: "Warframe Arcane",
  rarity: "Legendary",
  max_rank: 5,
  stats_by_rank: perRank(5, (rank) => [
    "On Energy Pickup:",
    `60% chance to replenish ${String(25 * (rank + 1))} Energy to self and allies within 15m`,
    "15s cooldown",
    ...(rank >= 3 ? ["+1 Arcane Revive"] : []),
  ]),
  damage_types: [],
  tradable: true,
  drops: [
    { location: "Eidolon Hydrolyst (Capture)", variant: null, chance: 5, rarity: "Rare" },
    { location: "Veil Proxima/Erato (Skirmish), Rotation C", variant: null, chance: 1.41, rarity: "Rare" },
  ],
  wiki_url: "https://wiki.warframe.com/w/Arcane_Energize",
};

const SOMA: ItemDetails = {
  kind: "weapon",
  unique_name: "/Weapons/Soma",
  name: "Soma",
  type_name: "Rifle",
  description: "Few weapons are as feared as the Soma.",
  mastery_req: 6,
  polarities: ["madurai"],
  exilus_polarity: null,
  melee: false,
  critical_chance: 0.3,
  critical_multiplier: 3,
  status_chance: 0.07,
  fire_rate: 15,
  magazine_size: 100,
  reload_time: 3,
  multishot: 1,
  trigger: "Auto",
  total_damage: 12,
  damage: [
    { damage_type: "Impact", amount: 1.2 },
    { damage_type: "Puncture", amount: 4.8 },
    { damage_type: "Slash", amount: 6 },
  ],
  disposition: 2,
  tradable: false,
  crafting: {
    components: [
      { unique_name: "/Res/Ferrite", count: 500 },
      { unique_name: "/Res/OrokinCell", count: 2 },
      { unique_name: "/Unknown/SomaStock", count: 1 },
    ],
    build_price: 15_000,
    build_time: 43_200,
    build_quantity: null,
  },
  wiki_url: "https://wiki.warframe.com/w/Soma",
};

/** A realistic prime-set parent: the built weapon is not itself tradable. */
const BRATON_PRIME: ItemDetails = {
  ...SOMA,
  unique_name: "/Prime/Braton",
  name: "Braton Prime",
  wiki_url: "https://wiki.warframe.com/w/Braton_Prime",
};

const RHINO: ItemDetails = {
  kind: "frame",
  unique_name: "/Frames/Rhino",
  name: "Rhino",
  type_name: "Warframe",
  description: "Rhino is the heaviest Warframe.",
  passive: "Heavy landings knock enemies down.",
  mastery_req: 0,
  health: 365,
  shield: 270,
  armor: 190,
  energy: 100,
  sprint_speed: 0.95,
  aura: ["madurai"],
  polarities: ["vazarin", "madurai"],
  abilities: [
    { name: "Rhino Charge", description: "Charges towards an enemy." },
    { name: "Iron Skin", description: "Hardens his skin." },
  ],
  tradable: false,
  crafting: null,
  wiki_url: "https://wiki.warframe.com/w/Rhino",
};

const FERRITE: ItemDetails = {
  kind: "item",
  unique_name: "/Res/Ferrite",
  name: "Ferrite",
  type_name: "Resource",
  description: "Alloy pellets used in Grineer manufacturing.",
  location: "Mercury, Earth, Neptune, and Void",
  drops: [{ location: "Earth/E Prime (Extermination)", variant: "500X Ferrite", chance: 12.5, rarity: "Common" }],
  crafting: null,
  wiki_url: null,
};

const DETAILS: Record<string, ItemDetails> = {
  [FERRITE.unique_name]: FERRITE,
  [SERRATION.unique_name]: SERRATION,
  [ENERGIZE.unique_name]: ENERGIZE,
  [SOMA.unique_name]: SOMA,
  [BRATON_PRIME.unique_name]: BRATON_PRIME,
  [RHINO.unique_name]: RHINO,
};

export const cardMeta: Fixture<Record<string, CardMeta>> = { default: () => META, empty: () => ({}) };

/** What each item is used to craft, from the recipes above. */
export const USED_IN: Record<string, UseView[]> = {
  "/Res/Ferrite": [{ uniqueName: "/Weapons/Soma", name: "Soma", category: "Primary", count: 500 }],
};

export const itemDetails: Fixture<ItemDetails | null, { uniqueName: string }> = {
  default: ({ uniqueName }) => DETAILS[uniqueName] ?? null,
  empty: () => null,
};
