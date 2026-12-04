import type { CatalogItem, DropReward, Rarity, RelicDrop } from "../../domain/relics";
import type { Fixture } from "./scenario";

/**
 * 40 relics over four eras (more than one page of 30), each with the real
 * 3 common / 2 uncommon / 1 rare layout. Covers owned and unowned relics,
 * vaulted and unvaulted, owned parts, mastered (complete) primes and Forma.
 */

const ERAS = ["Lith", "Meso", "Neo", "Axi"] as const;
const PRIMES = ["Ash", "Braton", "Burston", "Ember", "Frost", "Galatine", "Loki", "Mag", "Nova", "Paris"] as const;
const PARTS = ["Blueprint", "Barrel", "Receiver", "Stock", "Systems Blueprint"] as const;

/** A reward as the catalogue resolves it; the backend adds what is owned (see index.ts). */
export type RawReward = Omit<DropReward, "owned" | "parentComplete" | "completeIgnoringFormaKuva">;
/** A relic as the catalogue lists it; the backend adds what is owned (see index.ts). */
export type RawRelic = Omit<RelicDrop, "rewards" | "owned" | "complete" | "completeIgnoringFormaKuva"> & { rewards: RawReward[] };

const relics: RawRelic[] = [];
const items: CatalogItem[] = [];

PRIMES.forEach((prime, p) => {
  items.push({ unique_name: `/Prime/${prime}`, name: `${prime} Prime`, category: "Primary", vaulted: null, ducats: null });
  for (const part of PARTS) {
    items.push({
      unique_name: `/Prime/${prime}/${part}`,
      name: `${prime} Prime ${part}`,
      category: "Misc",
      ducats: 15 + ((p * 7 + part.length) % 6) * 15,
    });
  }
});
items.push({ unique_name: "/Forma", name: "Forma Blueprint", category: "Misc", ducats: null });

/** A reward as get_relics resolves it: by unique name, with its ducats and prime parent. */
function reward(itemName: string, rarity: Rarity): RawReward {
  const item = items.find((x) => x.name === itemName);
  const prime = itemName.endsWith(" Prime Blueprint") ? itemName.slice(0, -" Blueprint".length) : null;
  const parent = items.find((x) => x.category === "Primary" && itemName.startsWith(`${x.name} `));
  return {
    uniqueName: item?.unique_name ?? itemName,
    itemName,
    rarity,
    ducats: item?.ducats ?? null,
    builds: prime ? (items.find((x) => x.name === prime)?.unique_name ?? null) : null,
    parent: parent?.unique_name ?? null,
  };
}

ERAS.forEach((era, e) => {
  for (let i = 1; i <= 10; i++) {
    const name = `${String.fromCharCode(65 + ((i + e) % 26))}${String(i)}`;
    const a = PRIMES[(i + e) % PRIMES.length] ?? "Ash";
    const b = PRIMES[(i + e + 3) % PRIMES.length] ?? "Braton";
    const c = PRIMES[(i + e + 6) % PRIMES.length] ?? "Burston";
    const refinements = ["Intact", "Exceptional", "Flawless", "Radiant"];
    relics.push({
      uniqueName: `/Relics/${era}${name}Intact`,
      tier: era,
      relicName: name,
      fullName: `${era} ${name}`,
      vaulted: (i + e) % 3 === 0,
      refinements: refinements.map((r) => `/Relics/${era}${name}${r}`),
      rewards: [
        reward("Forma Blueprint", "Common"),
        reward(`${a} Prime Blueprint`, "Common"),
        reward(`${b} Prime Barrel`, "Common"),
        reward(`${c} Prime Receiver`, "Uncommon"),
        reward(`${a} Prime Stock`, "Uncommon"),
        reward(`${b} Prime Systems Blueprint`, "Rare"),
      ],
    });
    for (const refinement of refinements) {
      items.push({
        unique_name: `/Relics/${era}${name}${refinement}`,
        name: `${era} ${name} ${refinement}`,
        category: "Relics",
        vaulted: (i + e) % 3 === 0,
      });
    }
  }
});

/** Some relics in several refinements, a few parts, one complete prime. */
export const RELIC_QUANTITIES: Record<string, number> = {
  "/Relics/LithB1Intact": 4,
  "/Relics/LithB1Radiant": 1,
  "/Relics/LithC2Intact": 2,
  "/Relics/MesoE3Flawless": 3,
  "/Relics/NeoH5Intact": 7,
  "/Relics/AxiJ6Exceptional": 1,
  "/Prime/Braton/Blueprint": 1,
  "/Prime/Loki/Barrel": 1,
};

/** Mastered primes count as complete for their parts. */
export const RELIC_MASTERY: Record<string, number> = { "/Prime/Ember": 30, "/Prime/Ash": 30 };

export const allItems: Fixture<CatalogItem[]> = { default: () => items, empty: () => [] };
export const relicList: Fixture<RawRelic[]> = { default: () => relics, empty: () => [] };
/** A prime with its parts as the catalogue builds it; the backend adds ownership (see index.ts). */
export type RawPrimeSet = { name: string; parent: CatalogItem; parts: CatalogItem[] };

/** Each fixture prime with its five parts, as get_prime_sets builds them from the recipes. */
export const primeSets: Fixture<RawPrimeSet[]> = {
  default: () =>
    PRIMES.flatMap((prime) => {
      const parent = items.find((i) => i.unique_name === `/Prime/${prime}`);
      const parts = PARTS.flatMap((part) => items.filter((i) => i.unique_name === `/Prime/${prime}/${part}`));
      return parent ? [{ name: parent.name, parent, parts }] : [];
    }),
  empty: () => [],
};
export const wfmItems: Fixture<Array<{ id: string; item_name: string; url_name: string }>> = {
  default: () =>
    items
      .filter((i) => i.category === "Misc")
      .map((i) => ({ id: i.unique_name, item_name: i.name, url_name: i.name.toLowerCase().replace(/[^a-z0-9]+/g, "_") })),
  empty: () => [],
};
export const wfmPrices: Fixture<Record<string, number | null>> = {
  default: () =>
    Object.fromEntries(
      items
        .filter((i) => i.category === "Misc")
        .map((i, n) => [i.name.toLowerCase().replace(/[^a-z0-9]+/g, "_"), n % 4 === 0 ? null : 3 + ((n * 11) % 40)]),
    ),
  empty: () => ({}),
};
