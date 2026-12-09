import type { StoreStanding, SyndicateItem, SyndicateStore } from "../../domain/completionist";
import type { Fixture } from "./scenario";

/**
 * Syndicates, labs and weapons covering every status: complete, blueprint,
 * Helminth (subsumed) and missing; weapons in several families, with and
 * without a level cap above 30. No image names, so the fallback is used and
 * screenshots never depend on the network.
 */

/** A store item as the catalogue lists it; the backend adds its status, rank and whether it can be bought (see index.ts). */
export type RawSyndicateItem = Omit<SyndicateItem, "status" | "merchant" | "rank" | "rank_order" | "rank_number" | "can_buy">;
/** A store as the catalogue lists it, with the player's standing from the scan. */
export type RawSyndicateStore = Pick<SyndicateStore, "name" | "npc" | "location" | "availability"> & {
  items: RawSyndicateItem[];
  standing?: StoreStanding;
};

/** A fixed scan time, so screenshots do not change from day to day. */
const READ_AT = Date.UTC(2026, 0, 15, 12, 0, 0);

const item = (unique_name: string, name: string, category: string, tier: string, extra: Partial<RawSyndicateItem> = {}): RawSyndicateItem => ({
  unique_name,
  name,
  category,
  tier,
  owned: 0,
  result_owned: 0,
  standing: null,
  quantity: 1,
  ...extra,
});

export const OWNED_QUANTITIES: Record<string, number> = {
  "/Mods/Syndicate/Meridian/Battle": 1,
  "/Mods/Syndicate/Meridian/Sigil": 1,
  "/Weapons/Meridian/VaykorHekBP": 1,
  "/Weapons/Meridian/VaykorMarelok": 1,
  "/Mods/Syndicate/Cavia/Plate": 1,
  "/Lab/Tenno/Banshee": 1,
  "/Weapons/Primary/Braton": 1,
  "/Weapons/Primary/BratonPrime": 1,
};

export const MASTERY: Record<string, number> = {
  "/Weapons/Primary/Braton": 30,
  "/Weapons/Primary/BratonPrime": 30,
  "/Weapons/Primary/KuvaBramma": 34,
  "/Weapons/Primary/Soma": 12,
  "/Weapons/Secondary/Lato": 30,
  "/Weapons/Ostron/Melee/Plague": 30,
};

export const CONSUMED_SUITS = ["/Warframes/Rhino"];

const syndicates: RawSyndicateStore[] = [
  {
    name: "Steel Meridian",
    standing: { standing: 30000, rank: 2, rank_title: "Valiant", daily_left: 12000, read_at: READ_AT },
    items: [
      item("/Mods/Syndicate/Meridian/Battle", "Scattered Justice", "Mods", "Brave", { standing: 25000 }),
      item("/Mods/Syndicate/Meridian/Sigil", "Steel Meridian Sigil", "Sigils", "Brave", { standing: 1000 }),
      item("/Weapons/Meridian/VaykorHekBP", "Vaykor Hek Blueprint", "Primary", "General", {
        result_unique: "/Weapons/Meridian/VaykorHek",
        standing: 125000,
      }),
      item("/Weapons/Meridian/VaykorMarelokBP", "Vaykor Marelok Blueprint", "Secondary", "General", {
        result_unique: "/Weapons/Meridian/VaykorMarelok",
        standing: 125000,
      }),
      item("/Mods/Syndicate/Meridian/Justice", "Justice Blades", "Mods", "Valiant", { standing: 25000 }),
      item("/Mods/Syndicate/Meridian/Vigorous", "Vigorous Swap", "Mods", "Defender", { standing: 50000 }),
    ],
  },
  {
    name: "Arbiters of Hexis",
    items: [
      item("/Mods/Syndicate/Arbiters/Truth", "Gilded Truth", "Mods", "Principled"),
      item("/Weapons/Arbiters/TelosBoltorBP", "Telos Boltor Blueprint", "Primary", "Maxim", { result_unique: "/Weapons/Arbiters/TelosBoltor" }),
    ],
  },
  {
    name: "Cavia",
    npc: "Bird 3",
    location: "Sanctum Anatomica, Deimos",
    availability: "permanent",
    items: [
      item("/Mods/Syndicate/Cavia/Plate", "Melee Duplicate", "Mods", "Researcher"),
      item("/Mods/Syndicate/Cavia/Strike", "Sanctum Strike", "Melee", "Expert"),
    ],
  },
];

const labs: RawSyndicateStore[] = [
  {
    name: "Tenno Lab",
    items: [
      item("/Lab/Tenno/BansheeBP", "Banshee Blueprint", "Warframes", "Warframes", { result_unique: "/Lab/Tenno/Banshee" }),
      item("/Lab/Tenno/RhinoBP", "Rhino Blueprint", "Warframes", "Warframes", { result_unique: "/Warframes/Rhino" }),
      item("/Lab/Tenno/Glaive", "Glaive", "Melee", "Melee"),
    ],
  },
];

export const syndicateStores: Fixture<RawSyndicateStore[]> = { default: () => syndicates, empty: () => [] };
export const researchLabStores: Fixture<RawSyndicateStore[]> = { default: () => labs, empty: () => [] };
export const savedInventory: Fixture<{ consumedSuits: string[] }> = {
  default: () => ({ consumedSuits: CONSUMED_SUITS }),
  empty: () => ({ consumedSuits: [] }),
};
