import { Chip } from "../primitives/display";

/** One choice in a pill group: a key with how many of its items are collected. */
export type PillOption = { key: string; complete: number; total: number };

/** Single-choice filter pills: "All …" plus one pill per option with collected/total. */
export function PillGroup(props: {
  label: string;
  allLabel: string;
  options: readonly PillOption[];
  value: string | null;
  onChange: (next: string | null) => void;
  /** Text before the name, such as the rank number. */
  prefix?: (key: string) => string | null;
}) {
  const { label, allLabel, options, value, onChange, prefix } = props;
  return (
    <div role="group" aria-label={label} className="flex flex-wrap gap-1">
      <Chip
        active={value === null}
        onActiveChange={() => {
          onChange(null);
        }}
      >
        {allLabel}
      </Chip>
      {options.map((o) => (
        <Chip
          key={o.key}
          active={value === o.key}
          onActiveChange={(on) => {
            onChange(on ? o.key : null);
          }}
        >
          {prefix?.(o.key) && <span className="font-semibold">{prefix(o.key)}</span>}
          {o.key || "General"}
          <span className="text-muted tabular-nums">
            {o.complete}/{o.total}
          </span>
        </Chip>
      ))}
    </div>
  );
}
