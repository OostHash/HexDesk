import { useState } from "react";
import { usePresetManager } from "../../api/presets";
import type { PresetModule } from "../../domain/filterPresets";
import { useSellFrom } from "../../api/settings";
import { RECENT_WINDOW_LABEL, RECENT_WINDOWS, recentWindowFrom, type SellFromTable } from "../../domain/inventory";
import { PresetList } from "../../patterns/PresetBar";
import { FormField, Input, Select } from "../../primitives/forms";
import { SettingsGroup, SwitchRow, useSettingsFile } from "./parts";

/** Every page with presets, in navigation order. */
const PAGES: ReadonlyArray<{ value: PresetModule; label: string }> = [
  { value: "inventory", label: "Inventory: Items" },
  { value: "sets", label: "Inventory: Prime Sets" },
  { value: "mods", label: "Inventory: Mods & Arcanes" },
  { value: "syndicates", label: "Inventory: Syndicates" },
  { value: "labs", label: "Inventory: Labs" },
  { value: "vendors", label: "Inventory: Vendors" },
  { value: "foundry", label: "Foundry: Equipment" },
  { value: "relics", label: "Relics: Browser" },
  { value: "planner", label: "Relics: Planner" },
  { value: "market", label: "Market: Listings" },
];

/** What "Changed recently" covers in Inventory: the filter, the recent sort and the change badges. */
function RecentWindowGroup() {
  const { settings, set } = useSettingsFile();
  return (
    <SettingsGroup title="Changed recently">
      <FormField
        layout="row"
        label="Counts changes from"
        description="Used by the Changed recently filter and sort in Inventory, and by the change badge on items."
      >
        <Select
          className="w-56"
          value={recentWindowFrom(settings.recentWindow)}
          onChange={(event) => {
            set({ recentWindow: event.target.value });
          }}
        >
          {RECENT_WINDOWS.map((value) => (
            <option key={value} value={value}>
              {RECENT_WINDOW_LABEL[value]}
            </option>
          ))}
        </Select>
      </FormField>
    </SettingsGroup>
  );
}

type SellFromFieldProps = { tier: number; value: number; range: Pick<SellFromTable, "min" | "max">; onCommit: (price: number) => void };

/** A typed price as a whole number within the range; `value` when the text is not a number. */
const typedPrice = (draft: string, value: number, { min, max }: SellFromFieldProps["range"]) => {
  const n = draft.trim() === "" ? NaN : Number(draft);
  return Number.isFinite(n) ? Math.min(max, Math.max(min, Math.round(n))) : value;
};

function SellFromField({ tier, value, range, onCommit }: SellFromFieldProps) {
  // The parent keys this field by value, so a saved value resets the draft.
  const [draft, setDraft] = useState(String(value));
  return (
    <FormField layout="row" label={`${String(tier)} ducats`}>
      <span className="flex items-center gap-2 text-xs text-muted">
        Sell from
        <Input
          type="number"
          size="sm"
          className="w-20 text-end tabular-nums"
          aria-label={`Sell ${String(tier)}-ducat parts from, in platinum`}
          min={range.min}
          max={range.max}
          value={draft}
          onChange={(event) => {
            setDraft(event.target.value);
          }}
          onBlur={() => {
            const price = typedPrice(draft, value, range);
            setDraft(String(price));
            if (price !== value) onCommit(price);
          }}
        />
        platinum
      </span>
    </FormField>
  );
}

/** Per ducat value, from which price Prime Sets marks a part as better sold than traded for ducats. */
function SellFromGroup() {
  const { set } = useSettingsFile();
  const { data } = useSellFrom();
  if (!data) return null;
  const { table, tiers } = data;
  return (
    <SettingsGroup title="Ducats or platinum">
      <p className="px-1 text-xs text-muted">
        Prime Sets marks a part's price when it sells for at least this much, and its ducats when it sells for less: then Baro Ki'Teer is the better
        deal.
      </p>
      {tiers.map((tier) => (
        <SellFromField
          key={`${String(tier)}-${String(table[tier] ?? "")}`}
          tier={tier}
          value={table[tier] ?? data.min}
          range={data}
          onCommit={(price) => {
            set({ sellFrom: { ...table, [tier]: price } });
          }}
        />
      ))}
    </SettingsGroup>
  );
}

export function FiltersTab() {
  const [page, setPage] = useState<PresetModule>("inventory");
  const manager = usePresetManager(page);
  const pageLabel = PAGES.find((p) => p.value === page)?.label ?? page;
  return (
    <>
      <RecentWindowGroup />
      <SellFromGroup />
      <SettingsGroup title="Filter presets">
        <SwitchRow
          label="Restore previous filters on active preset click"
          description="Clicking an active pinned preset again restores the filters from before it, instead of clearing them."
          checked={manager.restorePrevious}
          onCheckedChange={manager.setRestorePrevious}
        />
        <FormField layout="row" label="Page" description="Manage saved and pinned presets for one page.">
          <Select
            className="w-56"
            value={page}
            onChange={(event) => {
              setPage(event.target.value as PresetModule);
            }}
          >
            {PAGES.map((p) => (
              <option key={p.value} value={p.value}>
                {p.label}
              </option>
            ))}
          </Select>
        </FormField>
      </SettingsGroup>
      <SettingsGroup title={`${pageLabel} presets`}>
        <div>
          <PresetList model={manager} />
        </div>
      </SettingsGroup>
    </>
  );
}
