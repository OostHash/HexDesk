import type { CatalogItem } from "../../domain/relics";
import type { BackendCard, OverlayPriority, RewardPick } from "../../domain/relicReward";
import { noResult } from "./market";
import type { Fixture } from "./scenario";

/** A small prime catalogue for the relic reward overlay (paths use the catalogue form). */
export const OVERLAY_CATALOG: CatalogItem[] = [
  { unique_name: "/Lotus/Powersuits/Rhino/RhinoPrime", name: "Rhino Prime", category: "Warframes", vaulted: true },
  {
    unique_name: "/Lotus/Types/Recipes/WarframeRecipes/RhinoPrimeBlueprint",
    name: "Rhino Prime Blueprint",
    category: "Blueprints",
    vaulted: true,
    ducats: 15,
  },
  {
    unique_name: "/Lotus/Types/Recipes/WarframeRecipes/RhinoPrimeChassisBlueprint",
    name: "Rhino Prime Chassis Blueprint",
    category: "Blueprints",
    vaulted: true,
    ducats: 45,
  },
  {
    unique_name: "/Lotus/Types/Recipes/WarframeRecipes/RhinoPrimeHelmetBlueprint",
    name: "Rhino Prime Neuroptics Blueprint",
    category: "Blueprints",
    vaulted: true,
    ducats: 100,
  },
  {
    unique_name: "/Lotus/Types/Recipes/WarframeRecipes/RhinoPrimeSystemsBlueprint",
    name: "Rhino Prime Systems Blueprint",
    category: "Blueprints",
    vaulted: true,
    ducats: 45,
  },
  { unique_name: "/Lotus/Types/Items/MiscItems/OrokinCell", name: "Orokin Cell", category: "Resources" },
  {
    unique_name: "/Lotus/Weapons/Tenno/Melee/Glaive/PrimeGlaive/PrimeGlaiveDisc",
    name: "Glaive Prime Disc",
    category: "Parts",
    vaulted: true,
    ducats: 45,
  },
  { unique_name: "/Lotus/Types/Items/MiscItems/Forma", name: "Forma Blueprint", category: "Blueprints", ducats: 0 },
];

export const OVERLAY_PRICES: Record<string, number> = {
  "Rhino Prime Blueprint": 20,
  "Rhino Prime Chassis Blueprint": 9,
  "Rhino Prime Neuroptics Blueprint": 12,
  "Rhino Prime Systems Blueprint": 7,
  "Glaive Prime Disc": 9,
};

type Part = NonNullable<BackendCard["parts"]>[number];
const part = (path: string, name: string, owned: number, ducats: number | null = null, needed = 1): Part => ({
  path,
  name,
  needed,
  owned: { total: owned },
  complete: owned >= needed,
  ducats,
});

const RHINO_PRIME_PARTS: Part[] = [
  part("/Lotus/Types/Recipes/WarframeRecipes/RhinoPrimeBlueprint", "Rhino Prime Blueprint", 1, 15),
  part("/Lotus/Types/Recipes/WarframeRecipes/RhinoPrimeChassisBlueprint", "Rhino Prime Chassis Blueprint", 0, 45),
  part("/Lotus/Types/Recipes/WarframeRecipes/RhinoPrimeHelmetBlueprint", "Rhino Prime Neuroptics Blueprint", 1, 100),
  part("/Lotus/Types/Recipes/WarframeRecipes/RhinoPrimeSystemsBlueprint", "Rhino Prime Systems Blueprint", 2, 45),
];

const GLAIVE_PRIME_PARTS: Part[] = [
  part("/Lotus/Types/Recipes/Weapons/PrimeGlaiveBlueprint", "Glaive Prime Blueprint", 1, 15),
  part("/Lotus/Weapons/Tenno/Melee/Glaive/PrimeGlaive/PrimeGlaiveBlade", "Glaive Prime Blade", 0, 45),
  part("/Lotus/Weapons/Tenno/Melee/Glaive/PrimeGlaive/PrimeGlaiveDisc", "Glaive Prime Disc", 1, 45, 2),
];

/** Reward cards as the backend builds them, for the items the fixtures emit; anything else is unrecognized. */
const REWARD_CARDS: Record<string, Omit<BackendCard, "path">> = {
  "/Lotus/StoreItems/Types/Recipes/WarframeRecipes/RhinoPrimeChassisBlueprint": {
    name: "Rhino Prime Chassis Blueprint",
    unknown: false,
    category: "Blueprints",
    vaulted: true,
    ducats: 45,
    set_name: "Rhino Prime",
    parts: RHINO_PRIME_PARTS,
    built: { total: 0 },
    complete_sets: 0,
    complete_parts: 3,
  },
  "/Lotus/StoreItems/Weapons/Tenno/Melee/Glaive/PrimeGlaive/PrimeGlaiveDisc": {
    name: "Glaive Prime Disc",
    unknown: false,
    category: "Parts",
    vaulted: true,
    ducats: 45,
    set_name: "Glaive Prime",
    parts: GLAIVE_PRIME_PARTS,
    built: { total: 1 },
    complete_sets: 1,
    complete_parts: 1,
  },
};

function rewardCard(path: string): BackendCard {
  const known = REWARD_CARDS[path];
  if (known) return { path, ...known };
  const name = path.startsWith("?:") ? path.slice(2) : (path.split("/").pop() ?? path);
  return {
    path,
    name,
    unknown: true,
    category: null,
    vaulted: null,
    ducats: null,
    set_name: null,
    parts: null,
    built: null,
    complete_sets: null,
    complete_parts: null,
  };
}

/** The backend's pick (src/backend/crates/player/src/reward_pick.rs) on the fixture cards. */
function rewardPick(paths: readonly string[], prices: Readonly<Record<string, number>>, priority: OverlayPriority): RewardPick {
  const cards = paths.map(rewardCard);
  const sets = cards.map((c) => {
    if (!c.set_name || !c.parts) return null;
    let missing = 0;
    let total = 0;
    for (const p of c.parts) {
      const plat = prices[p.name];
      if (plat === undefined) continue;
      total += plat * p.needed;
      missing += plat * Math.max(0, p.needed - p.owned.total);
    }
    return { missing, total };
  });
  const short = (name: string, set: string) => (name.startsWith(`${set} `) ? name.slice(set.length + 1) : name);
  const score = (c: BackendCard, i: number): number => {
    const plat = prices[c.name] ?? 0;
    if (priority === "plat") return plat;
    if (priority === "ducat") return c.ducats ?? 0;
    if (priority === "setPlat") return sets[i]?.missing ?? plat;
    if (!c.parts || !c.set_name) return plat;
    const set = c.set_name;
    const own = c.parts.find((p) => short(p.name, set) === short(c.name, set));
    if (!own) return 0;
    const still = own.needed - own.owned.total;
    if (still <= 0) return -1;
    return still * 100 - c.parts.reduce((t, p) => t + Math.max(0, p.needed - p.owned.total), 0);
  };
  let best: number | null = null;
  let top = 0;
  cards.forEach((c, i) => {
    const s = score(c, i);
    if (s > top) {
      best = i;
      top = s;
    }
  });
  return { best, sets };
}

export const overlayFixtures = {
  get_warframe_window_rect: { alwaysDefault: true, default: () => [0, 0, 1920, 1080] } satisfies Fixture<[number, number, number, number]>,
  show_overlay_window: noResult<{ x: number; y: number; w: number; h: number }>(),
  move_overlay_offscreen: noResult(),
  get_pending_relic_rewards: { alwaysDefault: true, default: () => null } satisfies Fixture<{ items: string[]; positions: number[] } | null>,
  get_reward_cards: { default: ({ paths }) => paths.map(rewardCard), empty: () => [] } satisfies Fixture<BackendCard[], { paths: string[] }>,
  get_reward_pick: {
    default: ({ paths, prices, priority }) => rewardPick(paths, prices, priority),
    empty: () => ({ best: null, sets: [] }),
  } satisfies Fixture<RewardPick, { paths: string[]; prices: Record<string, number>; priority: OverlayPriority }>,
  get_items_by_paths: { default: () => OVERLAY_CATALOG, empty: () => [] } satisfies Fixture<CatalogItem[], { paths: string[] }>,
  get_item_price: { default: ({ itemName }) => OVERLAY_PRICES[itemName] ?? null, empty: () => null } satisfies Fixture<
    number | null,
    { itemName: string }
  >,
  get_current_crafting: { default: () => [], empty: () => [] } satisfies Fixture<
    Array<{ unique_name: string; item_name: string; completion_ms: number }>
  >,
  set_overlays_enabled: noResult<{ enabled: boolean }>(),
  test_report_flows: { alwaysDefault: true, default: () => 3 } satisfies Fixture<number>,
  export_test_report: {
    alwaysDefault: true,
    default: () => "C:/Users/Tenno/Downloads/hexdesk-test-report-2026-11-21-201544.zip",
  } satisfies Fixture<string>,
  discard_test_report: noResult(),
  set_relic_pick_enabled: noResult<{ enabled: boolean }>(),
  set_relic_reward_enabled: noResult<{ enabled: boolean }>(),
  set_riven_enabled: noResult<{ enabled: boolean }>(),
  set_overlay_manual: noResult<{ enabled: boolean }>(),
  set_overlay_key: noResult<{ vk: number }>(),
  set_testing_keys: noResult<{ correct: number; wrong: number }>(),
  set_overlay_key_capture: noResult<{ enabled: boolean }>(),
  set_overlay_screenshot: noResult<{ enabled: boolean }>(),
  set_overlay_areas: noResult<{ enabled: boolean }>(),
  get_capture: { default: () => new ArrayBuffer(0) } satisfies Fixture<ArrayBuffer, { name: string }>,
  check_riven: noResult(),
  show_riven_window: noResult(),
  log_relic_fe: noResult<{ msg: string }>(),
  log_refused_link: noResult<{ link: string; reason: string }>(),
  show_relic_pick_window: noResult(),
  park_relic_pick_window: noResult(),
  show_overlay_status_window: noResult(),
  park_overlay_status_window: noResult(),
  overlay_window_ready: noResult(),
  hide_riven_window: noResult(),
  overlay_dropped: noResult<{ fromX: number; fromY: number }>(),
  overlay_closed: noResult(),
  overlay_rendered: noResult<{ overlay: "relic_pick" | "relic_reward" | "riven"; view: number; summary: string }>(),
};
