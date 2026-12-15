import type { CommandArgs, CommandName, CommandResult } from "../../api/commands";
import { resolveFixture, type Fixture, type Scenario } from "./scenario";
import { CONSUMED_SUITS, MASTERY, OWNED_QUANTITIES, researchLabStores, syndicateStores, type RawSyndicateStore } from "./completionist";
import { allItems, primeSets, RELIC_MASTERY, RELIC_QUANTITIES, relicList, wfmItems, wfmPrices } from "./relics";
import {
  FOUNDRY_FORMA,
  FOUNDRY_ITEMS,
  FOUNDRY_MASTERY,
  FOUNDRY_QUANTITIES,
  FOUNDRY_RECIPES,
  FOUNDRY_RELICS,
  FOUNDRY_SHARDS,
  RELIC_DROPS,
  type RawPart,
} from "./foundry";
import { createOrder, itemInfo, itemMarket, MARKET_ITEMS, MARKET_PRICES, MARKET_QUANTITIES, MARKET_WFM_ITEMS, noResult } from "./market";
import { rivenFixtures } from "./rivens";
import { statisticsFixtures } from "./statistics";
import { tradingFixtures } from "./trading";
import { changeLog, INVENTORY_ITEMS, INVENTORY_MASTERY, INVENTORY_QUANTITIES, itemListStatus, itemPrices, MOD_COUNTS } from "./inventory";
import { appFixtures } from "./app";
import { cardMeta, itemDetails, USED_IN } from "./items";
import { overlayFixtures } from "./overlays";
import { debugFixtures } from "./debug";
import { currentMockSettings, loadSettings, ocrModelStatus, redownloadOcrModels, removeOcrModels, saveSettings, setOcrModels } from "./settings";
import { vendorStores } from "./vendors";
import { activityRewards, bountyRewards, circuit, giftAlerts, invasionRewards, nightwaveProgress, nightwaveStanding, worldstate } from "./worldstate";
import { FISSURE_TIERS, watchesFrom, type FissureRelics, type WatchedFissure } from "../../domain/fissures";
import { modInfo } from "./modInfo";
import type { FissureVariant, WsFissure, WsStorm } from "../../domain/worldstate.types";
import {
  REFINEMENTS,
  type DropRates,
  type DropReward,
  type MetricValue,
  type Refinement,
  type RelicDrop,
  type RelicSource,
  type RelicValue,
} from "../../domain/relics";
import type { RankProgress, StoreStanding, SyndicateItem, SyndicateStore } from "../../domain/completionist";
import type { FoundryView, ItemView } from "../../domain/items";
import type { ItemSummary, RecentChange, SellFromTable } from "../../domain/inventory";
import type { Need, Recipe, RecipeComponent } from "../../domain/foundry";
import type { CatalogItem } from "../../domain/relics";
import type { MarketEntry, PartValue, PrimeSet, SetCounts, SetValue } from "../../domain/market";

type Fixtures = { [C in CommandName]: Fixture<CommandResult<C>, CommandArgs<C>> };

const QUANTITIES: Readonly<Record<string, number>> = {
  "/Mods/PrimedContinuity": 1,
  "/Warframes/MagPrime": 1,
  ...OWNED_QUANTITIES,
  ...RELIC_QUANTITIES,
  ...INVENTORY_QUANTITIES,
  ...FOUNDRY_QUANTITIES,
  ...MARKET_QUANTITIES,
};

const CATALOGUE = () => [...allItems.default(undefined), ...INVENTORY_ITEMS, ...FOUNDRY_RELICS, ...MARKET_ITEMS];

/** The backend finds market items by game path; the fixtures have none, so they match by name here. */
function marketEntries(): Record<string, MarketEntry> {
  const listed = new Map(
    [...wfmItems.default(undefined), ...MARKET_WFM_ITEMS].map((w) => [w.item_name, { id: w.id, slug: w.url_name, name: w.item_name }]),
  );
  return Object.fromEntries(
    CATALOGUE().flatMap((i) => {
      const entry = { item: listed.get(i.name) ?? null, set: listed.get(`${i.name} Set`) ?? null };
      return entry.item || entry.set ? [[i.unique_name, entry]] : [];
    }),
  );
}

const MASTERY_ALL: Record<string, number> = { ...MASTERY, ...RELIC_MASTERY, ...INVENTORY_MASTERY, ...FOUNDRY_MASTERY };

/** The backend lists one of a display name the player owns none of. */
function listed(items: ItemSummary[]): ItemSummary[] {
  const ownedNames = new Set(items.filter((i) => i.owned > 0).map((i) => i.name.toLowerCase()));
  const seen = new Set<string>();
  return items.filter((item) => {
    if (item.name === "Blueprint") return false;
    const name = item.name.toLowerCase();
    if (ownedNames.has(name)) return item.owned > 0;
    if (seen.has(name)) return false;
    seen.add(name);
    return true;
  });
}

/** The backend joins the list with ownership and market slugs; here the other fixtures do. */
function itemSummaries(): ItemSummary[] {
  return summarize(CATALOGUE());
}

/** The backend lists one of a display name the player owns none of. */
function listedItemSummaries(): ItemSummary[] {
  return listed(itemSummaries());
}

/** The backend counts the listed items; here the summaries do. */
function inventoryCounts() {
  const owned: Record<string, number> = { all: 0 };
  const total: Record<string, number> = { all: 0 };
  const ranks = new Set<number>();
  for (const item of listedItemSummaries()) {
    total[item.category] = (total[item.category] ?? 0) + 1;
    total.all = (total.all ?? 0) + 1;
    if (item.owned > 0) {
      owned[item.category] = (owned[item.category] ?? 0) + 1;
      owned.all = (owned.all ?? 0) + 1;
    }
    for (const [rank, count] of Object.entries(item.copies?.by_rank ?? {})) if (Number(rank) > 0 && count > 0) ranks.add(Number(rank));
  }
  return { owned, total, ranks: [...ranks].sort((a, b) => a - b) };
}

/** The backend counts the Mods & Arcanes groups; here the summaries' mod info does. */
function modGroupCounts() {
  const owned: Record<string, number> = {};
  const total: Record<string, number> = {};
  for (const item of itemSummaries()) {
    for (const group of item.mod_info?.groups ?? []) {
      total[group] = (total[group] ?? 0) + 1;
      if (item.owned > 0) owned[group] = (owned[group] ?? 0) + 1;
    }
  }
  return { owned, total };
}

/** The backend's Foundry rules (src/backend/crates/data/src/foundry.rs) on the fixture items. */
function craftableItems() {
  const convertedFrom = (name: string) => (name.startsWith("Kuva ") ? "Kuva Lich" : name.startsWith("Tenet ") ? "Tenet Sister" : null);
  const formaOrKuva = (name: string) => name.includes("Forma") || name === "Kuva";
  return summarize(FOUNDRY_ITEMS).map((item) => ({ ...item, converted_from: convertedFrom(item.name), forma_or_kuva: formaOrKuva(item.name) }));
}

function foundryProgress(): Record<string, { done: number; total: number }> {
  const out: Record<string, { done: number; total: number }> = { All: { done: 0, total: 0 } };
  for (const item of summarize(FOUNDRY_ITEMS)) {
    for (const key of ["All", item.category]) {
      const p = (out[key] ??= { done: 0, total: 0 });
      p.total += 1;
      if (item.collected) p.done += 1;
    }
  }
  return out;
}

function buildingItems(jobs: readonly string[]): string[] {
  const built = Object.entries(FOUNDRY_RECIPES)
    .filter(([, parts]) => parts.some((p) => p.unique_name.endsWith("Blueprint") && jobs.includes(p.unique_name)))
    .map(([id]) => id);
  return [...new Set([...jobs, ...built])];
}

function summarize<T extends CatalogItem>(items: readonly T[]): Array<T & ItemSummary> {
  const mastery = MASTERY_ALL;
  const market = marketEntries();
  const levelable = new Set(["Warframes", "Primary", "Secondary", "Melee", "Companions", "Archwing", "Operator Weapons"]);
  const meta = cardMeta.default(undefined);
  const prices = itemPrices.default(undefined);
  return items.map((item) => {
    const id = item.unique_name;
    const copies = MOD_COUNTS[id];
    const subsumed = CONSUMED_SUITS.includes(id);
    const slug = market[id]?.item?.slug ?? null;
    // The backend's rules for these (`hexdesk-data`), on the fixture items.
    const listed = item as T & { tradeable_wfm?: boolean | null };
    const modLike = item.category === "Mods" || item.category === "Arcanes";
    const owned = subsumed ? 0 : Math.max(QUANTITIES[id] ?? 0, copies?.total ?? 0);
    const rank = mastery[id] ?? 0;
    const cap = item.max_level_cap != null && item.max_level_cap > 0 ? item.max_level_cap : levelable.has(item.category) ? 30 : null;
    const mastered = cap !== null && rank >= cap;
    const owns = copies && copies.total > 0 ? { total: copies.total, by_rank: copies.by_rank } : null;
    const info = modInfo({ ...item, copies: owns }, meta[id]);
    const syndicates = syndicateStores
      .default(undefined)
      .filter((store) => store.items.some((offer) => offer.unique_name === id || offer.result_unique === id))
      .map((store) => store.name)
      .sort();
    const relicName = new Map(
      relicViews().flatMap((relic) => relic.refinements.flatMap((refinement) => (refinement ? [[refinement, relic.fullName] as const] : []))),
    );
    const relics = (RELIC_DROPS[id] ?? []).flatMap((relic) => relicName.get(relic) ?? []).sort();
    return {
      ...item,
      owned,
      mastery: rank,
      subsumed,
      copies: owns,
      market_slug: slug,
      prime: item.name.includes("Prime") || (item.vaulted ?? null) !== null,
      tradeable: listed.tradeable_wfm ?? (slug !== null || (item.ducats ?? 0) > 0 || modLike),
      mastered,
      collected: item.masterable === true ? mastered : owned > 0,
      syndicates,
      relics,
      ...(info ? { mod_info: info } : {}),
      plat: prices[id] ?? null,
      ducats_per_plat: item.ducats != null && item.ducats > 0 && prices[id] != null && prices[id] > 0 ? item.ducats / prices[id] : null,
    };
  });
}

const REFINEMENT_SUFFIXES = ["Bronze", "Silver", "Gold", "Platinum"];

/** The backend adds the refinements owned and what is owned of each reward; here the other fixtures do. */
function relicViews(): RelicDrop[] {
  const qty = (id: string | null) => (id ? (QUANTITIES[id] ?? 0) : 0);
  return relicList.default(undefined).map((relic) => {
    const [intact, exceptional, flawless, radiant] = [0, 1, 2, 3].map((i) => qty(relic.refinements[i] ?? null)) as [number, number, number, number];
    const rewards = relic.rewards.map((r) => {
      const parentComplete = r.parent !== null && (qty(r.parent) > 0 || (MASTERY_ALL[r.parent] ?? 0) >= 30);
      const formaOrKuva = r.itemName.includes("Forma") || r.itemName === "Kuva";
      return { ...r, owned: qty(r.uniqueName) > 0 || qty(r.builds) > 0, parentComplete, completeIgnoringFormaKuva: parentComplete || formaOrKuva };
    });
    const all = (done: (r: (typeof rewards)[number]) => boolean) => rewards.length > 0 && rewards.every((r) => r.owned || done(r));
    return {
      ...relic,
      rewards,
      owned: { intact, exceptional, flawless, radiant, total: intact + exceptional + flawless + radiant },
      complete: all((r) => r.parentComplete),
      completeIgnoringFormaKuva: all((r) => r.completeIgnoringFormaKuva),
    };
  });
}

/** The chances the game rolls relic rewards with, as get_drop_rates gives them. */
const DROP_RATES: DropRates = {
  intact: { Common: 0.2533, Uncommon: 0.11, Rare: 0.02 },
  exceptional: { Common: 0.2333, Uncommon: 0.13, Rare: 0.04 },
  flawless: { Common: 0.2, Uncommon: 0.17, Rare: 0.06 },
  radiant: { Common: 0.1667, Uncommon: 0.2, Rare: 0.1 },
};

/**
 * What every mock relic is worth. The backend works this out (`hexdesk-data`);
 * the mock follows the same steps so the Planner shows real-looking values.
 */
function mockRelicValues(): Record<string, RelicValue> {
  const prices = itemPrices.default(undefined);
  // Each player draws one reward; the chance the best is worth at most v is (chance of rewards worth at most v)^squad.
  const best = (values: readonly number[], probs: readonly number[], squad: number) => {
    const order = values.map((v, i) => ({ v, p: probs[i] ?? 0 })).sort((a, b) => a.v - b.v);
    let below = 0;
    return order.reduce((ev, { v, p }) => {
      const prev = below;
      below += p;
      return ev + v * (below ** squad - prev ** squad);
    }, 0);
  };
  const metric = (rewards: readonly DropReward[], values: number[]): MetricValue => {
    const squads = [1, 2, 3, 4].map((squad) => {
      const ev = Object.fromEntries(
        REFINEMENTS.map((r) => [
          r,
          best(
            values,
            rewards.map((w) => DROP_RATES[r][w.rarity]),
            squad,
          ),
        ]),
      ) as Record<Refinement, number>;
      const top = REFINEMENTS.reduce<Refinement>((b, r) => (ev[r] > ev[b] ? r : b), "intact");
      return { ev, best: top, gain: ev.radiant - ev.intact };
    }) as MetricValue["squads"];
    const intactAverage = rewards.reduce((sum, w, i) => sum + (values[i] ?? 0) * DROP_RATES.intact[w.rarity], 0);
    return { rewards: values, intact_average: intactAverage, squads };
  };
  return Object.fromEntries(
    relicViews().map((relic) => [
      relic.uniqueName,
      {
        plat: metric(
          relic.rewards,
          relic.rewards.map((r) => prices[r.uniqueName] ?? 0),
        ),
        ducat: metric(
          relic.rewards,
          relic.rewards.map((r) => r.ducats ?? 0),
        ),
      },
    ]),
  );
}

/**
 * The ranks of the fixture stores, lowest first, as the backend lists them
 * (`STORE_RANKS` in src/backend/crates/data/src/stores.rs).
 */
const FIXTURE_RANKS: Readonly<Record<string, readonly string[]>> = {
  "Steel Meridian": ["Brave", "Valiant", "Defender", "Protector", "General"],
  "Arbiters of Hexis": ["Principled", "Authentic", "Lawful", "Crusader", "Maxim"],
  "Tenno Lab": ["Warframes", "Archwing", "Parts", "Primary", "Secondary", "Melee", "Resources", "Misc", "Blueprints"],
};

/** The backend's merchant, rank and rank numbers of a store item (`with_ranks`). */
function ranked(store: string, tier: string, lab: boolean) {
  const m = /^\((.+?)\),\s*(.+)$/.exec(tier);
  const merchant = m?.[1] ?? null;
  const rank = m?.[2] ?? tier;
  const ranks = FIXTURE_RANKS[store] ?? [];
  const i = ranks.indexOf(rank);
  const order = i === -1 ? null : i;
  const number = order === null || lab ? null : ranks[0] === "Neutral" ? order : order + 1;
  return { merchant, rank, rank_order: order, rank_number: number };
}

/** The backend's `can_buy` (`src/backend/crates/data/src/stores.rs`): rank and standing must both allow it. */
function canBuy(standing: StoreStanding | undefined, price: number | null, rank: { rank: string; rank_number: number | null }): boolean | null {
  if (!standing || price === null) return null;
  if (rank.rank === "") return standing.standing >= price;
  if (rank.rank_number === null) return null;
  return standing.rank >= rank.rank_number && standing.standing >= price;
}

/** The backend works out each store item's status; here from the fixture quantities. */
function withStatus(stores: readonly RawSyndicateStore[]): SyndicateStore[] {
  const qty = (id: string, fallback: number) => QUANTITIES[id] ?? fallback;
  const subsumed = (id: string) => CONSUMED_SUITS.includes(id);
  return stores.map((store) => {
    const items = store.items.map((item): SyndicateItem => {
      const owned = qty(item.unique_name, item.owned);
      const result = item.result_unique;
      const status: SyndicateItem["status"] = result
        ? subsumed(result)
          ? "subsumed"
          : qty(result, item.result_owned) > 0
            ? "complete"
            : owned > 0
              ? "blueprint"
              : "none"
        : subsumed(item.unique_name)
          ? "subsumed"
          : owned > 0
            ? "complete"
            : "none";
      const resultOwned = result ? qty(result, item.result_owned) : 0;
      const rank = ranked(store.name, item.tier, store.name.endsWith("Lab"));
      return { ...item, owned, result_owned: resultOwned, status, ...rank, can_buy: canBuy(store.standing, item.standing, rank) };
    });
    // The backend counts the complete items of each store, per merchant and per rank.
    const merchantNames = [...new Set(items.flatMap((i) => (i.merchant === null ? [] : [i.merchant])))];
    return {
      ...store,
      standing: store.standing ?? null,
      items,
      ...progress(items),
      merchants: merchantNames.map((key) => ({ key, ...progress(items.filter((i) => i.merchant === key)) })),
      ranks: [null, ...merchantNames].flatMap((merchant) => rankProgress(items, merchant)),
    };
  });
}

function progress(items: readonly SyndicateItem[]): { complete: number; total: number } {
  return { complete: items.filter((i) => i.status === "complete").length, total: items.length };
}

function rankProgress(items: readonly SyndicateItem[], merchant: string | null): RankProgress[] {
  const mine = items.filter((i) => merchant === null || i.merchant === merchant);
  const ranks = [...new Map(mine.map((i) => [i.rank, i])).values()];
  return ranks
    .sort((a, b) => (a.rank_order ?? Number.MAX_SAFE_INTEGER) - (b.rank_order ?? Number.MAX_SAFE_INTEGER))
    .map((first) => ({ merchant, rank: first.rank, rank_number: first.rank_number, ...progress(mine.filter((i) => i.rank === first.rank)) }));
}

/**
 * The relics that drop `uniqueName`, in the backend's order (`relic_sources`
 * in src/backend/crates/data/src/view.rs): owned first, then unvaulted, then
 * by name.
 */
function relicSources(uniqueName: string, drops: readonly RelicDrop[]): RelicSource[] {
  const sources: RelicSource[] = [];
  for (const relic of drops) {
    const reward = relic.rewards.find((r) => r.uniqueName === uniqueName);
    if (!reward) continue;
    sources.push({ relic, rarity: reward.rarity, owned: relic.owned, vaulted: relic.vaulted });
  }
  return sources.sort(
    (a, b) =>
      Number(b.owned.total > 0) - Number(a.owned.total > 0) ||
      Number(a.vaulted === true) - Number(b.vaulted === true) ||
      a.relic.fullName.localeCompare(b.relic.fullName),
  );
}

/** The backend adds what is owned and the relics that drop each part; here the other fixtures do. */
function recipeNodes(parts: readonly RawPart[]): RecipeComponent[] {
  const names = new Map(
    CATALOGUE()
      .filter((i) => i.category === "Relics")
      .map((i) => [i.unique_name, i.name]),
  );
  const name = (relic: string) => names.get(relic) ?? relic.split("/").pop() ?? relic;
  const usable = (id: string) => (CONSUMED_SUITS.includes(id) ? 0 : (QUANTITIES[id] ?? 0));
  return parts.map((p) => {
    const drops = RELIC_DROPS[p.unique_name] ?? [];
    const owned = drops.flatMap((relic) => {
      const base = relic.replace(/(Bronze|Silver|Gold|Platinum)$/, "");
      const refinement = REFINEMENT_SUFFIXES.find((r) => usable(`${base}${r}`) > 0);
      return refinement ? [names.get(`${base}${refinement}`) ?? name(relic)] : [];
    });
    const have = usable(p.unique_name);
    const components = recipeNodes(p.components);
    const enough = have >= Math.max(1, p.count);
    return {
      ...p,
      owned: have,
      relics: [...new Set(drops.map(name))],
      owned_relics: [...new Set(owned)],
      status: enough ? "owned" : have > 0 ? "partial" : "missing",
      part: enough ? "part" : (components[0]?.owned ?? 0) > 0 ? "blueprint" : "none",
      components,
    };
  });
}

/**
 * The backend works out what a recipe still needs (`hexdesk-data`); for the
 * mock UI a flat list of every part with its count is close enough.
 */
function recipeOf(uniqueName: string): Recipe {
  const components = recipeNodes(FOUNDRY_RECIPES[uniqueName] ?? []);
  const flat = (nodes: readonly RecipeComponent[]): Need[] =>
    nodes.flatMap((n) => [
      { unique_name: n.unique_name, name: n.name, needed: n.count, owned: n.owned, short: Math.max(0, n.count - n.owned) },
      ...flat(n.components),
    ]);
  const needs = flat(components).sort((a, b) => a.name.localeCompare(b.name));
  const owned = (QUANTITIES[uniqueName] ?? 0) > 0;
  const ready = !owned && components.length > 0 && components.every((c) => c.status === "owned");
  return {
    components,
    ready,
    shopping: needs.filter((n) => n.short > 0),
    tracked: needs,
    tracked_status: owned ? "owned" : ready ? "ready" : "none",
  };
}

/** The backend composes the view from the catalogue and ownership; here from the other fixtures. */
function itemView(uniqueName: string): ItemView {
  const details = itemDetails.default({ uniqueName });
  const catalog = CATALOGUE();
  const copies = MOD_COUNTS[uniqueName];
  const crafting = details && "crafting" in details ? details.crafting : null;
  const foundryItem = FOUNDRY_ITEMS.find((item) => item.unique_name === uniqueName);
  const from = foundryItem?.name.startsWith("Kuva ") ? "Kuva Lich" : foundryItem?.name.startsWith("Tenet ") ? "Tenet Sister" : null;
  const recipe = recipeOf(uniqueName);
  const foundry: FoundryView | null = from
    ? { kind: "conversion", from }
    : foundryItem?.source_type
      ? { kind: "acquired" }
      : recipe.components.length > 0
        ? { kind: "recipe", recipe }
        : null;
  return {
    uniqueName,
    details,
    owned: Math.max(QUANTITIES[uniqueName] ?? 0, copies?.total ?? 0),
    copies: copies ? { total: copies.total, by_rank: copies.by_rank } : null,
    relics: relicSources(uniqueName, relicViews()),
    foundry,
    components: (crafting?.components ?? []).map((c) => {
      const item = catalog.find((i) => i.unique_name === c.unique_name);
      return {
        uniqueName: c.unique_name,
        name: item?.name ?? null,
        category: item?.category ?? null,
        count: c.count,
        owned: QUANTITIES[c.unique_name] ?? 0,
      };
    }),
    usedIn: USED_IN[uniqueName] ?? [],
  };
}

/** One fixture per command in api/commands.ts; the type enforces completeness. */
/** The prime sets with what the mock player owns. */
function mockPrimeSets(): PrimeSet[] {
  const market = marketEntries();
  // The backend reads what a set needs of each part from the recipes; the mock sets need one of each.
  return primeSets.default(undefined).map((set) => {
    const parts = summarize(set.parts).map((part) => {
      const [node] = recipeNodes([{ unique_name: part.unique_name, name: part.name, count: 1, result_count: 1, components: [] }]);
      const spare = Math.max(0, part.owned - 1);
      return { ...part, relics: node?.relics ?? [], owned_relics: node?.owned_relics ?? [], required: 1, in_set: Math.min(part.owned, 1), spare };
    });
    const ownedParts = parts.filter((p) => p.owned > 0).length;
    return {
      name: set.name,
      parent: summarize([set.parent])[0] as ItemSummary,
      parts,
      set_market_slug: market[set.parent.unique_name]?.set?.slug ?? null,
      owned_parts: ownedParts,
      complete: ownedParts === parts.length,
      has_spares: parts.some((p) => p.spare > 0),
      ducats: parts.reduce((t, p) => t + (p.ducats ?? 0) * p.owned, 0),
      spare_ducats: parts.reduce((t, p) => t + (p.ducats ?? 0) * p.spare, 0),
      group: setGroup(set.parent.category),
    };
  });
}

/** The backend's navigator entry of a set (`set_group` in src/backend/crates/data/src/crafting.rs). */
function setGroup(category: string): string {
  return ["Warframes", "Primary", "Secondary", "Melee", "Companions", "Archwing"].includes(category) ? category : "other";
}

/** The backend counts the sets (`set_counts`); here the mock sets do. */
function mockSetCounts(): SetCounts {
  const counts = { with_parts: {} as Record<string, number>, total: {} as Record<string, number>, ducats: 0, spare_ducats: 0 };
  for (const set of mockPrimeSets()) {
    for (const group of ["all", set.group]) {
      counts.total[group] = (counts.total[group] ?? 0) + 1;
      if (set.owned_parts > 0) counts.with_parts[group] = (counts.with_parts[group] ?? 0) + 1;
    }
    counts.ducats += set.ducats;
    counts.spare_ducats += set.spare_ducats;
  }
  return counts;
}

/** Sell-from prices as the backend fills them in when the setting is empty. */
const SELL_FROM: SellFromTable = { table: { 15: 2, 25: 3, 45: 5, 65: 7, 100: 10 }, tiers: [15, 25, 45, 65, 100], min: 1, max: 999 };

/**
 * What every mock set fetches. The backend works this out (`hexdesk-data`);
 * the mock follows the same steps so the mock screens show real-looking values.
 */
function mockSetValues(): Record<string, SetValue> {
  const prices: Record<string, number | null> = { ...wfmPrices.default(undefined), ...MARKET_PRICES };
  const priceOf = (slug: string | null) => (slug === null ? null : (prices[slug] ?? null));
  const sellFrom = (ducats: number) => SELL_FROM.tiers.reduce((best, t) => (Math.abs(t - ducats) < Math.abs(best - ducats) ? t : best));
  return Object.fromEntries(
    mockPrimeSets().map((set) => {
      let parts: number | null = 0;
      let ducats = 0;
      const partValues: PartValue[] = [];
      for (const p of set.parts) {
        const price = priceOf(p.market_slug);
        const from = p.ducats ? (SELL_FROM.table[sellFrom(p.ducats)] ?? null) : null;
        const better = price === null || from === null ? null : price >= from ? ("plat" as const) : ("ducats" as const);
        if (p.in_set > 0) {
          ducats += (p.ducats ?? 0) * p.in_set;
          parts = price === null || parts === null ? null : parts + price * p.in_set;
        }
        partValues.push({ unique_name: p.unique_name, price, sell_from: from, better });
      }
      const whole = priceOf(set.set_market_slug);
      const best = set.complete && whole !== null && parts !== null ? (whole >= parts ? ("set" as const) : ("parts" as const)) : null;
      const top = set.complete ? (best === "set" ? whole : best === "parts" ? parts : (whole ?? parts)) : parts;
      const ducatSpares = set.parts.some((p, i) => p.spare > 0 && partValues[i]?.better === "ducats");
      return [set.name, { set: whole, parts, ducats, best, top, ducat_spares: ducatSpares, part_values: partValues }];
    }),
  );
}

/**
 * The recent change per item as the backend works it out (`hexdesk-player`),
 * over the fixture change log, for the last day as the mock settings choose.
 */
function mockRecentChanges(): Record<string, RecentChange> {
  const since = Math.floor(Date.now() / 1000) - 86_400;
  const out: Record<string, { whole: number | null; ranks: number; last: number }> = {};
  for (const c of changeLog.default({ limit: 200 })) {
    if (c.timestamp < since) continue;
    const sum = (out[c.unique_name] ??= { whole: null, ranks: 0, last: 0 });
    if (c.rank === undefined || c.rank === null) sum.whole = (sum.whole ?? 0) + c.delta;
    else sum.ranks += c.delta;
    sum.last = Math.max(sum.last, c.timestamp);
  }
  return Object.fromEntries(Object.entries(out).map(([id, s]) => [id, { delta: s.whole ?? s.ranks, last_changed: s.last }]));
}

/** The mock relics per fissure tier, as the backend counts and ranks them (`hexdesk-data`). */
function mockFissureRelics(): FissureRelics[] {
  const accepts = (tier: string, relic: string) => tier === relic || (tier === "Omnia" && relic !== "Requiem");
  const views = relicViews();
  const values = mockRelicValues();
  return FISSURE_TIERS.map((tier) => {
    const relics = views.filter((view) => accepts(tier, view.tier));
    const best = relics
      .flatMap((view) =>
        REFINEMENTS.map((refinement) => ({
          unique_name: view.uniqueName,
          name: view.fullName,
          refinement,
          owned: view.owned[refinement],
          value: values[view.uniqueName]?.plat.squads[0].ev[refinement] ?? 0,
        })),
      )
      .filter((relic) => relic.owned > 0 && relic.value > 0)
      .sort((a, b) => b.value - a.value || a.name.localeCompare(b.name))
      .slice(0, 5);
    return { tier, owned: relics.reduce((sum, view) => sum + view.owned.total, 0), best };
  });
}

/**
 * The fissures the mock watches match, as the backend works them out
 * (`hexdesk-worldstate`), over the fixture worldstate.
 */
function mockWatchedFissures(): WatchedFissure[] {
  const ws = worldstate.default(undefined);
  const watches = watchesFrom(currentMockSettings().fissureWatches);
  const tierMatches = (watch: string, tier: string) => watch === "Any" || watch === tier || (tier === "Omnia" && watch !== "Requiem");
  const lists: Array<[ReadonlyArray<WsFissure | WsStorm>, FissureVariant]> = [
    [ws.fissures ?? [], "normal"],
    [ws.spFissures ?? [], "hard"],
    [ws.voidStorms ?? [], "storm"],
  ];
  return lists
    .flatMap(([list, variant]) =>
      list
        .filter((f) =>
          watches.some(
            (w) =>
              (w.variant === "any" || w.variant === variant) &&
              tierMatches(w.tier, f.tier) &&
              (w.missionType === "Any" || w.missionType === f.missionType),
          ),
        )
        .map((f) => ({
          id: f.id,
          tier: f.tier,
          tierNum: f.tierNum,
          missionType: f.missionType,
          node: f.node,
          enemy: f.enemy,
          expiryMs: new Date(f.expiry).getTime(),
          variant,
        })),
    )
    .sort((a, b) => a.tierNum - b.tierNum);
}

export const fixtures: Fixtures = {
  fetch_worldstate: worldstate,
  get_bounty_rewards: bountyRewards,
  get_circuit: circuit,
  get_activity_rewards: activityRewards,
  get_nightwave_standing: nightwaveStanding,
  get_nightwave_progress: nightwaveProgress,
  get_gift_alerts: giftAlerts,
  get_invasion_rewards: invasionRewards,
  get_watched_fissures: { default: () => mockWatchedFissures(), empty: () => [] },
  load_settings: loadSettings,
  save_settings: saveSettings,
  set_ocr_models: setOcrModels,
  get_ocr_model_status: ocrModelStatus,
  remove_ocr_models: removeOcrModels,
  redownload_ocr_models: redownloadOcrModels,
  get_current_quantities: {
    default: () => ({ ...QUANTITIES }),
    empty: () => ({}),
  },
  get_item_upgrades: {
    default: () => ({ socketed_shards: FOUNDRY_SHARDS, forma_counts: FOUNDRY_FORMA }),
    empty: () => ({ socketed_shards: {}, forma_counts: {} }),
  },
  get_syndicate_stores: { default: () => withStatus(syndicateStores.default(undefined)), empty: () => [] },
  get_research_lab_stores: { default: () => withStatus(researchLabStores.default(undefined)), empty: () => [] },
  get_vendor_stores: vendorStores,
  // No image server in mock mode: images use their fallback, so screenshots never hit the network.
  get_img_cache_dir: { default: () => "" },
  get_all_items: { default: (args) => [...allItems.default(args), ...INVENTORY_ITEMS, ...FOUNDRY_RELICS, ...MARKET_ITEMS], empty: () => [] },
  get_card_meta: cardMeta,
  get_item_summaries: { default: () => itemSummaries(), empty: () => [] },
  get_listed_items: { default: () => listedItemSummaries(), empty: () => [] },
  get_inventory_counts: { default: () => inventoryCounts(), empty: () => ({ owned: { all: 0 }, total: { all: 0 }, ranks: [] }) },
  get_mod_group_counts: { default: () => modGroupCounts(), empty: () => ({ owned: {}, total: {} }) },
  get_item_view: {
    default: ({ uniqueName }) => itemView(uniqueName),
    empty: ({ uniqueName }) => ({ uniqueName, details: null, owned: 0, copies: null, relics: [], components: [], foundry: null, usedIn: [] }),
  },
  get_relics: { default: () => relicViews(), empty: () => [] },
  get_relic_counts: {
    default: () => {
      const views = relicViews();
      return { owned: views.filter((v) => v.owned.total > 0).length, total: views.length };
    },
    empty: () => ({ owned: 0, total: 0 }),
  },
  get_fissure_relics: { default: () => mockFissureRelics(), empty: () => null },
  get_relic_values: { default: () => mockRelicValues(), empty: () => ({}) },
  get_drop_rates: { default: () => DROP_RATES },
  get_set_values: { default: () => mockSetValues(), empty: () => ({}) },
  get_sell_from: { default: () => SELL_FROM },
  get_prime_sets: {
    default: () => mockPrimeSets(),
    empty: () => [],
  },
  get_set_counts: { default: () => mockSetCounts(), empty: () => ({ with_parts: {}, total: {}, ducats: 0, spare_ducats: 0 }) },
  get_relic_sources: {
    default: ({ uniqueNames }) => {
      return Object.fromEntries(uniqueNames.map((id) => [id, relicSources(id, relicViews())]));
    },
  },
  fetch_wfm_items: { default: (args) => [...wfmItems.default(args), ...MARKET_WFM_ITEMS], empty: () => [] },
  wfm_get_cached_prices: { default: (args) => ({ ...wfmPrices.default(args), ...MARKET_PRICES }), empty: () => ({}) },
  get_market_items: {
    default: () => marketEntries(),
    empty: () => ({}),
  },
  get_change_log: changeLog,
  get_recent_changes: { default: () => mockRecentChanges(), empty: () => ({}) },
  // The mock has no price cache, so every set and part slug waits for a price.
  wfm_queue_set_prices: {
    alwaysDefault: true,
    default: () => [
      ...new Set(mockPrimeSets().flatMap((set) => [set.set_market_slug, ...set.parts.map((p) => p.market_slug)].filter((s) => s !== null))),
    ],
  },
  get_item_list_status: itemListStatus,
  get_craftable_items: { default: () => craftableItems(), empty: () => [] },
  get_foundry_progress: { default: () => foundryProgress(), empty: () => ({ All: { done: 0, total: 0 } }) },
  get_building_items: { default: ({ jobs }) => buildingItems(jobs) },
  get_recipes_bulk: {
    default: ({ uniqueNames }) => Object.fromEntries(uniqueNames.map((id) => [id, recipeOf(id)])),
  },
  start_wfm_queue: noResult(),
  wfm_queue_prices: noResult(),
  wfm_queue_price_priority: noResult(),
  wfm_get_item_info: itemInfo,
  wfm_get_item_market: itemMarket,
  wfm_create_order: createOrder,
  wfm_refresh_token: noResult(),
  ...tradingFixtures,
  ...rivenFixtures,
  ...statisticsFixtures,
  ...appFixtures,
  ...overlayFixtures,
  ...debugFixtures,
};

/** Tauri plugin commands used by the app; answered the same in every scenario. */
const pluginHandlers: Record<string, (args: unknown) => unknown> = {
  "plugin:notification|is_permission_granted": () => true,
  "plugin:notification|request_permission": () => "granted",
  "plugin:notification|notify": () => null,
  "plugin:opener|open_url": () => null,
  // Pop-out windows: mock mode has only the main window and opens none.
  "plugin:window|get_all_windows": () => ["main"],
  "plugin:webview|create_webview_window": () => null,
  // Overlay windows: click-through, size and hide do nothing in a browser tab.
  "plugin:window|set_ignore_cursor_events": () => null,
  "plugin:window|set_size": () => null,
  "plugin:window|hide": () => null,
  "plugin:window|current_monitor": () => null,
  "plugin:window|available_monitors": () => [],
  // Text scale zooms the desktop webview; a browser tab keeps its own zoom.
  "plugin:webview|set_webview_zoom": () => null,
};

const isCommand = (cmd: string): cmd is CommandName => Object.hasOwn(fixtures, cmd);

export function handleCommand(cmd: string, args: unknown, scenario: Scenario): Promise<unknown> {
  const plugin = pluginHandlers[cmd];
  if (plugin) return Promise.resolve(plugin(args));
  if (!isCommand(cmd)) {
    return Promise.reject(new Error(`mock: no fixture for command "${cmd}"`));
  }
  return resolveFixture(fixtures[cmd] as Fixture<unknown, unknown>, args, scenario, cmd);
}
