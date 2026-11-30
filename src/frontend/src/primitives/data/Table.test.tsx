import { expect, it } from "vitest";
import { page, userEvent } from "vitest/browser";
import { render } from "vitest-browser-react";
import "../../theme/index.css";
import { Table, TableScaleContext, type TableColumn } from "./Table";

type Row = { name: string; count: number };

const columns: Array<TableColumn<Row>> = [
  { id: "name", header: "Name", sortValue: (r) => r.name, cell: (r) => r.name },
  { id: "count", header: "Count", width: "sm", align: "end", sortValue: (r) => r.count, cell: (r) => r.count },
];
const rows: Row[] = [
  { name: "Lith B1", count: 4 },
  { name: "Axi A2", count: 12 },
];

it("keeps column widths fixed, so sorting does not move the columns", async () => {
  await render(<Table label="Relics" columns={columns} data={rows} getRowId={(r) => r.name} />);
  const table = page.getByRole("table", { name: "Relics" }).element() as HTMLTableElement;
  expect(getComputedStyle(table).tableLayout).toBe("fixed");
  // Name has no width and takes the rest, at least 10rem; Count is 6rem.
  expect(table.style.minWidth).toBe("16rem");
  const widthsBefore = [...table.querySelectorAll("th")].map((th) => th.getBoundingClientRect().width);

  await userEvent.click(page.getByRole("button", { name: "Count" }));
  await expect.element(page.getByRole("columnheader", { name: "Count" })).toHaveAttribute("aria-sort", "ascending");
  await expect.element(page.getByRole("row").nth(1).getByRole("cell").first()).toHaveTextContent("Lith B1");
  const widthsAfter = [...table.querySelectorAll("th")].map((th) => th.getBoundingClientRect().width);
  expect(widthsAfter).toEqual(widthsBefore);
});

it("grows its text and fixed columns with the table size", async () => {
  await render(
    <TableScaleContext value={150}>
      <Table label="Large relics" columns={columns} data={rows} getRowId={(r) => r.name} />
    </TableScaleContext>,
  );
  const table = page.getByRole("table", { name: "Large relics" }).element() as HTMLTableElement;
  const base = Number.parseFloat(getComputedStyle(document.documentElement).getPropertyValue("--hex-font-size-list"));
  expect(Number.parseFloat(getComputedStyle(table).fontSize)).toBeCloseTo(base * 1.5, 1);
  // 16rem at 100%.
  expect(table.style.minWidth).toBe("24rem");
});
