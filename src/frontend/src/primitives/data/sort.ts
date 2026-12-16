/** The column a table is sorted by, and its direction. */
export type Sort = { id: string; desc: boolean };

/** Ignores case and reads numbers in text as numbers, so "Axi A2" comes before "Axi A10". */
const collator = new Intl.Collator("en", { numeric: true, sensitivity: "base" });

/** What a column sorts a row by; null when the row has no value there. */
export type SortValue = string | number | null;

function compare(a: SortValue, b: SortValue, direction: number): number {
  if (a === null || b === null) return Number(a === null) - Number(b === null);
  return (typeof a === "number" && typeof b === "number" ? a - b : collator.compare(String(a), String(b))) * direction;
}

/**
 * The rows ordered by `value`. Rows with equal values keep their order and
 * rows without one come last, in both directions.
 */
export function sortRows<T>(rows: readonly T[], value: (row: T) => SortValue, desc: boolean): T[] {
  const direction = desc ? -1 : 1;
  return rows
    .map((row) => ({ row, key: value(row) }))
    .sort((a, b) => compare(a.key, b.key, direction))
    .map(({ row }) => row);
}

/**
 * The rows ordered by the column of `sort`. For a list shown in pages: sort
 * it whole with this, and hand the table one page and the same `sort`.
 */
export function sortByColumn<T>(rows: readonly T[], values: Readonly<Record<string, (row: T) => SortValue>>, sort: Sort | null): readonly T[] {
  const value = sort && values[sort.id];
  return value ? sortRows(rows, value, sort.desc) : rows;
}

/** The sort after a click on the header of column `id`: ascending, then descending, then none. */
export function nextSort(current: Sort | null, id: string): Sort | null {
  if (current?.id !== id) return { id, desc: false };
  return current.desc ? null : { id, desc: true };
}
