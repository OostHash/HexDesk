import { RefreshCw } from "lucide-react";
import { useMemo } from "react";
import { useFoundryProgress } from "../../api/foundry";
import { useQuantities } from "../../api/inventory";
import { DEFAULT_FOUNDRY_FILTERS, foundryCategories, patchFilters, type FoundryFilters } from "../../domain/foundry";
import { InventorySidebar } from "../../patterns/InventorySidebar";
import { Button } from "../../primitives/actions";
import { Alert } from "../../primitives/display";
import { createFilterStore } from "../../state/filterStore";
import { openItemInfo } from "../../state/itemInfo";
import { EquipmentPanel } from "./EquipmentPanel";

const allCategory = DEFAULT_FOUNDRY_FILTERS.activeCat;
const filterStore = createFilterStore<FoundryFilters>(DEFAULT_FOUNDRY_FILTERS);

/**
 * Foundry: what you can build and what it takes. The navigator picks the
 * equipment type; every item opens its recipe in the shared item window.
 */
export function FoundryScreen() {
  const [stored, setFilters] = filterStore.useFilters();
  const { isError, refetch } = useQuantities();
  const equipment = useFoundryProgress();
  const categories = foundryCategories(equipment);

  // A category without items is not in the navigator, so all categories show instead.
  const gone = equipment[allCategory] !== undefined && stored.activeCat !== allCategory && !categories.includes(stored.activeCat);
  const filters = useMemo(() => (gone ? { ...stored, activeCat: allCategory } : stored), [gone, stored]);

  const categoryRow = (category: string) => {
    const progress = equipment[category];
    return {
      id: category,
      label: category || "General",
      active: filters.activeCat === category,
      badge: progress && (
        <span className="text-xs text-muted tabular-nums">
          {progress.done.toLocaleString("en-US")} / {progress.total.toLocaleString("en-US")}
        </span>
      ),
      onSelect: () => {
        if (filters.activeCat !== category) setFilters((previous) => patchFilters(previous, { activeCat: category }));
      },
    };
  };

  return (
    <div className="flex min-h-0 flex-1">
      <InventorySidebar
        label="Foundry"
        all={categoryRow(allCategory)}
        sections={categories.length > 0 ? [{ id: "equipment", rows: categories.map(categoryRow) }] : []}
      />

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
            openItemInfo({ uniqueName: item.unique_name, name: item.name, category: item.category }, "crafting");
          }}
        />
      </div>
    </div>
  );
}
