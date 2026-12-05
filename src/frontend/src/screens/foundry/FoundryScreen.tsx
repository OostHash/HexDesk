import { RefreshCw } from "lucide-react";
import { useState } from "react";
import { useFoundryProgress } from "../../api/foundry";
import { useQuantities } from "../../api/inventory";
import { DEFAULT_FOUNDRY_FILTERS, FOUNDRY_CATEGORIES, patchFilters, type FoundryFilters, type Progress } from "../../domain/foundry";
import { Button } from "../../primitives/actions";
import { Alert } from "../../primitives/display";
import { SidebarItem } from "../../primitives/navigation";
import { EquipmentPanel } from "./EquipmentPanel";
import { RecipeHost } from "./RecipeModal";

const progressLabel = (p: Progress | undefined) => (p ? `${p.done.toLocaleString("en-US")}/${p.total.toLocaleString("en-US")}` : "");

/**
 * Foundry: what you can build and what it takes. The navigator picks the
 * equipment type; every item opens the same recipe modal.
 */
export function FoundryScreen() {
  const [filters, setFilters] = useState<FoundryFilters>(DEFAULT_FOUNDRY_FILTERS);
  const [openId, setOpenId] = useState<string | null>(null);
  const { isError, refetch } = useQuantities();
  const equipment = useFoundryProgress();

  return (
    <div className="flex min-h-0 flex-1">
      <nav aria-label="Foundry" className="flex w-52 shrink-0 flex-col gap-3 overflow-y-auto border-e border-border p-2">
        <section aria-labelledby="nav-equipment" className="flex flex-col gap-0.5">
          <h2 id="nav-equipment" className="px-3 pt-1 pb-0.5 text-xs text-muted">
            Equipment
          </h2>
          <ul className="flex flex-col gap-0.5">
            {FOUNDRY_CATEGORIES.map((c) => (
              <li key={c}>
                <SidebarItem
                  active={filters.activeCat === c}
                  label={c}
                  badge={<span className="text-xs text-muted tabular-nums">{progressLabel(equipment[c])}</span>}
                  onClick={() => {
                    if (filters.activeCat !== c) setFilters(patchFilters(filters, { activeCat: c }));
                  }}
                />
              </li>
            ))}
          </ul>
        </section>
      </nav>

      <div className="flex min-h-0 min-w-0 flex-1 flex-col">
        {isError && (
          <div className="shrink-0 px-4 pt-3">
            <Alert
              tone="warning"
              title="Could not load your inventory"
              action={
                <Button
                  size="sm"
                  leadingIcon={RefreshCw}
                  onClick={() => {
                    void refetch();
                  }}
                >
                  Retry
                </Button>
              }
            >
              Progress is shown as if nothing is owned.
            </Alert>
          </div>
        )}
        <EquipmentPanel
          filters={filters}
          onFiltersChange={setFilters}
          onOpen={(item) => {
            setOpenId(item.unique_name);
          }}
        />
      </div>

      <RecipeHost
        openId={openId}
        onClose={() => {
          setOpenId(null);
        }}
      />
    </div>
  );
}
