import { expect, it } from "vitest";
import { nextSort, sortByColumn, sortRows } from "./sort";

const sorted = (values: ReadonlyArray<string | number>, desc = false) => sortRows(values, (v) => v, desc);

it("sorts text without case, and numbers in it by their value", () => {
  expect(sorted(["Axi A10", "axi a2", "Lith B1", "Axi A1"])).toEqual(["Axi A1", "axi a2", "Axi A10", "Lith B1"]);
  expect(sorted(["b", "", "a"], true)).toEqual(["b", "a", ""]);
});

it("sorts numbers by value, below zero too", () => {
  expect(sorted([10, -3, 2.5, 0])).toEqual([-3, 0, 2.5, 10]);
  expect(sorted([10, -3, 2.5, 0], true)).toEqual([10, 2.5, 0, -3]);
});

it("keeps equal rows in their order in both directions, and leaves the data alone", () => {
  const rows = [
    { name: "first", count: 1 },
    { name: "second", count: 1 },
    { name: "third", count: 0 },
  ];
  const names = (desc: boolean) => sortRows(rows, (r) => r.count, desc).map((r) => r.name);
  expect(names(false)).toEqual(["third", "first", "second"]);
  expect(names(true)).toEqual(["first", "second", "third"]);
  expect(rows.map((r) => r.name)).toEqual(["first", "second", "third"]);
});

it("puts rows without a value last in both directions", () => {
  const values = [3, null, 1];
  expect(sortRows(values, (v) => v, false)).toEqual([1, 3, null]);
  expect(sortRows(values, (v) => v, true)).toEqual([3, 1, null]);
});

it("sorts by the chosen column, and leaves the rows alone without one", () => {
  const rows = [
    { name: "b", count: 1 },
    { name: "a", count: 2 },
  ];
  const values = { name: (r: (typeof rows)[number]) => r.name };
  expect(sortByColumn(rows, values, { id: "name", desc: false })).toEqual([rows[1], rows[0]]);
  expect(sortByColumn(rows, values, { id: "count", desc: false })).toBe(rows);
  expect(sortByColumn(rows, values, null)).toBe(rows);
});

it("goes from ascending to descending to none, and starts over on another column", () => {
  const asc = nextSort(null, "name");
  expect(asc).toEqual({ id: "name", desc: false });
  const desc = nextSort(asc, "name");
  expect(desc).toEqual({ id: "name", desc: true });
  expect(nextSort(desc, "name")).toBeNull();
  expect(nextSort(desc, "count")).toEqual({ id: "count", desc: false });
});
