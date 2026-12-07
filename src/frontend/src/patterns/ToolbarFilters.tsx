import { GripVertical, Pencil } from "lucide-react";
import { useRef, useState, type KeyboardEvent, type PointerEvent, type ReactNode } from "react";
import { IconButton } from "../primitives/actions";
import { cn } from "../primitives/cn";
import { Chip } from "../primitives/display";
import { FilterGroup, FiltersPopover } from "./FilterControls";
import type { PageSizeScreen } from "./PageSize";

/** One filter control that can move between a screen's menu and toolbar. */
export type ToolbarFilter = {
  /** Stored per screen; keep it stable when the label changes. */
  id: string;
  label: string;
  content: ReactNode;
};

/** Related controls stay under one heading in the Filters menu and editor. */
export type ToolbarFilterGroup = {
  label: string;
  filters: readonly ToolbarFilter[];
};

const keyOf = (screen: PageSizeScreen) => `ff-toolbar-filters-${screen}`;

const read = (screen: PageSizeScreen): string[] => {
  try {
    const stored: unknown = JSON.parse(localStorage.getItem(keyOf(screen)) ?? "[]");
    return Array.isArray(stored) ? stored.filter((id): id is string => typeof id === "string") : [];
  } catch {
    return [];
  }
};

const write = (screen: PageSizeScreen, ids: readonly string[]) => {
  try {
    localStorage.setItem(keyOf(screen), JSON.stringify(ids));
  } catch {
    // Storage full or blocked: the choice still holds for this session.
  }
};

/**
 * The filters a screen shows on its toolbar instead of in the Filters menu,
 * remembered per screen. Placement is a view choice, like the card size and
 * items per page, so it lives beside them rather than in a preset.
 */
export function useToolbarFilters(screen: PageSizeScreen) {
  const [pinned, setPinned] = useState<string[]>(() => read(screen));
  const toggle = (id: string) => {
    setPinned((current) => {
      const next = current.includes(id) ? current.filter((entry) => entry !== id) : [...current, id];
      write(screen, next);
      return next;
    });
  };
  const reorder = (source: string, target: string, edge: "before" | "after") => {
    setPinned((current) => {
      if (source === target || !current.includes(source)) return current;
      const next = current.filter((id) => id !== source);
      const targetIndex = next.indexOf(target);
      if (targetIndex < 0) return current;
      next.splice(targetIndex + (edge === "after" ? 1 : 0), 0, source);
      write(screen, next);
      return next;
    });
  };
  return [pinned, toggle, reorder] as const;
}

type DropTarget = { id: string; edge: "before" | "after" };

const dropEdge = (clientX: number, target: HTMLElement): DropTarget["edge"] => {
  const bounds = target.getBoundingClientRect();
  return clientX < bounds.left + bounds.width / 2 ? "before" : "after";
};

/**
 * A page's filters split between its menu and toolbar. The menu's edit mode
 * shows every filter as a placement chip without changing its filter value.
 */
export function ToolbarFilters({
  screen,
  active,
  groups,
  afterFilters,
  className,
}: {
  screen: PageSizeScreen;
  /** Filters that are set, for the count on the Filters button. */
  active: number;
  groups: readonly ToolbarFilterGroup[];
  /** A fixed control that stays between Filters and the placed filters. */
  afterFilters?: ReactNode;
  className?: string;
}) {
  const [pinned, toggle, reorder] = useToolbarFilters(screen);
  const [editing, setEditing] = useState(false);
  const [dragging, setDragging] = useState<string | null>(null);
  const draggingRef = useRef<{ id: string; pointerId: number } | null>(null);
  const [dropTarget, setDropTarget] = useState<DropTarget | null>(null);
  const dropTargetRef = useRef<DropTarget | null>(null);
  const filters = groups.flatMap((group) => group.filters);
  const byId = new Map(filters.map((filter) => [filter.id, filter]));
  const onToolbar = pinned.flatMap((id) => {
    const filter = byId.get(id);
    return filter ? [filter] : [];
  });
  const inMenu = groups
    .map((group) => ({ ...group, filters: group.filters.filter((filter) => !pinned.includes(filter.id)) }))
    .filter((group) => group.filters.length > 0);

  const updateDropTarget = (next: DropTarget | null) => {
    dropTargetRef.current = next;
    setDropTarget((current) => (current?.id === next?.id && current?.edge === next?.edge ? current : next));
  };
  const startDrag = (id: string, event: PointerEvent<HTMLButtonElement>) => {
    if (event.button !== 0) return;
    event.preventDefault();
    event.currentTarget.focus();
    event.currentTarget.setPointerCapture(event.pointerId);
    draggingRef.current = { id, pointerId: event.pointerId };
    setDragging(id);
    updateDropTarget(null);
  };
  const moveDrag = (event: PointerEvent<HTMLButtonElement>) => {
    const drag = draggingRef.current;
    if (!drag || drag.pointerId !== event.pointerId) return;
    event.preventDefault();
    const target = document.elementFromPoint(event.clientX, event.clientY)?.closest<HTMLElement>("[data-toolbar-filter-id]");
    const targetId = target?.dataset.toolbarFilterId;
    if (!target || !targetId || targetId === drag.id || !pinned.includes(targetId)) {
      updateDropTarget(null);
      return;
    }
    updateDropTarget({ id: targetId, edge: dropEdge(event.clientX, target) });
  };
  const endDrag = (event: PointerEvent<HTMLButtonElement>, commit: boolean) => {
    const drag = draggingRef.current;
    if (!drag || drag.pointerId !== event.pointerId) return;
    const target = dropTargetRef.current;
    draggingRef.current = null;
    setDragging(null);
    updateDropTarget(null);
    if (commit && target) reorder(drag.id, target.id, target.edge);
  };
  const moveWithKeyboard = (id: string, event: KeyboardEvent<HTMLButtonElement>) => {
    const direction = event.key === "ArrowLeft" ? -1 : event.key === "ArrowRight" ? 1 : 0;
    if (direction === 0) return;
    const index = pinned.indexOf(id);
    const target = pinned[index + direction];
    if (!target) return;
    event.preventDefault();
    reorder(id, target, direction < 0 ? "before" : "after");
  };
  return (
    <>
      <FiltersPopover active={active} className={className}>
        <div className="flex min-h-6 items-center justify-between gap-2">
          <span className="text-xs font-semibold text-muted">{editing ? "Toolbar filters" : "Filters"}</span>
          <IconButton
            icon={Pencil}
            label={editing ? "Finish editing toolbar filters" : "Edit toolbar filters"}
            pressed={editing}
            size="sm"
            onClick={() => {
              setEditing(!editing);
            }}
          />
        </div>
        {editing ? (
          <>
            <p className="text-xs text-muted">Select filters to keep visible, then drag their handles to arrange them.</p>
            {groups.map((group) => (
              <section key={group.label} className="flex flex-col gap-1">
                <h3 className="text-xs font-semibold text-muted">{group.label}</h3>
                <div className="flex flex-wrap gap-1">
                  {group.filters.map((filter) => (
                    <Chip
                      key={filter.id}
                      active={pinned.includes(filter.id)}
                      onActiveChange={() => {
                        toggle(filter.id);
                      }}
                    >
                      {filter.label}
                    </Chip>
                  ))}
                </div>
              </section>
            ))}
          </>
        ) : (
          <>
            {inMenu.map((group) => (
              <FilterGroup key={group.label} label={group.label}>
                {group.filters.map((filter) => (
                  <span key={filter.id} className="contents">
                    {filter.content}
                  </span>
                ))}
              </FilterGroup>
            ))}
            {inMenu.length === 0 && <p className="text-xs text-muted">All filters are on the toolbar.</p>}
          </>
        )}
      </FiltersPopover>
      {afterFilters}
      {onToolbar.map((filter) => (
        <div
          key={filter.id}
          role="group"
          aria-label={filter.label}
          data-toolbar-filter-id={filter.id}
          className={cn("relative flex flex-wrap items-center gap-1", editing && "rounded-md", dragging === filter.id && "opacity-50")}
        >
          {dropTarget?.id === filter.id && (
            <span
              aria-hidden="true"
              className={cn(
                "pointer-events-none absolute -inset-y-1 z-10 w-1 rounded-full bg-accent shadow-1",
                dropTarget.edge === "before" ? "-left-1.5" : "-right-1.5",
              )}
            />
          )}
          {editing && (
            <IconButton
              icon={GripVertical}
              label={`Reorder ${filter.label}`}
              title={`Reorder ${filter.label}. Drag or use the Left and Right Arrow keys.`}
              size="sm"
              className="touch-none cursor-grab active:cursor-grabbing"
              onPointerDown={(event) => {
                startDrag(filter.id, event);
              }}
              onPointerMove={moveDrag}
              onPointerUp={(event) => {
                endDrag(event, true);
              }}
              onPointerCancel={(event) => {
                endDrag(event, false);
              }}
              onLostPointerCapture={(event) => {
                endDrag(event, false);
              }}
              onKeyDown={(event) => {
                moveWithKeyboard(filter.id, event);
              }}
            />
          )}
          {filter.content}
        </div>
      ))}
    </>
  );
}
