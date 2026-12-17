import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { clearMocks, mockIPC, mockWindows } from "@tauri-apps/api/mocks";
import { afterEach, expect, it, vi } from "vitest";
import { page, userEvent } from "vitest/browser";
import { cleanup, render } from "vitest-browser-react";
import "../../theme/index.css";
import { handleCommand } from "../../dev/fixtures";
import { addMockOrder, resetMockTrading } from "../../dev/fixtures/trading";
import { NO_DETAILS } from "../../domain/market";
import type { WfmManagedOrder } from "../../domain/trading";
import { MarketPanel } from "./MarketPanel";
import { OwnListings } from "./OwnListings";

afterEach(async () => {
  await cleanup();
  clearMocks();
});

async function setup(slug: string, name: string, panel = <MarketPanel target={{ slug, name, rank: null }} />, mine: WfmManagedOrder[] = []) {
  const orders: unknown[] = [];
  mockWindows("main");
  mockIPC(
    (cmd, args) => {
      if (cmd === "wfm_create_order") orders.push(args);
      return handleCommand(cmd, args, "default");
    },
    { shouldMockEvents: true },
  );
  resetMockTrading(true);
  mine.forEach(addMockOrder);
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  const screen = await render(<QueryClientProvider client={client}>{panel}</QueryClientProvider>);
  return { orders, screen };
}

const form = () => page.getByRole("form", { name: "New order" });
const sell = async () => {
  await userEvent.click(page.getByRole("button", { name: /^Sell/ }));
  await expect.element(form()).toBeVisible();
};

it("sells an arcane with its rank and how many one trade holds", async () => {
  const { orders } = await setup("arcane_energize", "Arcane Energize");
  await sell();
  await userEvent.fill(form().getByRole("spinbutton", { name: "Rank (0–5)" }), "5");
  await userEvent.fill(form().getByRole("spinbutton", { name: "Per trade" }), "3");
  await userEvent.fill(form().getByRole("spinbutton", { name: "Quantity" }), "4");
  await expect.element(form().getByText("The quantity must be a multiple of 3, the number per trade.")).toBeVisible();
  await expect.element(form().getByRole("button", { name: "Post order" })).toBeDisabled();
  await userEvent.fill(form().getByRole("spinbutton", { name: "Quantity" }), "6");
  await userEvent.click(form().getByRole("button", { name: "Post order" }));
  await expect.poll(() => orders).toHaveLength(1);
  expect(orders[0]).toMatchObject({ quantity: 6, details: { ...NO_DETAILS, rank: 5, perTrade: 3 } });
});

it("sells a relic at the refinement that was chosen", async () => {
  const { orders } = await setup("axi_a1_relic", "Axi A1 Relic");
  await sell();
  const type = form().getByRole("combobox", { name: "Type" });
  await expect.element(type).toHaveValue("intact");
  await userEvent.selectOptions(type, "radiant");
  await userEvent.click(form().getByRole("button", { name: "Post order" }));
  await expect.poll(() => orders).toHaveLength(1);
  expect(orders[0]).toMatchObject({ details: { ...NO_DETAILS, subtype: "radiant", perTrade: 1 } });
});

it("asks for the stars of a sculpture", async () => {
  const { orders } = await setup("ayatan_piv_sculpture", "Ayatan Piv Sculpture");
  await sell();
  await userEvent.fill(form().getByRole("spinbutton", { name: "Cyan stars (0–2)" }), "2");
  await userEvent.click(form().getByRole("button", { name: "Post order" }));
  await expect.poll(() => orders).toHaveLength(1);
  expect(orders[0]).toMatchObject({ details: { ...NO_DETAILS, perTrade: 1, amberStars: 0, cyanStars: 2 } });
});

it("asks nothing more for an item that needs nothing more", async () => {
  const { orders } = await setup("nova_prime_barrel", "Nova Prime Barrel");
  await sell();
  await expect.element(form().getByRole("spinbutton", { name: "Per trade" })).not.toBeInTheDocument();
  await expect.element(form().getByRole("combobox", { name: "Type" })).not.toBeInTheDocument();
  await userEvent.click(form().getByRole("button", { name: "Post order" }));
  await expect.poll(() => orders).toHaveLength(1);
  expect(orders[0]).toMatchObject({ details: NO_DETAILS });
});

/** An order as the backend sends it, for an arcane. */
const arcane = (id: string, order: Partial<WfmManagedOrder>): WfmManagedOrder => ({
  id,
  itemId: "arcane_guardian",
  type: "sell",
  platinum: 40,
  quantity: 6,
  visible: true,
  name: "Arcane Guardian",
  slug: "arcane_guardian",
  riven: false,
  ...NO_DETAILS,
  rank: 0,
  perTrade: 6,
  ...order,
});

async function own(editing: string | null, orders: WfmManagedOrder[]) {
  const edited = vi.fn();
  await setup("arcane_guardian", "Arcane Guardian", <OwnListings slug="arcane_guardian" editing={editing} onEdited={edited} />, orders);
  return edited;
}

it("shows every listing you have of the item and edits the one you choose", async () => {
  const edited = await own(null, [arcane("a0", {}), arcane("a5", { rank: 5, platinum: 300, visible: false })]);
  const listings = page.getByRole("region", { name: "Your listings" });
  await expect.element(listings.getByText("Sell · Rank 0")).toBeVisible();
  await expect.element(listings.getByText("Sell · Rank 5 · Hidden")).toBeVisible();
  await expect.element(page.getByRole("form")).not.toBeInTheDocument();

  await userEvent.click(listings.getByRole("button", { name: "Edit listing: Sell · Rank 5" }));
  const edit = page.getByRole("form", { name: "Edit listing: Sell · Rank 5" });
  await expect.element(edit.getByRole("spinbutton", { name: "Price (platinum)" })).toHaveValue(300);
  await userEvent.fill(edit.getByRole("spinbutton", { name: "Quantity" }), "5");
  await expect.element(edit.getByRole("button", { name: "Save listing" })).toBeDisabled();
  await userEvent.fill(edit.getByRole("spinbutton", { name: "Quantity" }), "12");
  await userEvent.click(edit.getByRole("button", { name: "Save listing" }));
  await expect.element(edit).not.toBeInTheDocument();
  await expect.element(listings.getByText("×12")).toBeVisible();
  // Only the listing opened from Trading goes back there.
  expect(edited).not.toHaveBeenCalled();
});

it("opens the form of the listing that Trading asked for", async () => {
  const edited = await own("a5", [arcane("a0", {}), arcane("a5", { rank: 5 })]);
  const edit = page.getByRole("form", { name: "Edit listing: Sell · Rank 5" });
  await expect.element(edit).toBeVisible();
  await userEvent.click(edit.getByRole("button", { name: "Cancel" }));
  expect(edited).toHaveBeenCalledOnce();
});

it("shows the form in view when a price far down the list is matched", async () => {
  await page.viewport(800, 400);
  await setup("nova_prime_barrel", "Nova Prime Barrel");
  const book = page.getByRole("table", { name: "Sellers of Nova Prime Barrel" });
  const match = book.getByRole("button", { name: /^Match/ }).last();
  await expect.element(match).toBeInTheDocument();
  expect(
    page.getByRole("button", { name: /^Sell/ }).first().element().compareDocumentPosition(book.element()) & Node.DOCUMENT_POSITION_FOLLOWING,
  ).toBeTruthy();
  for (let i = 0; i < 2; i++) {
    match.element().scrollIntoView();
    await userEvent.click(match);
    await expect.element(form()).toBeInViewport({ ratio: 1 });
  }
  await page.viewport(1280, 800);
});
