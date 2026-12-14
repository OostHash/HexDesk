import { Fragment } from "react";

/** Labelled details. A fact without a value is left out. */
export function Facts({ facts }: { facts: ReadonlyArray<readonly [label: string, value: string | null]> }) {
  return (
    <dl className="grid grid-cols-[auto_1fr] gap-x-3 gap-y-1 text-sm">
      {facts.map(
        ([label, value]) =>
          value && (
            <Fragment key={label}>
              <dt className="text-muted">{label}</dt>
              <dd>{value}</dd>
            </Fragment>
          ),
      )}
    </dl>
  );
}
