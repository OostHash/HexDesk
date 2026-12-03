import type { ModInfo } from "../../domain/inventory";
import type { CardMeta } from "../../domain/items";

/** WFCD's mod and arcane types to the navigator's group ids, as `hexdesk-data` maps them. */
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

type Item = { category: string; unique_name: string; copies: { by_rank: Readonly<Record<string, number>> } | null };

/** The backend's mod info (`with_mod_info` in src/backend/crates/data/src/summary.rs) for a fixture item; undefined for other items. */
export function modInfo(item: Item, meta: CardMeta | undefined): ModInfo | undefined {
  if (item.category !== "Mods" && item.category !== "Arcanes") return undefined;
  const id = item.unique_name;
  const riven = id.includes("/Upgrades/Mods/Randomized/");
  const type = riven
    ? "mod-riven"
    : id.includes("/Upgrades/Mods/Aura/")
      ? "mod-aura"
      : ((meta && MOD_TYPE_GROUP[meta.type_name]) ?? (item.category === "Arcanes" ? "arcane-other" : "mod-other"));
  const exilus = item.category === "Mods" && meta !== undefined && (meta.utility || meta.exilus);
  const groups = ["all", item.category === "Arcanes" ? "arcanes" : "mods", type, ...(exilus ? ["mod-exilus"] : [])];
  const maxRank = meta?.max_rank ?? 0;
  const ranks = Object.entries(item.copies?.by_rank ?? {})
    .filter(([, n]) => n > 0)
    .map(([r]) => Number(r));
  return {
    groups,
    exilus,
    incomplete: maxRank > 0 && ranks.length > 0 && ranks.every((r) => r < maxRank),
    veiled_riven: riven && id.includes("/Randomized/Raw"),
  };
}
