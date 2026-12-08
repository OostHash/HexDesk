import { ChevronDown, Layers } from "lucide-react";
import { Button } from "../primitives/actions";
import { cn } from "../primitives/cn";
import { Chip } from "../primitives/display";
import { Popover } from "../primitives/overlay";

/** Compact toolbar trigger for rank choices, with the current selection on the button. */
export function RankFilter<T extends string | number>({
  label = "Rank",
  triggerLabel = "Rank",
  options,
  selected,
  onSelect,
  onClear,
}: {
  label?: string;
  triggerLabel?: string;
  options: readonly { value: T; label: string; shortLabel?: string; detail?: string }[];
  selected: readonly T[];
  onSelect: (value: T) => void;
  onClear: () => void;
}) {
  const summary =
    selected.length === 0
      ? "Any"
      : selected.length > 2
        ? `${String(selected.length)} ranks`
        : selected.map((value) => options.find((option) => option.value === value)?.shortLabel ?? String(value)).join(", ");
  return (
    <Popover
      label={label}
      className="w-72"
      trigger={(props) => (
        <button
          type="button"
          className={cn(
            "inline-flex h-control-sm max-w-full items-center gap-1 rounded-md border px-2.5 text-xs hover:bg-hover hover:text-text",
            selected.length === 0 ? "border-border text-muted" : "border-accent text-text",
          )}
          {...props}
        >
          <Layers aria-hidden="true" className="size-3 shrink-0" />
          <span className="truncate">
            {triggerLabel}: {summary}
          </span>
          <ChevronDown aria-hidden="true" className="size-3 shrink-0" />
        </button>
      )}
    >
      <div className="flex flex-col gap-2">
        <div role="group" aria-label={label} className="flex flex-wrap gap-1">
          {options.map((option) => (
            <Chip
              key={option.value}
              active={selected.includes(option.value)}
              onActiveChange={() => {
                onSelect(option.value);
              }}
            >
              {option.label}
              {option.detail && <span className="text-muted tabular-nums">{option.detail}</span>}
            </Chip>
          ))}
        </div>
        <Button size="sm" variant="ghost" disabled={selected.length === 0} onClick={onClear} className="self-start">
          Any rank
        </Button>
      </div>
    </Popover>
  );
}
