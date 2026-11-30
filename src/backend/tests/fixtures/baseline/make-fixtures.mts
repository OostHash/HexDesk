// Builds the baseline fixtures in this folder from full upstream bodies.
//
// Usage: node src/backend/tests/fixtures/baseline/make-fixtures.mts <sources>
//
// <sources> holds the full bodies under the names below: the WFCD and Public
// Export Plus files as HexDesk stores them in `cache/catalogue/`, the drop
// data as `drop-data.json` (the plain upstream body), and the other sources as
// downloaded. The fixtures keep a small, related sample: a few items, what
// their recipes need, the relics that drop them, and the matching market and
// price entries. Upstream bodies never contain account data; nothing else is
// read.

import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

type Json = any;

const sources = process.argv[2];
if (!sources) {
  console.error("usage: make-fixtures.mts <sources>");
  process.exit(1);
}
const out = dirname(fileURLToPath(import.meta.url));

const read = (name: string): Json =>
  JSON.parse(readFileSync(join(sources, name), "utf8"));
const readText = (name: string): string =>
  readFileSync(join(sources, name), "utf8");
const write = (name: string, value: Json) => {
  const path = join(out, name);
  mkdirSync(dirname(path), { recursive: true });
  writeFileSync(
    path,
    typeof value === "string" ? value : JSON.stringify(value, null, 1) + "\n",
  );
};

// The sample: items from several categories, and enough relics to cover them.
const SAMPLE = new Set([
  "Ash Prime",
  "Ash",
  "Braton Prime",
  "Lex Prime",
  "Serration",
  "Primed Continuity",
  "Arcane Energize",
]);
const MAX_RELICS = 12;
const CATEGORY_FILES = [
  "Warframes",
  "Primary",
  "Secondary",
  "Melee",
  "Arch-Gun",
  "Arch-Melee",
  "Archwing",
  "Pets",
  "Sentinels",
  "SentinelWeapons",
  "Mods",
  "Arcanes",
  "Resources",
  "Misc",
  "Gear",
  "Fish",
  "Glyphs",
  "Sigils",
  "Skins",
  "Railjack",
];

// ── WFCD items ──────────────────────────────────────────────────────────────

const sampleItems: Json[] = [];
for (const file of CATEGORY_FILES) {
  for (const item of read(`${file}.json`) as Json[])
    if (SAMPLE.has(item.name)) sampleItems.push(item);
}
const keptUniques = new Set<string>(sampleItems.map((i) => i.uniqueName));
for (const item of sampleItems)
  for (const c of item.components ?? []) keptUniques.add(c.uniqueName);

// ── Recipes and what they need ──────────────────────────────────────────────

const recipes = read("ExportRecipes.json") as Record<string, Json>;
const keptRecipes: Record<string, Json> = {};
for (const [key, recipe] of Object.entries(recipes)) {
  if (keptUniques.has(key) || keptUniques.has(recipe.resultType))
    keptRecipes[key] = recipe;
}
const ingredientTypes = new Set<string>();
for (const [key, recipe] of Object.entries(keptRecipes)) {
  keptUniques.add(key);
  keptUniques.add(recipe.resultType);
  for (const ing of recipe.ingredients ?? []) ingredientTypes.add(ing.ItemType);
}
for (const t of ingredientTypes) keptUniques.add(t);

const resources = read("ExportResources.json") as Record<string, Json>;
const keptResources: Record<string, Json> = {};
for (const [key, res] of Object.entries(resources))
  if (keptUniques.has(key)) keptResources[key] = res;

// ── Relics that drop the sample ─────────────────────────────────────────────

const relics = read("Relics.json") as Json[];
const baseName = (name: string) =>
  name.replace(/ (Intact|Exceptional|Flawless|Radiant)$/, "");
// Greedy: a relic is kept when it drops a sample part no kept relic drops yet,
// so every part that comes from relics gets its rarity and ducats.
const uncovered = new Set<string>();
for (const relic of relics)
  for (const r of relic.rewards ?? [])
    if (keptUniques.has(r.item?.uniqueName)) uncovered.add(r.item.uniqueName);
const relicBases: string[] = [];
for (const relic of relics) {
  const base = baseName(relic.name);
  if (relicBases.includes(base) || relicBases.length >= MAX_RELICS) continue;
  const drops = (relic.rewards ?? [])
    .map((r: Json) => r.item?.uniqueName)
    .filter((u: string) => uncovered.has(u));
  if (drops.length === 0) continue;
  relicBases.push(base);
  for (const u of drops) uncovered.delete(u);
}
const keptRelics = relics.filter((r) => relicBases.includes(baseName(r.name)));
for (const relic of keptRelics) {
  keptUniques.add(relic.uniqueName);
  for (const r of relic.rewards ?? [])
    if (r.item?.uniqueName) keptUniques.add(r.item.uniqueName);
}

// Only relic drops reach the catalogue, and only those of the kept relics
// belong to the sample. `parents` lists every item that uses a resource and
// is not read.
const keptRelicPaths = new Set<string>(keptRelics.map((r) => r.uniqueName));
const trimItem = (item: Json): Json => {
  const {
    parents: _parents,
    parentUniqueNames: _parentUniqueNames,
    ...rest
  } = item;
  if (Array.isArray(rest.drops))
    rest.drops = rest.drops.filter((d: Json) =>
      keptRelicPaths.has(d.uniqueName),
    );
  if (Array.isArray(rest.components))
    rest.components = rest.components.map(trimItem);
  return rest;
};

// Category files again, now with every item the recipes and relics reach.
for (const file of CATEGORY_FILES) {
  const items = (read(`${file}.json`) as Json[]).filter(
    (i) => keptUniques.has(i.uniqueName) || SAMPLE.has(i.name),
  );
  write(`wfcd/${file}.json`, items.map(trimItem));
}
// Where a relic drops and its market data are not read.
write(
  "wfcd/Relics.json",
  keptRelics.map(
    ({ locations: _locations, marketInfo: _marketInfo, ...relic }) => relic,
  ),
);
write("wfcd/ExportRecipes.json", keptRecipes);
write("wfcd/ExportResources.json", keptResources);

const dict = read("dict_en.json") as Record<string, string>;
const dictKeys = new Set<string>();
for (const res of Object.values(keptResources))
  for (const v of Object.values(res))
    if (typeof v === "string" && v.startsWith("/Lotus/Language/"))
      dictKeys.add(v);
write(
  "wfcd/dict_en.json",
  Object.fromEntries(Object.entries(dict).filter(([k]) => dictKeys.has(k))),
);

const syndicates = read("syndicates.json");
const keptSyndicates: Record<string, Json> = {};
for (const name of ["Steel Meridian", "Cephalon Simaris"]) {
  if (syndicates.syndicates[name])
    keptSyndicates[name] = syndicates.syndicates[name].slice(0, 15);
}
write("wfcd/syndicates.json", { syndicates: keptSyndicates });
write("wfcd/DucatExceptions.json", read("DucatExceptions.json"));

// ── Warframe Wiki ───────────────────────────────────────────────────────────

// The start of Module:Void; the table rows of Void_Relic/ByRelic for the kept
// relics only.
const voidModule = read("wiki-void-module.json");
write("wiki/void-module.json", {
  parse: {
    wikitext: {
      "*": (voidModule.parse.wikitext["*"] as string).slice(0, 4000),
    },
  },
});
const byRelic = read("wiki-by-relic.json");
const rows = (byRelic.parse.text["*"] as string)
  .split("<tr")
  .slice(1)
  .filter((row) => relicBases.some((base) => row.includes(`>${base}</a>`)));
write("wiki/by-relic.json", {
  parse: {
    text: { "*": `<table>${rows.map((row) => `<tr${row}`).join("")}</table>` },
  },
});

// ── Drop data ───────────────────────────────────────────────────────────────

const dropData = read("drop-data.json");
const relicNames = new Set(relicBases);
write("drop-data.json", {
  relics: (dropData.relics as Json[]).filter((r) =>
    relicNames.has(`${r.tier} ${r.relicName}`),
  ),
});

// ── warframe.market and HexDeskPricing ──────────────────────────────────────

const sampleNames = [...SAMPLE, ...relicBases];
const isSampleName = (name: string | undefined) =>
  !!name && sampleNames.some((s) => name === s || name.startsWith(`${s} `));

const wfmItems = read("wfm-items.json");
write("market/items.json", {
  ...wfmItems,
  data: (wfmItems.data as Json[]).filter((i) => isSampleName(i.i18n?.en?.name)),
});
for (const slug of ["ash_prime_set", "serration"]) {
  const stats = read(`wfm-stats-${slug}.json`);
  const closed = stats.payload.statistics_closed;
  write(`market/statistics-${slug}.json`, {
    payload: {
      statistics_closed: {
        "48hours": closed["48hours"],
        "90days": closed["90days"].slice(-30),
      },
    },
  });
}

const pricingItems = read("pricing-items.json") as Json[];
write(
  "pricing/items.json",
  pricingItems.filter((i) => isSampleName(i.i18n?.en?.name)),
);
const priceHistory = read("pricing-price_history_latest.json") as Record<
  string,
  Json
>;
write(
  "pricing/price_history_latest.json",
  Object.fromEntries(
    Object.entries(priceHistory).filter(([name]) => isSampleName(name)),
  ),
);

// ── Worldstate ──────────────────────────────────────────────────────────────

// Every list cut to its first entries; the shape of each entry is what the
// parser has to keep handling.
const worldstate = Object.fromEntries(
  Object.entries(read("worldState.json") as Record<string, Json>).map(
    ([k, v]) => [k, Array.isArray(v) ? v.slice(0, 4) : v],
  ),
);
write("worldstate/worldState.json", worldstate);
const referenced = new Set<string>();
JSON.stringify(worldstate, (_key, value) => {
  if (typeof value === "string") referenced.add(value);
  return value;
});
const languages = read("languages.json") as Record<string, Json>;
write(
  "worldstate/languages.json",
  Object.fromEntries(
    Object.entries(languages).filter(
      ([k]) => referenced.has(k) || referenced.has(k.toLowerCase()),
    ),
  ),
);
const solNodes = read("solNodes.json") as Record<string, Json>;
write(
  "worldstate/solNodes.json",
  Object.fromEntries(
    Object.entries(solNodes).filter(([k]) => referenced.has(k)),
  ),
);
write("worldstate/steam-news.json", read("steam-news.json"));

// ── Riven sheet ─────────────────────────────────────────────────────────────

for (const gid of ["0", "1505239276", "1413904270", "289737427", "965095749"]) {
  write(
    `rivens/tab-${gid}.csv`,
    readText(`riven-${gid}.csv`).split(/\r?\n/).slice(0, 13).join("\n") + "\n",
  );
}

console.log(
  `items ${sampleItems.length}, recipes ${Object.keys(keptRecipes).length}, relics ${keptRelics.length}, resources ${Object.keys(keptResources).length}`,
);
