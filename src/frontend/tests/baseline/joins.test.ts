// Baseline snapshots of the data joins the frontend makes itself. They run on
// the backend's baseline output (`src/backend/tests/snapshots`) and fixtures
// (`src/backend/tests/fixtures/baseline`), so a change on either side shows up
// here. Update with `vitest -u` and review the diff before committing it.

import { readFile } from "node:fs/promises";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";
import { buildSets, buildWfmLookup, type WfmItem } from "../../src/domain/market.ts";
import { buildCatalogIndex, findRewardItem, parseDropData, type CatalogItem } from "../../src/domain/relics.ts";

const backend = (path: string) => fileURLToPath(new URL(`../../../backend/tests/${path}`, import.meta.url));
const readJson = async <T>(path: string): Promise<T> => JSON.parse(await readFile(backend(path), "utf8")) as T;
const snapshot = (value: unknown) => `${JSON.stringify(value, null, 2)}\n`;

const catalog = await readJson<CatalogItem[]>("snapshots/catalogue-items.json");
const wfmItems = await readJson<WfmItem[]>("snapshots/market-items.json");
const dropData = await readJson<unknown>("fixtures/baseline/drop-data.json");

describe("frontend joins on the baseline data", () => {
  it("builds prime sets from display names", async () => {
    await expect(snapshot(buildSets(catalog))).toMatchFileSnapshot("snapshots/prime-sets.json");
  });

  it("maps display names to market slugs", async () => {
    const lookup = Object.fromEntries([...buildWfmLookup(wfmItems)].sort(([a], [b]) => a.localeCompare(b)));
    await expect(snapshot(lookup)).toMatchFileSnapshot("snapshots/market-slugs.json");
  });

  it("parses the drop data relics", async () => {
    await expect(snapshot(parseDropData(dropData))).toMatchFileSnapshot("snapshots/drop-data.json");
  });

  it("matches relic rewards to catalogue items by name", async () => {
    const index = buildCatalogIndex(catalog);
    const names = [...new Set(parseDropData(dropData).flatMap((relic) => relic.rewards.map((r) => r.itemName)))].sort();
    const matches = Object.fromEntries(names.map((name) => [name, findRewardItem(name, index)?.unique_name ?? null]));
    await expect(snapshot(matches)).toMatchFileSnapshot("snapshots/reward-items.json");
  });
});
