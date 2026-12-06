import { ChevronDown, ChevronRight } from "lucide-react";
import { useId, useState, type ReactNode } from "react";
import { SidebarItem } from "../primitives/navigation";

export type InventorySidebarRow = {
  id: string;
  label: ReactNode;
  badge?: ReactNode;
  active: boolean;
  onSelect: () => void;
};

export type InventorySidebarSection = {
  id: string;
  label?: ReactNode;
  rows: readonly InventorySidebarRow[];
};

export type InventorySidebarBranch = {
  id: string;
  label: ReactNode;
  badge?: ReactNode;
  active: boolean;
  defaultExpanded?: boolean;
  rows: readonly InventorySidebarRow[];
  onSelect?: () => void;
};

/** Shared Inventory sidebar for flat lists, labeled sections and expandable trees. */
export function InventorySidebar({
  label,
  all,
  sections = [],
  branches = [],
  footer,
}: {
  label: string;
  all?: InventorySidebarRow | undefined;
  sections?: readonly InventorySidebarSection[] | undefined;
  branches?: readonly InventorySidebarBranch[] | undefined;
  footer?: ReactNode | undefined;
}) {
  const id = useId();
  const activeBranchKey = branches
    .filter((branch) => branch.rows.some((row) => row.active))
    .map((branch) => branch.id)
    .join("\0");
  const [navigation, setNavigation] = useState(() => ({
    activeBranchKey,
    expanded: new Set<string>(branches.filter((branch) => branch.defaultExpanded).map((branch) => branch.id)),
  }));
  if (navigation.activeBranchKey !== activeBranchKey) {
    const activeIds = activeBranchKey ? activeBranchKey.split("\0") : [];
    setNavigation((current) => ({
      activeBranchKey,
      expanded: new Set([...current.expanded, ...activeIds]),
    }));
  }
  const expanded = navigation.expanded;

  const renderRows = (rows: readonly InventorySidebarRow[]) => (
    <ul className="flex flex-col gap-0.5">
      {rows.map((row) => (
        <li key={row.id}>
          <SidebarItem active={row.active} label={row.label} badge={row.badge} onClick={row.onSelect} />
        </li>
      ))}
    </ul>
  );

  return (
    <nav aria-label={label} className="flex w-56 shrink-0 flex-col gap-0.5 overflow-y-auto border-e border-border p-2">
      {all && renderRows([all])}
      {all && (sections.length > 0 || branches.length > 0) && <div aria-hidden="true" className="mx-2 my-1 border-t border-border" />}
      {sections.map((section) => (
        <section key={section.id} className="flex flex-col gap-0.5">
          {section.label && <h2 className="px-3 pt-1 pb-0.5 text-xs text-muted">{section.label}</h2>}
          {renderRows(section.rows)}
        </section>
      ))}
      {branches.map((branch, index) => {
        const listId = `${id}-${String(index)}`;
        const isExpanded = expanded.has(branch.id);
        const Chevron = isExpanded ? ChevronDown : ChevronRight;

        return (
          <section key={branch.id} className="flex flex-col gap-0.5">
            <SidebarItem
              active={branch.active}
              icon={Chevron}
              label={branch.label}
              badge={branch.badge}
              aria-expanded={isExpanded}
              aria-controls={listId}
              onClick={() => {
                setNavigation((current) => {
                  const next = new Set(current.expanded);
                  if (next.has(branch.id)) next.delete(branch.id);
                  else next.add(branch.id);
                  return { ...current, expanded: next };
                });
                branch.onSelect?.();
              }}
            />
            {isExpanded && (
              <ul
                id={listId}
                className="relative ms-5 flex flex-col gap-0.5 ps-2 before:absolute before:start-0 before:top-0 before:bottom-[calc(var(--hex-control-md)/2)] before:border-s before:border-border before:content-['']"
              >
                {branch.rows.map((row) => (
                  <li
                    key={row.id}
                    className="relative before:absolute before:start-[-0.5rem] before:top-1/2 before:w-2 before:border-t before:border-border"
                  >
                    <SidebarItem active={row.active} label={row.label} badge={row.badge} onClick={row.onSelect} />
                  </li>
                ))}
              </ul>
            )}
          </section>
        );
      })}
      {footer}
    </nav>
  );
}
