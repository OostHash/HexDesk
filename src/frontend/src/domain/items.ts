/**
 * Item details and card facts from the backend (src/backend/crates/items),
 * and the rules for showing them on a card.
 */

import type { RelicSource } from "./relics";

/** Card facts of one mod or arcane (get_card_meta). */
export type CardMeta = {
  rarity: string | null;
  polarity: string | null;
  compat: string | null;
  type_name: string;
  max_rank: number;
  augment: boolean;
  exilus: boolean;
  utility: boolean;
  /** Damage types the effect names ("Cold", "Viral"), from the game's damage-type tags. */
  damage_types: string[];
  /** The effect at the max rank, one entry per line. */
  effect: string[];
};

export type RankStats = {
  lines: string[];
  /** Rank the text was written for; null for a general description. */
  text_rank: number | null;
};

export type Drop = {
  location: string;
  variant: string | null;
  /** Percent per roll. */
  chance: number;
  rarity: string | null;
};

export type ModDetails = {
  kind: "mod";
  unique_name: string;
  name: string;
  type_name: string;
  rarity: string | null;
  polarity: string | null;
  compat: string | null;
  max_rank: number;
  /** Index = rank; negative for mods that add capacity; empty when unknown. */
  drain_by_rank: number[];
  /** Index = rank; empty when there is no text. */
  stats_by_rank: RankStats[];
  augment: boolean;
  exilus: boolean;
  utility: boolean;
  damage_types: string[];
  tradable: boolean;
  drops: Drop[];
  wiki_url: string | null;
};

export type ArcaneDetails = {
  kind: "arcane";
  unique_name: string;
  name: string;
  type_name: string;
  rarity: string | null;
  max_rank: number;
  stats_by_rank: RankStats[];
  damage_types: string[];
  tradable: boolean;
  drops: Drop[];
  wiki_url: string | null;
};

/** What crafting an item takes, from its blueprint. */
/** One part or resource of a recipe, with how many are owned. */
export type ComponentView = {
  uniqueName: string;
  /** Null for a part the catalogue lacks. */
  name: string | null;
  imageName: string | null;
  category: string | null;
  count: number;
  owned: number;
};

/** An item that takes another item to craft. */
export type UseView = {
  uniqueName: string;
  name: string;
  imageName: string | null;
  category: string;
  /** How many one build takes, its parts included. */
  count: number;
};

/** One item as the item window shows it, composed by the backend. */
export type ItemView = {
  uniqueName: string;
  details: ItemDetails | null;
  /** Copies owned. */
  owned: number;
  /** Copies by rank of an owned mod, arcane or riven. */
  copies: { total: number; by_rank: Readonly<Record<string, number>> } | null;
  /** Relics that drop the item: owned first, then unvaulted, then by name. */
  relics: RelicSource[];
  /** What crafting the item takes, with how many of each are owned. */
  components: ComponentView[];
  /** What the item is used to craft, by name. */
  usedIn: UseView[];
};

export type Crafting = {
  /** Parts and resources by unique name; the catalogue names them. */
  components: Array<{ unique_name: string; count: number }>;
  /** Credits. */
  build_price: number | null;
  /** Seconds. */
  build_time: number | null;
  /** How many one build makes; null for one. */
  build_quantity: number | null;
};

export type DamageShare = { damage_type: string; amount: number };

export type WeaponDetails = {
  kind: "weapon";
  unique_name: string;
  name: string;
  /** "Rifle", "Melee", "Arch-Gun", ... */
  type_name: string;
  description: string | null;
  mastery_req: number | null;
  polarities: string[];
  exilus_polarity: string | null;
  /** fire_rate is the attack speed for melee weapons. */
  melee: boolean;
  /** Fractions: 0.3 is 30%. */
  critical_chance: number | null;
  critical_multiplier: number | null;
  status_chance: number | null;
  fire_rate: number | null;
  magazine_size: number | null;
  /** Seconds. */
  reload_time: number | null;
  multishot: number | null;
  trigger: string | null;
  total_damage: number | null;
  /** Base damage per type, physical first. */
  damage: DamageShare[];
  /** Riven disposition, 1 to 5. */
  disposition: number | null;
  tradable: boolean;
  crafting: Crafting | null;
  wiki_url: string | null;
};

/** A warframe, necramech or archwing. */
export type FrameDetails = {
  kind: "frame";
  unique_name: string;
  name: string;
  type_name: string;
  description: string | null;
  /** Left out when WFCD's text has placeholders instead of values. */
  passive: string | null;
  mastery_req: number | null;
  health: number | null;
  shield: number | null;
  armor: number | null;
  energy: number | null;
  sprint_speed: number | null;
  /** Aura slot polarities. */
  aura: string[];
  polarities: string[];
  abilities: Array<{ name: string; description: string | null }>;
  tradable: boolean;
  crafting: Crafting | null;
  wiki_url: string | null;
};

/** A pet or a sentinel. */
export type CompanionDetails = {
  kind: "companion";
  unique_name: string;
  name: string;
  type_name: string;
  description: string | null;
  mastery_req: number | null;
  health: number | null;
  shield: number | null;
  armor: number | null;
  energy: number | null;
  polarities: string[];
  tradable: boolean;
  crafting: Crafting | null;
  wiki_url: string | null;
};

/** Any other item, such as a resource or a fish. */
export type PlainDetails = {
  kind: "item";
  unique_name: string;
  name: string;
  /** "Resource", "Fish", "Railjack Turret", ... */
  type_name: string;
  description: string | null;
  /** Where to find it, as the game's description says. */
  location: string | null;
  drops: Drop[];
  crafting: Crafting | null;
  wiki_url: string | null;
};

/** Details of one item (in get_item_view); null for items without details. */
export type ItemDetails = ModDetails | ArcaneDetails | WeaponDetails | FrameDetails | CompanionDetails | PlainDetails;

/** Mods and arcanes: the items with ranks, rarity and drop tables. */
export const isRanked = (d: ItemDetails | null): d is ModDetails | ArcaneDetails => d?.kind === "mod" || d?.kind === "arcane";

/** The highest rank; 0 for items without ranks. */
export const maxRankOf = (d: ItemDetails | null): number => (isRanked(d) ? d.max_rank : 0);

/** Where the item drops; empty for items without a drop table. */
export const dropsOf = (d: ItemDetails | null): readonly Drop[] => (isRanked(d) || d?.kind === "item" ? d.drops : []);

/** What crafting the item takes; null for mods, arcanes and items without a blueprint. */
export const craftingOf = (d: ItemDetails | null): Crafting | null => (d === null || isRanked(d) ? null : d.crafting);

/** False when the details say the item cannot be traded; plain items do not say. */
export const isTradable = (d: ItemDetails | null): boolean => d === null || d.kind === "item" || d.tradable;

/** A fraction as a percentage: 0.3 is "30%", 0.125 is "12.5%". */
export function formatPercent(fraction: number): string {
  return `${(fraction * 100).toLocaleString("en-US", { maximumFractionDigits: 1 })}%`;
}

/** A number with at most two decimals: 1.2, 15, 3.33. */
export const formatNumber = (n: number): string => n.toLocaleString("en-US", { maximumFractionDigits: 2 });

/** A build time: "3 days", "12 hours", "1 minute". */
export function formatDuration(seconds: number): string {
  const unit = (n: number, word: string) => `${formatNumber(n)} ${word}${n === 1 ? "" : "s"}`;
  if (seconds >= 86_400) return unit(seconds / 86_400, "day");
  if (seconds >= 3_600) return unit(seconds / 3_600, "hour");
  if (seconds >= 60) return unit(Math.round(seconds / 60), "minute");
  return unit(seconds, "second");
}

/** A polarity as the game names it: "madurai" is "Madurai". */
export const polarityName = (polarity: string): string => polarity.charAt(0).toUpperCase() + polarity.slice(1);

const capitalize = (s: string) => s.charAt(0).toUpperCase() + s.slice(1);

/**
 * The line under a card's name. Mods: what they fit and their polarity
 * ("Rifle · Madurai"). Arcanes: their type ("Warframe arcane"). Anything
 * else, or a mod or arcane without card facts: the category.
 */
export function cardSubline(category: string, meta: CardMeta | undefined): string {
  if (!meta) return category;
  if (category === "Arcanes") return meta.type_name ? capitalize(meta.type_name.toLowerCase()) : category;
  const parts = [meta.compat, meta.polarity ? capitalize(meta.polarity) : null].filter((p): p is string => !!p);
  if (meta.augment) parts.unshift("Augment");
  return parts.length > 0 ? parts.join(" · ") : category;
}

/** One row of the small table at the bottom of a card. */
export type CardRow = { label: string; value: string; muted?: boolean };

/** Rows a card shows before the rest collapse into "+N more". */
export const CARD_ROW_LIMIT = 4;

/** At most CARD_ROW_LIMIT rows; past that, the last row says how many are left out. */
export function limitRows(rows: readonly CardRow[]): CardRow[] {
  if (rows.length <= CARD_ROW_LIMIT) return [...rows];
  const shown = rows.slice(0, CARD_ROW_LIMIT - 1);
  const rest = rows.length - shown.length;
  return [...shown, { label: `+${String(rest)} more`, value: "", muted: true }];
}

/** Copies per owned rank, lowest rank first, with the max rank marked. */
export function rankRows(byRank: Readonly<Record<string, number>> | undefined, maxRank: number | undefined): CardRow[] {
  return Object.entries(byRank ?? {})
    .filter(([, count]) => count > 0)
    .map(([rank, count]) => ({ rank: Number(rank), count }))
    .sort((a, b) => a.rank - b.rank)
    .map(({ rank, count }) => ({
      label: rank === 0 ? "Unranked" : rank === maxRank ? `Rank ${String(rank)} (max)` : `Rank ${String(rank)}`,
      value: count.toLocaleString("en-US"),
    }));
}

/** Mastery facts of a levelled item: mastery state, required rank, Foundry. */
export function itemRows(item: { mastery_req?: number | null; masterable?: boolean | null }, mastery: number, building: boolean): CardRow[] {
  const rows: CardRow[] = [];
  const levelled = item.masterable === true || mastery > 0;
  if (levelled) rows.push({ label: "Mastery", value: mastery >= 30 ? "Mastered" : mastery > 0 ? `Rank ${String(mastery)}` : "Not levelled" });
  if (item.mastery_req != null && item.mastery_req > 0) rows.push({ label: "Requires", value: `MR ${String(item.mastery_req)}` });
  if (building) rows.push({ label: "Foundry", value: "Building" });
  return rows;
}

/** The rank the info window starts at: the highest rank you own, capped at the max rank. */
export function startRank(byRank: Readonly<Record<string, number>> | undefined, maxRank: number): number {
  const owned = Object.entries(byRank ?? {})
    .filter(([, count]) => count > 0)
    .map(([rank]) => Number(rank));
  return Math.min(maxRank, Math.max(0, ...owned));
}

/** A drop chance in percent: two decimals below 1%, otherwise at most one. */
export function formatChance(chance: number): string {
  const digits = chance < 1 ? 2 : 1;
  return `${chance.toLocaleString("en-US", { maximumFractionDigits: digits, minimumFractionDigits: 0 })}%`;
}

/** Mod capacity as shown in the game: a mod that adds capacity gets a plus sign. */
export function formatDrain(drain: number): string {
  return drain < 0 ? `+${String(-drain)}` : String(drain);
}

/** A navigator entry of Mods & Arcanes. */
export type ModGroup = { id: string; label: string; section: "all" | "mods" | "arcanes" };

/**
 * Navigator entries, grouped from WFCD's mod and arcane types in the order of
 * the game's mod filters. "mods" and "arcanes" hold every item of their kind.
 * Exilus overlaps: an exilus mod is also in its own type's entry.
 */
export const MOD_GROUPS: readonly ModGroup[] = [
  { id: "all", label: "All", section: "all" },
  { id: "mods", label: "All mods", section: "mods" },
  { id: "mod-warframe", label: "Warframe", section: "mods" },
  { id: "mod-aura", label: "Aura", section: "mods" },
  { id: "mod-exilus", label: "Exilus", section: "mods" },
  { id: "mod-primary", label: "Primary", section: "mods" },
  { id: "mod-secondary", label: "Secondary", section: "mods" },
  { id: "mod-melee", label: "Melee", section: "mods" },
  { id: "mod-stance", label: "Stance", section: "mods" },
  { id: "mod-companion", label: "Companion", section: "mods" },
  { id: "mod-archwing", label: "Archwing", section: "mods" },
  { id: "mod-archgun", label: "Arch-Gun", section: "mods" },
  { id: "mod-archmelee", label: "Arch-Melee", section: "mods" },
  { id: "mod-necramech", label: "Necramech", section: "mods" },
  { id: "mod-parazon", label: "Parazon", section: "mods" },
  { id: "mod-kdrive", label: "K-Drive", section: "mods" },
  { id: "mod-railjack", label: "Railjack", section: "mods" },
  { id: "mod-riven", label: "Rivens", section: "mods" },
  { id: "mod-other", label: "Other", section: "mods" },
  { id: "arcanes", label: "All arcanes", section: "arcanes" },
  { id: "arcane-warframe", label: "Warframe", section: "arcanes" },
  { id: "arcane-weapon", label: "Weapon", section: "arcanes" },
  { id: "arcane-operator", label: "Operator & Amp", section: "arcanes" },
  { id: "arcane-other", label: "Other", section: "arcanes" },
];

const MOD_TYPE_GROUP: Readonly<Record<string, string>> = {
  "Warframe Mod": "mod-warframe",
  "Primary Mod": "mod-primary",
  "Shotgun Mod": "mod-primary",
  "Secondary Mod": "mod-secondary",
  "Melee Mod": "mod-melee",
  "Stance Mod": "mod-stance",
  "Companion Mod": "mod-companion",
  "Archwing Mod": "mod-archwing",
  "Arch-Gun Mod": "mod-archgun",
  "Arch-Melee Mod": "mod-archmelee",
  "Necramech Mod": "mod-necramech",
  "Parazon Mod": "mod-parazon",
  "K-Drive Mod": "mod-kdrive",
  "Plexus Mod": "mod-railjack",
  "Railjack Mod": "mod-railjack",
  "Warframe Arcane": "arcane-warframe",
  "Primary Arcane": "arcane-weapon",
  "Secondary Arcane": "arcane-weapon",
  "Melee Arcane": "arcane-weapon",
  "Shotgun Arcane": "arcane-weapon",
  "Bow Arcane": "arcane-weapon",
  "Zaw Arcane": "arcane-weapon",
  "Kitgun Arcane": "arcane-weapon",
  "Operator Arcane": "arcane-operator",
  "Amp Arcane": "arcane-operator",
};

/** A catalogue item as the navigator sees it. */
type GroupItem = { category: string; unique_name: string };

/** Auras are warframe mods in WFCD; the game keeps them under this path. */
const isAura = (uniqueName: string) => uniqueName.includes("/Upgrades/Mods/Aura/");

/** Mods that fit an exilus slot. WFCD calls that "utility"; its own exilus flag covers warframe mods only. */
export const isExilusMod = (meta: CardMeta | undefined) => meta !== undefined && (meta.utility || meta.exilus);

/** The navigator entry of a mod or arcane's type; an unknown type is "Other" of its kind. */
export function modGroup(item: GroupItem, meta: CardMeta | undefined): string {
  if (isRiven(item.unique_name)) return "mod-riven";
  if (isAura(item.unique_name)) return "mod-aura";
  const group = meta ? MOD_TYPE_GROUP[meta.type_name] : undefined;
  if (group) return group;
  return item.category === "Arcanes" ? "arcane-other" : "mod-other";
}

/** Every navigator entry an item is in: "all", its kind, its type, and Exilus where it fits. */
export function modGroups(item: GroupItem, meta: CardMeta | undefined): string[] {
  const groups = ["all", item.category === "Arcanes" ? "arcanes" : "mods", modGroup(item, meta)];
  if (item.category === "Mods" && isExilusMod(meta)) groups.push("mod-exilus");
  return groups;
}

/** Whether an item belongs in a navigator entry. */
export function inModGroup(groupId: string, item: GroupItem, meta: CardMeta | undefined): boolean {
  return modGroups(item, meta).includes(groupId);
}

/** Riven mods: the game keeps every riven type under this path. */
export const isRiven = (uniqueName: string): boolean => uniqueName.includes("/Upgrades/Mods/Randomized/");

/**
 * The name a mod card shows. The catalogue names a veiled riven and an
 * unveiled one of the same type alike; veiled ones sit under ".../Randomized/Raw...".
 */
export function modDisplayName(item: { name: string; unique_name: string }): string {
  return item.unique_name.includes("/Upgrades/Mods/Randomized/Raw") ? `${item.name} (Veiled)` : item.name;
}

/** Owned, and no copy at the max rank yet. Unknown without the max rank. */
export function isIncomplete(byRank: Readonly<Record<string, number>> | undefined, maxRank: number | undefined): boolean {
  if (maxRank === undefined || maxRank === 0) return false;
  const ranks = Object.entries(byRank ?? {}).filter(([, n]) => n > 0);
  return ranks.length > 0 && !ranks.some(([r]) => Number(r) >= maxRank);
}
