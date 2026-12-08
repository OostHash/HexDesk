import type { ItemUpgrades } from "../../domain/foundry";
import type { CatalogItem } from "../../domain/relics";

/**
 * Foundry: one item per card state (missing, partial with blueprint and
 * relic, ready, owned + mastered with Forma and shards, subsumed, building,
 * Lich weapon, acquired in-game) and enough fillers for two pages.
 */
/** A craftable item as the catalogue lists it; the backend adds ownership (see index.ts). */
export type RawFoundryItem = CatalogItem & { source_type?: string };

/** A recipe part as the catalogue has it; the backend adds ownership and relics (see index.ts). */
export type RawPart = { unique_name: string; name: string; count: number; result_count: number; components: RawPart[] };

const part = (unique_name: string, name: string, count = 1, components: RawPart[] = []): RawPart => ({
  unique_name,
  name,
  count,
  result_count: 1,
  components,
});

const FILLER_NAMES = [
  "Skana",
  "Bo",
  "Kronen",
  "Nikana",
  "Galatine",
  "Orthos",
  "Dual Zoren",
  "Fragor",
  "Gram",
  "Scindo",
  "Tipedo",
  "Heat Sword",
  "Jat Kittag",
  "Lesion",
  "Ninkondi",
  "Ohma",
  "Pangolin Sword",
  "Plague Kripath",
  "Reaper Prime",
  "Sibear",
  "Tonbo",
  "Venka",
  "War",
  "Zenistar",
  "Kogake",
  "Hirudo",
  "Furax",
  "Ankyros",
];

export const FOUNDRY_ITEMS: RawFoundryItem[] = [
  { unique_name: "/Foundry/ExcaliburPrime", name: "Excalibur Prime", category: "Warframes", vaulted: true, masterable: true },
  { unique_name: "/Foundry/BratonPrime", name: "Braton Prime", category: "Primary", vaulted: false, masterable: true, mastery_req: 8 },
  { unique_name: "/Foundry/Volt", name: "Volt", category: "Warframes", masterable: true },
  { unique_name: "/Warframes/Rhino", name: "Rhino", category: "Warframes", masterable: true },
  { unique_name: "/Foundry/Forma", name: "Forma", category: "Miscellaneous", masterable: false },
  { unique_name: "/Foundry/KuvaBramma", name: "Kuva Bramma", category: "Primary", masterable: true, mastery_req: 13, max_level_cap: 40 },
  { unique_name: "/Foundry/ExcaliburUmbra", name: "Excalibur Umbra", category: "Warframes", masterable: true, source_type: "Quest" },
  { unique_name: "/Foundry/ExcaliburPrimeChassis", name: "Excalibur Prime Chassis", category: "Parts", vaulted: true, masterable: false },
  ...FILLER_NAMES.map((name, i) => ({
    unique_name: `/Foundry/Melee/${name.replace(/\s+/g, "")}`,
    name,
    category: "Melee",
    masterable: true,
    mastery_req: i % 9,
  })),
];

const excaliburRecipe = [
  part("/Foundry/ExcaliburPrimeBlueprint", "Excalibur Prime Blueprint"),
  part("/Foundry/ExcaliburPrimeChassis", "Excalibur Prime Chassis", 1, [
    part("/Foundry/ExcaliburPrimeChassisBlueprint", "Excalibur Prime Chassis Blueprint"),
    part("/Res/Ferrite", "Ferrite", 1000),
    part("/Res/OrokinCell", "Orokin Cell", 5),
  ]),
  part("/Foundry/ExcaliburPrimeNeuroptics", "Excalibur Prime Neuroptics", 1, [
    part("/Foundry/ExcaliburPrimeNeuropticsBlueprint", "Excalibur Prime Neuroptics Blueprint"),
    part("/Res/Neurodes", "Neurodes", 3),
    part("/Res/Plastids", "Plastids", 900),
  ]),
  part("/Foundry/ExcaliburPrimeSystems", "Excalibur Prime Systems", 1, [
    part("/Foundry/ExcaliburPrimeSystemsBlueprint", "Excalibur Prime Systems Blueprint"),
    part("/Res/OrokinCell", "Orokin Cell", 20),
  ]),
];

export const FOUNDRY_RECIPES: Record<string, RawPart[]> = {
  "/Weapons/Soma": [part("/Res/Ferrite", "Ferrite", 500), part("/Res/OrokinCell", "Orokin Cell", 2), part("/Unknown/SomaStock", "Soma Stock")],
  "/Foundry/ExcaliburPrime": excaliburRecipe,
  "/Foundry/ExcaliburPrimeChassis": excaliburRecipe[1]?.components ?? [],
  "/Foundry/BratonPrime": [
    part("/Foundry/BratonPrimeBlueprint", "Braton Prime Blueprint"),
    part("/Foundry/BratonPrimeBarrel", "Braton Prime Barrel"),
    part("/Foundry/BratonPrimeReceiver", "Braton Prime Receiver"),
    part("/Foundry/BratonPrimeStock", "Braton Prime Stock"),
  ],
  "/Foundry/Volt": [part("/Foundry/VoltBlueprint", "Volt Blueprint"), part("/Foundry/VoltChassis", "Volt Chassis")],
  "/Warframes/Rhino": [part("/Foundry/RhinoBlueprint", "Rhino Blueprint"), part("/Foundry/RhinoChassis", "Rhino Chassis")],
  "/Foundry/Forma": [part("/Foundry/FormaBlueprint", "Forma Blueprint"), part("/Res/OrokinCell", "Orokin Cell")],
  "/Foundry/KuvaBramma": [part("/Foundry/KuvaBrammaBlueprint", "Kuva Bramma Blueprint")],
  ...Object.fromEntries(
    FILLER_NAMES.map((name) => {
      const id = name.replace(/\s+/g, "");
      return [`/Foundry/Melee/${id}`, [part(`/Foundry/Melee/${id}Blueprint`, `${name} Blueprint`), part("/Res/Ferrite", "Ferrite", 500)]];
    }),
  ),
};

/** Relics in the real Bronze/Silver/Gold/Platinum form the drop map uses. */
export const FOUNDRY_RELICS: CatalogItem[] = [
  { unique_name: "/Relics/NeoS1Bronze", name: "Neo S1 Intact", category: "Relics" },
  { unique_name: "/Relics/NeoS1Gold", name: "Neo S1 Flawless", category: "Relics" },
  { unique_name: "/Relics/AxiS2Bronze", name: "Axi S2 Intact", category: "Relics" },
];

export const FOUNDRY_QUANTITIES: Record<string, number> = {
  "/Foundry/ExcaliburPrimeBlueprint": 1,
  "/Foundry/ExcaliburPrimeChassis": 1,
  "/Foundry/ExcaliburPrimeNeuropticsBlueprint": 1,
  "/Res/Neurodes": 1,
  "/Foundry/BratonPrimeBlueprint": 1,
  "/Foundry/BratonPrimeBarrel": 1,
  "/Foundry/BratonPrimeReceiver": 1,
  "/Foundry/BratonPrimeStock": 2,
  "/Foundry/Volt": 1,
  "/Warframes/Rhino": 1,
  "/Relics/NeoS1Gold": 2,
};

export const FOUNDRY_MASTERY: Record<string, number> = { "/Foundry/Volt": 30, "/Foundry/Melee/Skana": 30 };

export const FOUNDRY_CRAFTING = [{ unique_name: "/Foundry/FormaBlueprint", item_name: "Forma", completion_ms: Date.now() + 23 * 3_600_000 }];

/** Shards as the backend decodes them. */
export const FOUNDRY_SHARDS: ItemUpgrades["socketed_shards"] = {
  "/Foundry/Volt": [
    { type: "Crimson", tauforged: false, boost: "Ability Strength" },
    { type: "Amber", tauforged: true, boost: "Casting Speed" },
    { type: "Azure", tauforged: false, boost: "Health Max" },
  ],
};

export const FOUNDRY_FORMA: Record<string, number> = { "/Foundry/Volt": 3 };

export const RELIC_DROPS: Record<string, string[]> = {
  "/Foundry/ExcaliburPrimeSystemsBlueprint": ["/Relics/NeoS1Bronze", "/Relics/AxiS2Bronze"],
  "/Foundry/ExcaliburPrimeSystems": ["/Relics/NeoS1Bronze"],
  // Missing Prime Sets parts: one an owned relic drops, one only a relic you lack.
  "/Prime/Braton/Barrel": ["/Relics/NeoS1Bronze"],
  "/Prime/Braton/Receiver": ["/Relics/AxiS2Bronze"],
};
