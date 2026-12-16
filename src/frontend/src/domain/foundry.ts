import type { PresetCodec } from "./filterPresets.ts";
import { conceptLabel, matchesConcept, selectionFromBooleans } from "./filterVocabulary.ts";
import type { ItemSummary } from "./inventory.ts";
import { matchSearch } from "./search.ts";

/**
 * Foundry logic.
 * Filters keep a stable shape, so saved presets stay compatible.
 */

const FOUNDRY_CATEGORY_ORDER: readonly string[] = [
  "Warframes",
  "Primary",
  "Secondary",
  "Melee",
  "Companions",
  "Archwing",
  "Operator Weapons",
  "Parts",
  "Blueprints",
  "Miscellaneous",
];

const categoryOrder = (category: string) => {
  const index = FOUNDRY_CATEGORY_ORDER.indexOf(category);
  return index === -1 ? FOUNDRY_CATEGORY_ORDER.length : index;
};

const compareCategories = (a: string, b: string) => categoryOrder(a) - categoryOrder(b) || a.localeCompare(b, "en");

/** Craftable item as get_craftable_items returns it. */
/** A craftable item with what the player owns of it (get_craftable_items). */
export type FoundryItem = ItemSummary & {
  /** Set for items acquired in-game rather than built. */
  source_type?: string | null;
  /** What the item is converted from instead of built ("Kuva Lich", "Tenet Sister"); null for an item built in the Foundry. */
  converted_from: string | null;
  /** Forma or Kuva, which "Count Forma/Kuva as owned" treats as owned. */
  forma_or_kuva: boolean;
};

/** How far the player is with one part of a recipe tree. */
export type RecipeTreeStatus = "owned" | "craftable" | "partial" | "missing";

/** Whether a direct part, or else its blueprint, is owned. */
export type ComponentStatus = "part" | "blueprint" | "none";

/** One part of a recipe with what the player owns of it (get_recipes_bulk). A part listed twice arrives as one. */
export type RecipeComponent = {
  unique_name: string;
  name: string;
  count: number;
  result_count: number;
  /** Owned, as a part to build with; 0 for a subsumed warframe. */
  owned: number;
  /** Every relic that drops the part. */
  relics: string[];
  /** The relics that drop the part that the player owns, in any refinement. */
  owned_relics: string[];
  status: RecipeTreeStatus;
  part: ComponentStatus;
  components: RecipeComponent[];
};

/** One thing a recipe takes, with how much is owned and still short. */
export type Need = { unique_name: string; name: string; needed: number; owned: number; short: number };

export type TrackedStatus = "owned" | "ready" | "covered" | "none";

/** An item's recipe with what the player still needs (get_recipes_bulk). */
export type Recipe = {
  components: RecipeComponent[];
  /** Not owned yet and every direct part is there. */
  ready: boolean;
  /** Everything short across the whole tree, A–Z. */
  shopping: Need[];
  /** What the item takes when tracked, A–Z. */
  tracked: Need[];
  tracked_status: TrackedStatus;
};

export type FoundryFilters = {
  search: string;
  activeCat: string;
  filterPrime: boolean;
  filterNonPrime: boolean;
  filterVaulted: boolean;
  filterUnvaulted: boolean;
  filterMastered: boolean;
  filterUnmastered: boolean;
  filterOwned: boolean;
  filterUnowned: boolean;
  filterComplete: boolean;
  filterIncomplete: boolean;
  filterReady: boolean;
  /** Only items a Foundry job is building. */
  filterBuilding: boolean;
  filterNotBuilding: boolean;
  filterTradeable: boolean;
  filterUntradeable: boolean;
  /** Syndicate stores to include; empty includes every store. */
  filterSyndicates: readonly string[];
  /** Required mastery ranks to show; empty includes every item. */
  filterMasteryRanks: readonly number[];
  filterLvlCap: boolean;
  ignoreFormaKuva: boolean;
};

export const DEFAULT_FOUNDRY_FILTERS: FoundryFilters = {
  search: "",
  activeCat: "All",
  filterPrime: false,
  filterNonPrime: false,
  filterVaulted: false,
  filterUnvaulted: false,
  filterMastered: false,
  filterUnmastered: false,
  filterOwned: false,
  filterUnowned: false,
  filterComplete: false,
  filterIncomplete: false,
  filterReady: false,
  filterBuilding: false,
  filterNotBuilding: false,
  filterTradeable: false,
  filterUntradeable: false,
  filterSyndicates: [],
  filterMasteryRanks: [],
  filterLvlCap: false,
  ignoreFormaKuva: false,
};

export const PAGE_SIZES = [30, 60, 100] as const;
export type PageSize = (typeof PAGE_SIZES)[number];
export const pageSizeFrom = (v: unknown): PageSize => ((PAGE_SIZES as readonly unknown[]).includes(v) ? (v as PageSize) : 30);

/** Filters except "Ready", which needs recipes (see `applyReadyFilter`). */
export function filterItems(items: readonly FoundryItem[], f: FoundryFilters): FoundryItem[] {
  return items.filter((i) => {
    if (f.activeCat !== "All" && i.category !== f.activeCat) return false;
    if (!foundrySearchMatch(i, f.search).matched) return false;
    if (!matchesConcept(selectionFromBooleans(f.filterPrime, f.filterNonPrime), i.prime)) return false;
    if (!matchesConcept(selectionFromBooleans(f.filterVaulted, f.filterUnvaulted), i.vaulted)) return false;
    if (!matchesConcept(selectionFromBooleans(f.filterMastered, f.filterUnmastered), i.masterable === true ? i.mastered : null)) return false;
    const owned = (f.ignoreFormaKuva && i.forma_or_kuva) || i.owned > 0;
    if (!matchesConcept(selectionFromBooleans(f.filterOwned, f.filterUnowned), owned)) return false;
    const complete = (f.ignoreFormaKuva && i.forma_or_kuva) || i.collected;
    if (!matchesConcept(selectionFromBooleans(f.filterComplete, f.filterIncomplete), complete)) return false;
    if (!matchesConcept(selectionFromBooleans(f.filterTradeable, f.filterUntradeable), i.tradeable)) return false;
    if (f.filterSyndicates.length > 0 && !f.filterSyndicates.some((store) => i.syndicates.includes(store))) return false;
    if (f.filterMasteryRanks.length > 0 && (i.mastery_req == null || !f.filterMasteryRanks.includes(i.mastery_req))) return false;
    if (f.filterLvlCap && !(i.max_level_cap != null && i.max_level_cap > 30)) return false;
    return true;
  });
}

/** Search fields shared by Foundry filtering and its match explanation. */
export const foundrySearchMatch = (item: FoundryItem, search: string) =>
  matchSearch(search, [
    { label: "Name", values: [item.name], primary: true },
    { label: "Category", values: [item.category] },
    { label: "Syndicate", values: item.syndicates },
    { label: "Relic", values: item.relics },
  ]);

export function applyReadyFilter(items: readonly FoundryItem[], f: FoundryFilters, recipes: ReadonlyMap<string, Recipe>): FoundryItem[] {
  if (!f.filterReady) return [...items];
  return items.filter((i) => recipes.get(i.unique_name)?.ready === true);
}

// ── Status pills (Foundry screen) ────────────────────────────────────────────

/** One status at a time, like the in-game Foundry tabs. */
export type FoundryStatus = "all" | "building" | "ready" | "missing" | "unmastered";

export const FOUNDRY_STATUSES: ReadonlyArray<{ id: FoundryStatus; label: string }> = [
  { id: "all", label: "All" },
  { id: "building", label: conceptLabel("building") },
  { id: "ready", label: "Ready to build" },
  { id: "missing", label: conceptLabel("owned", "negative") },
  { id: "unmastered", label: conceptLabel("mastered", "negative") },
];

/** The pill that matches the filters; "all" when none of the status flags is set. */
export function statusOf(f: FoundryFilters): FoundryStatus {
  if (f.filterBuilding) return "building";
  if (f.filterReady) return "ready";
  if (f.filterUnowned) return "missing";
  if (f.filterUnmastered) return "unmastered";
  return "all";
}

/** Sets one status flag and clears the others (Owned and Mastered contradict them). */
export function withStatus(f: FoundryFilters, status: FoundryStatus): FoundryFilters {
  return {
    ...f,
    filterReady: status === "ready",
    filterBuilding: status === "building",
    filterNotBuilding: status === "building" ? false : f.filterNotBuilding,
    filterUnowned: status === "missing",
    filterOwned: status === "missing" ? false : f.filterOwned,
    filterUnmastered: status === "unmastered",
    filterMastered: status === "unmastered" ? false : f.filterMastered,
  };
}

// ── Sorting (Foundry screen) ─────────────────────────────────────────────────

/** Sort orders of the Foundry list. Not part of the filters, so saved presets keep their shape. */
export type FoundrySort = "name-asc" | "name-desc" | "unmastered" | "missing" | "category";

export const FOUNDRY_SORTS: ReadonlyArray<{ id: FoundrySort; label: string }> = [
  { id: "name-asc", label: "Name, A–Z" },
  { id: "name-desc", label: "Name, Z–A" },
  { id: "unmastered", label: "Unmastered first" },
  { id: "missing", label: "Not owned first" },
  { id: "category", label: "Category" },
];

export const DEFAULT_FOUNDRY_SORT: FoundrySort = "name-asc";

export const foundrySortFrom = (v: unknown): FoundrySort => (FOUNDRY_SORTS.some((s) => s.id === v) ? (v as FoundrySort) : DEFAULT_FOUNDRY_SORT);

const byName = (a: FoundryItem, b: FoundryItem) => a.name.localeCompare(b.name, "en");

/** Unmastered masterable items, then mastered ones, then items without mastery. */
const masteryRankOf = (item: FoundryItem) => (!item.masterable ? 2 : item.mastered ? 1 : 0);

/** A sorted copy; ties are broken by name so the order is stable across inventory updates. */
export function sortItems(items: readonly FoundryItem[], sort: FoundrySort): FoundryItem[] {
  if (sort === "category") return [...items].sort((a, b) => compareCategories(a.category, b.category) || byName(a, b));
  const key = (item: FoundryItem): number => {
    switch (sort) {
      case "unmastered":
        return masteryRankOf(item);
      case "missing":
        return item.owned > 0 ? 1 : 0;
      default:
        return 0;
    }
  };
  const sorted = [...items].sort((a, b) => key(a) - key(b) || byName(a, b));
  return sort === "name-desc" ? sorted.reverse() : sorted;
}

/** Items being built (`get_building_items`), when the Building status is on; otherwise all of them. */
export function applyBuildingFilter(items: readonly FoundryItem[], f: FoundryFilters, building: ReadonlySet<string>): FoundryItem[] {
  const selected = selectionFromBooleans(f.filterBuilding, f.filterNotBuilding);
  return items.filter((i) => matchesConcept(selected, building.has(i.unique_name)));
}

/** Collected and total items of one category (get_foundry_progress). */
export type Progress = { done: number; total: number };

/** Categories with items in the Foundry catalogue, in navigator order. */
export function foundryCategories(progress: Readonly<Record<string, Progress>>): string[] {
  return Object.entries(progress)
    .filter(([category, count]) => category !== DEFAULT_FOUNDRY_FILTERS.activeCat && count.total > 0)
    .map(([category]) => category)
    .sort(compareCategories);
}

export const percent = (p: Progress) => (p.total === 0 ? 0 : Math.floor((p.done / p.total) * 100));

/** Search and the level-cap filter span all categories. Picking a category clears the search. */
export function patchFilters(f: FoundryFilters, patch: Partial<FoundryFilters>): FoundryFilters {
  const next = { ...f, ...patch };
  if (patch.search !== undefined && patch.search !== "") next.activeCat = "All";
  if (patch.activeCat !== undefined) next.search = "";
  if (patch.filterLvlCap) next.activeCat = "All";
  return next;
}

// ── Recipe tree ─────────────────────────────────────────────────────────────

export type RecipeTreeNode = {
  key: string;
  uniqueName: string;
  label: string;
  owned: number;
  needed: number;
  status: RecipeTreeStatus;
  children?: RecipeTreeNode[];
};

/** The recipe as tree nodes with a key per path. Counts are per craft. */
export function recipeTree(recipe: readonly RecipeComponent[], parentKey = ""): RecipeTreeNode[] {
  return recipe.map((c) => {
    const key = `${parentKey}/${c.unique_name}`;
    const children = c.components.length > 0 ? recipeTree(c.components, key) : undefined;
    return { key, uniqueName: c.unique_name, label: c.name, owned: c.owned, needed: c.count, status: c.status, ...(children ? { children } : {}) };
  });
}

/** Keys open by default: nodes that are short, up to depth 3. */
export function defaultExpanded(nodes: readonly RecipeTreeNode[], depth = 0): string[] {
  if (depth >= 3) return [];
  return nodes.flatMap((n) => (n.children && n.status !== "owned" ? [n.key, ...defaultExpanded(n.children, depth + 1)] : []));
}

/** Direct wiki page, like the current Foundry (not the search link Inventory uses). */
export function foundryWikiUrl(name: string): string {
  return `https://wiki.warframe.com/w/${name.replace(" Blueprint", "").replace(/\s+/g, "_")}`;
}

// ── Archon Shards ───────────────────────────────────────────────────────────

/** One socketed Archon Shard, as the backend decodes it (`src/backend/crates/player/src/upgrades.rs`). */
export type ArchonShard = { type: string; tauforged: boolean; boost: string | null };

/** The Archon Shards and Forma of every item by uniqueName (get_item_upgrades and inventory-update). */
export type ItemUpgrades = {
  socketed_shards: Readonly<Record<string, readonly ArchonShard[]>>;
  forma_counts: Readonly<Record<string, number>>;
};

export const shardLabel = (s: ArchonShard) => `${s.tauforged ? "Tauforged " : ""}${s.type}${s.boost ? ` · ${s.boost}` : ""}`;

// ── Presets ─────────────────────────────────────────────────────────────────

const isRecord = (v: unknown): v is Record<string, unknown> => typeof v === "object" && v !== null && !Array.isArray(v);
const BOOL_KEYS = [
  "filterPrime",
  "filterNonPrime",
  "filterVaulted",
  "filterUnvaulted",
  "filterMastered",
  "filterUnmastered",
  "filterOwned",
  "filterUnowned",
  "filterReady",
  "filterLvlCap",
  "ignoreFormaKuva",
] as const;

/** Presets save the filters and keep the open category when applied. */
export function foundryPresetCodec(activeCat: string): PresetCodec<FoundryFilters> {
  return {
    module: "foundry",
    decode: (v) => {
      if (!isRecord(v) || typeof v.search !== "string" || BOOL_KEYS.some((k) => typeof v[k] !== "boolean")) return null;
      const out = { ...DEFAULT_FOUNDRY_FILTERS, search: v.search, activeCat };
      for (const k of BOOL_KEYS) out[k] = v[k] === true;
      // Presets saved before Building was a filter do not have it: they are off.
      out.filterBuilding = v.filterBuilding === true;
      out.filterNotBuilding = v.filterNotBuilding === true;
      out.filterComplete = v.filterComplete === true;
      out.filterIncomplete = v.filterIncomplete === true;
      out.filterTradeable = v.filterTradeable === true;
      out.filterUntradeable = v.filterUntradeable === true;
      out.filterSyndicates =
        Array.isArray(v.filterSyndicates) && v.filterSyndicates.every((store) => typeof store === "string") ? v.filterSyndicates : [];
      if (v.filterMasteryRanks !== undefined) {
        const ranks = v.filterMasteryRanks;
        if (!Array.isArray(ranks) || !ranks.every((rank) => typeof rank === "number" && Number.isSafeInteger(rank) && rank >= 0)) return null;
        out.filterMasteryRanks = [...new Set(ranks)].sort((a, b) => a - b);
      }
      return out;
    },
    encode: (f) => {
      const stored: Partial<FoundryFilters> = { ...f };
      delete stored.activeCat;
      return stored;
    },
  };
}
