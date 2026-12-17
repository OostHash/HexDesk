import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { clearMocks, mockIPC, mockWindows } from "@tauri-apps/api/mocks";
import { afterEach, expect, it } from "vitest";
import { page, userEvent } from "vitest/browser";
import { cleanup, render } from "vitest-browser-react";
import "../../theme/index.css";
import { handleCommand } from "../../dev/fixtures";
import { resetMockTrading } from "../../dev/fixtures/trading";
import { NO_DETAILS, type MarketTarget } from "../../domain/market";
import { MarketPanel } from "./MarketPanel";

afterEach(async () => {
  await cleanup();
  clearMocks();
});

async function setup(slug: string, name: string, target: Partial<MarketTarget> = {}) {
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
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  const screen = await render(
    <QueryClientProvider client={client}>
      <MarketPanel target={{ slug, name, rank: null, ...target }} onClose={() => undefined} />
    </QueryClientProvider>,
  );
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

it("keeps a listing at whole trades when it is edited", async () => {
  await setup("arcane_energize", "Arcane Energize", { edit: { orderId: "o", platinum: 40, quantity: 6, visible: true, perTrade: 6 } });
  const edit = page.getByRole("form", { name: "Edit listing" });
  await expect.element(edit.getByRole("button", { name: "Save listing" })).toBeEnabled();
  await userEvent.fill(edit.getByRole("spinbutton", { name: "Quantity" }), "5");
  await expect.element(edit.getByRole("button", { name: "Save listing" })).toBeDisabled();
});
