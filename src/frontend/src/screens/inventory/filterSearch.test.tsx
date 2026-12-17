import { expect, it } from "vitest";
import { userEvent } from "vitest/browser";
import { render } from "vitest-browser-react";
import { SearchInput } from "../../primitives/forms";
import { createFilterStore } from "../../state/filterStore";

const ROWS = Array.from({ length: 40 }, (_, i) => i);

const busyFor = (ms: number) => {
  const until = performance.now() + ms;
  while (performance.now() < until);
};

/** A row that takes a while to draw, like a card on a slow computer. */
function SlowRow({ text }: { text: string }) {
  busyFor(5);
  return <li>{text}</li>;
}

function slowPage() {
  const store = createFilterStore({ search: "", owned: false });
  function Page() {
    const [filters, setFilters] = store.useFilters();
    return (
      <>
        <SearchInput
          label="Search"
          value={filters.search}
          onValueChange={(search) => {
            setFilters((previous) => ({ ...previous, search }));
          }}
        />
        <button
          type="button"
          onClick={() => {
            setFilters((previous) => ({ ...previous, owned: true }));
          }}
        >
          Owned
        </button>
        <output>{`${filters.search}|${String(filters.owned)}`}</output>
        <ul>
          {ROWS.map((row) => (
            <SlowRow key={row} text={filters.search} />
          ))}
        </ul>
      </>
    );
  }
  return { store, Page };
}

/** Types over the whole text in one go, without waiting for anything to be drawn. */
function enter(input: HTMLInputElement, text: string) {
  Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set?.call(input, text);
  input.dispatchEvent(new Event("input", { bubbles: true }));
}

it("shows the typed text before the list is drawn", async () => {
  const { store, Page } = slowPage();
  const screen = await render(<Page />);
  const input = screen.getByRole("searchbox", { name: "Search" }).element() as HTMLInputElement;
  const shown = screen.getByRole("status");

  enter(input, "v");
  enter(input, "vi");
  expect(input.value).toBe("vi");
  expect(store.get().search).toBe("vi");
  expect(shown.element().textContent).toBe("|false");
  await expect.element(shown).toHaveTextContent("vi|false");
  expect(input.value).toBe("vi");
});

it("keeps the typed text when another filter changes before the list is drawn", async () => {
  const { Page } = slowPage();
  const screen = await render(<Page />);
  const input = screen.getByRole("searchbox", { name: "Search" }).element() as HTMLInputElement;
  enter(input, "vitus");
  (screen.getByRole("button", { name: "Owned" }).element() as HTMLButtonElement).click();
  await expect.element(screen.getByRole("status")).toHaveTextContent("vitus|true");
  expect(input.value).toBe("vitus");
});

it("keeps the caret when typing in the middle of the text", async () => {
  const { Page } = slowPage();
  const screen = await render(<Page />);
  const input = screen.getByRole("searchbox", { name: "Search" });
  await userEvent.type(input, "vus");
  await userEvent.keyboard("{ArrowLeft}{ArrowLeft}it");
  await expect.element(input).toHaveValue("vitus");
  await expect.element(screen.getByRole("status")).toHaveTextContent("vitus|false");
});

it("shows filters that were set elsewhere", async () => {
  const { store, Page } = slowPage();
  store.set({ search: "neo", owned: false });
  const screen = await render(<Page />);
  await expect.element(screen.getByRole("searchbox", { name: "Search" })).toHaveValue("neo");
  store.set({ search: "", owned: true });
  await expect.element(screen.getByRole("searchbox", { name: "Search" })).toHaveValue("");
  await expect.element(screen.getByRole("status")).toHaveTextContent("|true");
});
