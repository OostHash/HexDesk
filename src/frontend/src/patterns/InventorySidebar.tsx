import { ChevronDown, ChevronRight } from "lucide-react";
import { Fragment, useId, useState, type CSSProperties, type ReactNode } from "react";
import { IconButton } from "../primitives/actions";
import { ResizeHandle } from "../primitives/behavior/ResizeHandle";
import type { PageSizeScreen } from "./PageSize";
import { cn } from "../primitives/cn";
import { SidebarItem } from "../primitives/navigation";

export type InventorySidebarRow = {
  id: string;
  label: ReactNode;
  badge?: ReactNode;
  active: boolean;
  onSelect: () => void;
  /** In a branch: a subheading shown above the first row that has it. */
  section?: string | undefined;
};

export type InventorySidebarSection = {
  id: string;
  label?: ReactNode;
  rows: readonly InventorySidebarRow[];
};

export type InventorySidebarBranch = {
  id: string;
  label: string;
  badge?: ReactNode;
  active: boolean;
  defaultExpanded?: boolean;
  rows: readonly InventorySidebarRow[];
  onSelect: () => void;
};

/** Width of the first navigator in px; the user drags it, the screen remembers it. */
const NAV_WIDTH = { min: 176, max: 480, initial: 224 } as const;

const navWidthKey = (screen: PageSizeScreen) => `ff-nav-width-${screen}`;

const readNavWidth = (screen: PageSizeScreen): number => {
  try {
    const v = Number(localStorage.getItem(navWidthKey(screen)));
    return Number.isInteger(v) && v >= NAV_WIDTH.min && v <= NAV_WIDTH.max ? v : NAV_WIDTH.initial;
  } catch {
    return NAV_WIDTH.initial;
  }
};

/**
 * Stacks navigators on narrower layouts and gives them separate columns on
 * wide layouts. The first navigator's width can be dragged, so long names fit.
 */
export function InventorySidebarStack({ screen, children }: { screen: PageSizeScreen; children: ReactNode }) {
  const [width, setWidth] = useState(() => readNavWidth(screen));
  return (
    <div
      style={{ "--hex-nav-w": `${String(width)}px` } as CSSProperties}
      className="relative grid min-h-0 w-(--hex-nav-w) shrink-0 grid-rows-[fit-content(55%)_minmax(0,1fr)] overflow-hidden border-e border-border xl:w-[calc(var(--hex-nav-w)+14rem)] xl:grid-cols-[var(--hex-nav-w)_14rem] xl:grid-rows-1 [&>nav]:min-h-0 [&>nav]:w-full [&>nav]:border-e-0"
    >
      {children}
      <ResizeHandle
        label="Navigator width"
        axis="x"
        value={width}
        min={NAV_WIDTH.min}
        max={NAV_WIDTH.max}
        onValueChange={setWidth}
        onValueCommit={(value) => {
          try {
            localStorage.setItem(navWidthKey(screen), String(value));
          } catch {
            // Storage full or blocked: the width still holds for this session.
          }
        }}
        className="absolute inset-y-0 start-[calc(var(--hex-nav-w)-0.375rem)] z-(--hex-z-sticky) w-1.5"
      />
    </div>
  );
}

/** Shared Inventory sidebar for flat lists, labeled sections and expandable trees. */
export function InventorySidebar({
  label,
  all,
  sections = [],
  branches = [],
  footer,
  heading,
  className,
}: {
  label: string;
  all?: InventorySidebarRow | undefined;
  sections?: readonly InventorySidebarSection[] | undefined;
  branches?: readonly InventorySidebarBranch[] | undefined;
  footer?: ReactNode | undefined;
  heading?: string;
  className?: string;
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

  const setBranchExpanded = (branchId: string, open?: boolean) => {
    setNavigation((current) => {
      const next = new Set(current.expanded);
      if (open ?? !next.has(branchId)) next.add(branchId);
      else next.delete(branchId);
      return { ...current, expanded: next };
    });
  };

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
    <nav aria-label={label} className={cn("flex w-56 shrink-0 flex-col gap-0.5 overflow-y-auto border-e border-border p-2", className)}>
      {heading && <h2 className="px-3 pt-1 pb-0.5 text-xs text-muted">{heading}</h2>}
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
            <div className="flex items-center gap-0.5">
              <IconButton
                icon={Chevron}
                size="sm"
                label={`${isExpanded ? "Collapse" : "Expand"} ${branch.label}`}
                aria-expanded={isExpanded}
                aria-controls={listId}
                onClick={() => {
                  setBranchExpanded(branch.id);
                }}
              />
              <SidebarItem
                active={branch.active}
                label={branch.label}
                badge={branch.badge}
                aria-expanded={isExpanded}
                aria-controls={listId}
                onClick={() => {
                  if (branch.active) {
                    setBranchExpanded(branch.id);
                    return;
                  }
                  branch.onSelect();
                  if (!isExpanded) setBranchExpanded(branch.id, true);
                }}
                className="min-w-0 flex-1 ps-1"
              />
            </div>
            <div id={listId} hidden={!isExpanded}>
              {isExpanded && (
                <ul className="relative ms-5 flex flex-col gap-0.5 ps-2 before:absolute before:start-0 before:top-0 before:bottom-[calc(var(--hex-control-md)/2)] before:border-s before:border-border before:content-['']">
                  {branch.rows.map((row, rowIndex) => (
                    <Fragment key={row.id}>
                      {row.section !== undefined && row.section !== branch.rows[rowIndex - 1]?.section && (
                        <li className="px-3 pt-1.5 pb-0.5 text-xs text-muted">{row.section}</li>
                      )}
                      <li className="relative before:absolute before:start-[-0.5rem] before:top-1/2 before:w-2 before:border-t before:border-border">
                        <SidebarItem active={row.active} label={row.label} badge={row.badge} onClick={row.onSelect} />
                      </li>
                    </Fragment>
                  ))}
                </ul>
              )}
            </div>
          </section>
        );
      })}
      {footer}
    </nav>
  );
}
