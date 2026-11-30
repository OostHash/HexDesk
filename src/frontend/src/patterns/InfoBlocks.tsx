import type { ReactNode } from "react";
import { cn } from "../primitives/cn";

/**
 * The building blocks of the item window. Every section is made of these and
 * the shared Table, so all items, sets and parts look alike.
 */

/** One row of a fact list; a row without a value is left out. */
export type Fact = readonly [label: string, value: ReactNode];

/**
 * Labels and values. The label column has the same width in every list, so
 * values line up from one section to the next. Rows whose value is null,
 * undefined or empty are left out, so no empty facts show.
 */
export function FactList({ rows, label }: { rows: readonly Fact[]; label?: string }) {
  const shown = rows.filter(([, value]) => value !== null && value !== undefined && value !== "" && value !== false);
  if (shown.length === 0) return null;
  return (
    <dl aria-label={label} className="grid grid-cols-[9rem_minmax(0,1fr)] gap-x-4 gap-y-1 text-sm">
      {shown.map(([name, value]) => (
        <div key={name} className="contents">
          <dt className="text-muted">{name}</dt>
          <dd className="min-w-0 tabular-nums">{value}</dd>
        </div>
      ))}
    </dl>
  );
}

/** A paragraph of description or advice. */
export function InfoText({ children, className }: { children: ReactNode; className?: string }) {
  return <p className={cn("text-sm text-muted", className)}>{children}</p>;
}
