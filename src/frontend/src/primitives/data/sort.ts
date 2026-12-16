/** The column a table is sorted by, and its direction. */
export type Sort = { id: string; desc: boolean };

/** Ignores case and reads numbers in text as numbers, so "Axi A2" comes before "Axi A10". */
const collator = new Intl.Collator("en", { numeric: true, sensitivity: "base" });

const compare = (a: string | number, b: string | number) =>
  typeof a === "number" && typeof b === "number" ? a - b : collator.compare(String(a), String(b));

/** The rows ordered by `value`. Rows with equal values keep their order, in both directions. */
export function sortRows<T>(rows: readonly T[], value: (row: T) => string | number, desc: boolean): T[] {
  const direction = desc ? -1 : 1;
  return rows
    .map((row) => ({ row, key: value(row) }))
    .sort((a, b) => compare(a.key, b.key) * direction)
    .map(({ row }) => row);
}

/** The sort after a click on the header of column `id`: ascending, then descending, then none. */
export function nextSort(current: Sort | null, id: string): Sort | null {
  if (current?.id !== id) return { id, desc: false };
  return current.desc ? null : { id, desc: true };
}
