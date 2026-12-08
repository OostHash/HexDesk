import { InventorySidebar } from "./InventorySidebar";

/** A second navigation list for categories within the selected collection. */
export function CategoryNavigator({
  options,
  value,
  onChange,
}: {
  options: readonly { key: string; complete: number; total: number }[];
  value: string | null;
  onChange: (value: string | null) => void;
}) {
  if (options.length === 0) return null;
  const complete = options.reduce((sum, option) => sum + option.complete, 0);
  const total = options.reduce((sum, option) => sum + option.total, 0);
  return (
    <InventorySidebar
      label="Categories"
      className="border-t xl:border-s xl:border-t-0"
      all={{
        id: "all",
        label: "All",
        active: value === null,
        badge: (
          <span className="text-xs text-muted tabular-nums">
            {complete.toLocaleString("en-US")} / {total.toLocaleString("en-US")}
          </span>
        ),
        onSelect: () => {
          onChange(null);
        },
      }}
      sections={[
        {
          id: "categories",
          rows: [
            ...options.map(({ key, complete, total }) => ({
              id: `category:${key}`,
              label: key || "General",
              active: value === key,
              badge: (
                <span className="text-xs text-muted tabular-nums">
                  {complete.toLocaleString("en-US")} / {total.toLocaleString("en-US")}
                </span>
              ),
              onSelect: () => {
                onChange(key);
              },
            })),
          ],
        },
      ]}
    />
  );
}
