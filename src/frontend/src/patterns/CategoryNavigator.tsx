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
  return (
    <InventorySidebar
      label="Categories"
      heading="Categories"
      className="border-t"
      sections={[
        {
          id: "categories",
          rows: [
            {
              id: "all",
              label: "All categories",
              active: value === null,
              onSelect: () => {
                onChange(null);
              },
            },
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
