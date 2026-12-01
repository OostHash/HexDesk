import { describe, expect, it } from "vitest";
import {
  applyReadyFilter,
  componentStatus,
  DEFAULT_FOUNDRY_FILTERS,
  defaultExpanded,
  filterItems,
  foundryPresetCodec,
  foundrySortFrom,
  foundryWikiUrl,
  isBuilding,
  isMastered,
  isReady,
  mergeComponents,
  pageSizeFrom,
  parseShard,
  patchFilters,
  recipeTree,
  shoppingList,
  sortItems,
  statusOf,
  withStatus,
  type FoundryItem,
  type RecipeComponent,
} from "../../src/domain/foundry.ts";

const part = (unique_name: string, count = 1, components: RecipeComponent[] = [], result_count = 1): RecipeComponent => ({
  unique_name,
  name: unique_name.slice(1),
  count,
  result_count,
  owned: 0,
  relics: [],
  owned_relics: [],
  components,
});

/** What the player owns, as the backend applies it to items and recipes. */
type Own = { quantities: Record<string, number>; mastery: Record<string, number>; subsumed: Set<string> };
const own = (quantities: Record<string, number>, mastery: Record<string, number> = {}, subsumed: string[] = []): Own => ({
  quantities,
  mastery,
  subsumed: new Set(subsumed),
});
const usable = (o: Own, id: string) => (o.subsumed.has(id) ? 0 : (o.quantities[id] ?? 0));

/** A craftable item with no ownership, as get_craftable_items gives one. */
const craftable = (o: Partial<FoundryItem> & Pick<FoundryItem, "unique_name" | "name" | "category">): FoundryItem => ({
  owned: 0,
  mastery: 0,
  subsumed: false,
  copies: null,
  market_slug: null,
  ...o,
});

/** The items with what `o` owns of them. */
const owning = (list: readonly FoundryItem[], o: Own): FoundryItem[] =>
  list.map((i) => ({ ...i, owned: usable(o, i.unique_name), mastery: o.mastery[i.unique_name] ?? 0, subsumed: o.subsumed.has(i.unique_name) }));

/** The recipe with what `o` owns of every part. */
const withOwned = (recipe: readonly RecipeComponent[], o: Own): RecipeComponent[] =>
  recipe.map((c) => ({ ...c, owned: usable(o, c.unique_name), components: withOwned(c.components, o) }));

const items: FoundryItem[] = [
  craftable({ unique_name: "/ash", name: "Ash Prime", category: "Warframes", vaulted: true, masterable: true }),
  craftable({ unique_name: "/braton", name: "Braton", category: "Primary", masterable: true }),
  craftable({ unique_name: "/forma", name: "Forma", category: "Miscellaneous", masterable: false }),
  craftable({ unique_name: "/bramma", name: "Kuva Bramma", category: "Primary", masterable: true, max_level_cap: 40 }),
  craftable({ unique_name: "/rhino", name: "Rhino", category: "Warframes", masterable: true }),
];
const item = (i: number): FoundryItem => {
  const found = items[i];
  if (!found) throw new Error(`no item ${String(i)}`);
  return found;
};
const f = (patch: Partial<typeof DEFAULT_FOUNDRY_FILTERS>) => ({ ...DEFAULT_FOUNDRY_FILTERS, ...patch });
const names = (list: FoundryItem[]) => list.map((i) => i.name);

describe("foundry filters", () => {
  const o = own({ "/braton": 1, "/rhino": 1 }, { "/braton": 30, "/bramma": 30 }, ["/rhino"]);

  it("filters by category and comma-separated search", () => {
    expect(names(filterItems(owning(items, o), f({ activeCat: "Primary" })))).toEqual(["Braton", "Kuva Bramma"]);
    expect(names(filterItems(owning(items, o), f({ search: "ash, forma" })))).toEqual(["Ash Prime", "Forma"]);
  });

  it("treats vault status as prime", () => {
    expect(names(filterItems(owning(items, o), f({ filterPrime: true })))).toEqual(["Ash Prime"]);
    expect(names(filterItems(owning(items, o), f({ filterNonPrime: true })))).not.toContain("Ash Prime");
  });

  it("counts subsumed warframes as not owned", () => {
    expect(names(filterItems(owning(items, o), f({ filterOwned: true })))).toEqual(["Braton"]);
  });

  it("can count Forma and Kuva as owned", () => {
    expect(names(filterItems(owning(items, o), f({ filterOwned: true, ignoreFormaKuva: true })))).toEqual(["Braton", "Forma"]);
    expect(names(filterItems(owning(items, o), f({ filterUnowned: true, ignoreFormaKuva: true })))).not.toContain("Forma");
  });

  it("uses the level cap for mastery and skips non-masterable items", () => {
    expect(names(filterItems(owning(items, o), f({ filterMastered: true })))).toEqual(["Braton"]);
    expect(names(filterItems(owning(items, o), f({ filterUnmastered: true })))).toEqual(["Ash Prime", "Kuva Bramma", "Rhino"]);
    expect(names(filterItems(owning(items, o), f({ filterLvlCap: true })))).toEqual(["Kuva Bramma"]);
  });

  it("keeps the filter side effects", () => {
    expect(patchFilters(f({ activeCat: "Melee" }), { search: "x" }).activeCat).toBe("All");
    expect(patchFilters(f({ search: "x" }), { activeCat: "Melee" }).search).toBe("");
    expect(patchFilters(f({ filterUnmastered: true }), { filterMastered: true }).filterUnmastered).toBe(false);
    expect(patchFilters(f({ activeCat: "Melee" }), { filterLvlCap: true }).activeCat).toBe("All");
  });

  it("reads the page size setting", () => {
    expect(pageSizeFrom(60)).toBe(60);
    expect(pageSizeFrom("60")).toBe(30);
    expect(pageSizeFrom(undefined)).toBe(30);
  });
});

describe("foundry sorting", () => {
  const o = own({ "/braton": 1, "/forma": 2 }, { "/braton": 30, "/bramma": 10 });

  it("sorts by name both ways", () => {
    expect(names(sortItems(owning([...items].reverse(), o), "name-asc"))).toEqual(["Ash Prime", "Braton", "Forma", "Kuva Bramma", "Rhino"]);
    expect(names(sortItems(owning(items, o), "name-desc"))).toEqual(["Rhino", "Kuva Bramma", "Forma", "Braton", "Ash Prime"]);
  });

  it("puts unmastered items first and items without mastery last", () => {
    expect(names(sortItems(owning(items, o), "unmastered"))).toEqual(["Ash Prime", "Kuva Bramma", "Rhino", "Braton", "Forma"]);
  });

  it("puts missing items first", () => {
    expect(names(sortItems(owning(items, o), "missing"))).toEqual(["Ash Prime", "Kuva Bramma", "Rhino", "Braton", "Forma"]);
  });

  it("sorts by the navigator's category order", () => {
    expect(names(sortItems(owning(items, o), "category"))).toEqual(["Ash Prime", "Rhino", "Braton", "Kuva Bramma", "Forma"]);
  });

  it("does not change the input", () => {
    const input = owning(items, o);
    const copy = [...input];
    sortItems(input, "name-desc");
    expect(input).toEqual(copy);
  });

  it("reads the stored sort", () => {
    expect(foundrySortFrom("missing")).toBe("missing");
    expect(foundrySortFrom("qty-desc")).toBe("name-asc");
    expect(foundrySortFrom(null)).toBe("name-asc");
  });
});

describe("recipes", () => {
  const recipe = [part("/bp"), part("/barrel"), part("/barrel"), part("/stock", 2, [part("/stockbp"), part("/ferrite", 100)])];

  it("merges duplicate components", () => {
    expect(mergeComponents(recipe).find((c) => c.unique_name === "/barrel")?.count).toBe(2);
  });

  it("is ready only when every part is there and the item is not owned", () => {
    const ready = (o: Own) => {
      const [braton] = owning([item(1)], o);
      return braton ? isReady(braton, withOwned(recipe, o)) : false;
    };
    expect(ready(own({ "/bp": 1, "/barrel": 2, "/stock": 2 }))).toBe(true);
    expect(ready(own({ "/bp": 1, "/barrel": 1, "/stock": 2 }))).toBe(false);
    expect(ready(own({ "/braton": 1, "/bp": 1, "/barrel": 2, "/stock": 2 }))).toBe(false);
    expect(isReady(item(1), [])).toBe(false);
  });

  it("applies the Ready filter with the given recipes", () => {
    const o = own({ "/bp": 1, "/barrel": 2, "/stock": 2 });
    const recipes = new Map([["/braton", withOwned(recipe, o)]]);
    expect(names(applyReadyFilter(owning(items, o), f({ filterReady: true }), recipes))).toEqual(["Braton"]);
  });

  it("knows part, blueprint and missing components", () => {
    const stock = (o: Own) => {
      const found = mergeComponents(withOwned(recipe, o))[2];
      if (!found) throw new Error("no stock");
      return found;
    };
    expect(componentStatus(stock(own({ "/stock": 2 })))).toBe("part");
    expect(componentStatus(stock(own({ "/stockbp": 1 })))).toBe("blueprint");
    expect(componentStatus(stock(own({})))).toBe("none");
  });

  it("builds a tree with all four statuses and opens short nodes", () => {
    const tree = recipeTree(withOwned(recipe, own({ "/bp": 1, "/barrel": 1, "/stockbp": 1, "/ferrite": 100 })));
    expect(tree.map((n) => n.status)).toEqual(["owned", "partial", "craftable"]);
    expect(recipeTree([part("/x", 1, [part("/y")])])[0]?.status).toBe("missing");
    expect(defaultExpanded(tree)).toEqual(["//stock"]);
  });

  it("lists everything short across the tree, with result counts", () => {
    const deep = [part("/plate", 3, [part("/alloy", 10)], 2)];
    expect(shoppingList(withOwned(deep, own({ "/alloy": 5 })))).toEqual([
      { unique_name: "/alloy", name: "alloy", needed: 20, owned: 5 },
      { unique_name: "/plate", name: "plate", needed: 3, owned: 0 },
    ]);
  });

  it("matches a building job on the item or its blueprint, wherever the recipe lists the blueprint", () => {
    // Job paths and component order as the game and the catalogue report them.
    const wyrm = craftable({
      unique_name: "/Lotus/Types/Sentinels/SentinelPowersuits/WyrmPowerSuit",
      name: "Wyrm",
      category: "Sentinels",
      masterable: true,
    });
    const wyrmRecipe = [
      part("/Lotus/Types/Items/MiscItems/AlloyPlate", 150),
      part("/Lotus/Types/Recipes/SentinelRecipes/WyrmSentinelBlueprint"),
      part("/Lotus/Types/Items/MiscItems/Circuits", 100),
    ];
    expect(isBuilding(wyrm, wyrmRecipe, [{ unique_name: "/Lotus/Types/Recipes/SentinelRecipes/WyrmSentinelBlueprint" }])).toBe(true);
    expect(isBuilding(wyrm, undefined, [{ unique_name: wyrm.unique_name }])).toBe(true);
    expect(isBuilding(wyrm, wyrmRecipe, [{ unique_name: "/Lotus/Types/Recipes/SentinelRecipes/ShadeSentinelBlueprint" }])).toBe(false);
    // A component part built on its own is not the warframe being built.
    const narin = [part("/Lotus/Types/Recipes/WarframeRecipes/NarinBlueprint"), part("/Lotus/Types/Recipes/WarframeRecipes/NarinHelmetComponent")];
    const narinItem = craftable({ unique_name: "/Lotus/Powersuits/Narin/Narin", name: "Narin", category: "Warframes", masterable: true });
    expect(isBuilding(narinItem, narin, [{ unique_name: "/Lotus/Types/Recipes/WarframeRecipes/NarinHelmetComponent" }])).toBe(false);
    expect(isBuilding(narinItem, narin, [{ unique_name: "/Lotus/Types/Recipes/WarframeRecipes/NarinBlueprint" }])).toBe(true);
    // Dojo blueprints live outside the Recipes folder.
    const mios = craftable({ unique_name: "/Lotus/Weapons/Infested/Melee/Swords/Mios/Mios", name: "Mios", category: "Melee", masterable: true });
    const miosRecipe = [part("/Lotus/Weapons/ClanTech/Bio/MiosBlueprint"), part("/Lotus/Types/Items/MiscItems/Forma")];
    expect(isBuilding(mios, miosRecipe, [{ unique_name: "/Lotus/Weapons/ClanTech/Bio/MiosBlueprint" }])).toBe(true);
  });
});

describe("mastery, shards, wiki and presets", () => {
  it("defaults the cap to 30 for levelable items", () => {
    expect(isMastered({ ...item(1), mastery: 30 })).toBe(true);
    expect(isMastered({ ...item(3), mastery: 30 })).toBe(false);
    expect(isMastered({ ...item(2), mastery: 30 })).toBe(false);
  });

  it("decodes shard colours from names and numbers", () => {
    expect(parseShard({ upgrade_type: "/X/ArchonCrystalUpgradeWarframeAbilityStrength", color: "ACC_RED" })).toEqual({
      type: "Crimson",
      tauforged: false,
      boost: "Ability Strength",
    });
    expect(parseShard({ upgrade_type: "/X/Y", color: "ACC_YELLOW_MYTHIC" })).toMatchObject({ type: "Amber", tauforged: true });
    expect(parseShard({ upgrade_type: "/X/Y", color: "6" })).toMatchObject({ type: "Azure", tauforged: true });
  });

  it("links the wiki page without the Blueprint suffix", () => {
    expect(foundryWikiUrl("Braton Prime Blueprint")).toBe("https://wiki.warframe.com/w/Braton_Prime");
  });

  it("stores presets without the category and keeps the open one", () => {
    const codec = foundryPresetCodec("Melee");
    const stored = codec.encode(f({ activeCat: "Primary", filterPrime: true }));
    expect(stored).not.toHaveProperty("activeCat");
    expect(codec.decode(stored)).toEqual(f({ activeCat: "Melee", filterPrime: true }));
    expect(codec.decode({ search: "" })).toBeNull();
  });

  it("keeps Building in presets; presets saved without it are off", () => {
    const codec = foundryPresetCodec("All");
    expect(codec.decode(codec.encode(withStatus(f({}), "building")))).toEqual(f({ filterBuilding: true }));
    const older = { ...(codec.encode(f({})) as Record<string, unknown>) };
    delete older.filterBuilding;
    expect(codec.decode(older)).toEqual(f({}));
  });

  it("turns one status on and the others off, Building included", () => {
    const building = withStatus(f({ filterReady: true }), "building");
    expect(statusOf(building)).toBe("building");
    expect(building.filterReady).toBe(false);
    expect(statusOf(withStatus(building, "ready"))).toBe("ready");
    expect(withStatus(building, "all").filterBuilding).toBe(false);
  });
});
