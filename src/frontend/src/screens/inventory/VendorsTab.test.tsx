import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { clearMocks } from "@tauri-apps/api/mocks";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { page, userEvent } from "vitest/browser";
import { render } from "vitest-browser-react";
import "../../theme/index.css";
import { installMocks } from "../../dev/installMocks";
import { catalogKeys } from "../../api/catalog";
import type { VendorStore } from "../../domain/vendors";
import { openVendor } from "../../state/navigation";
import { VendorsTab } from "./VendorsTab";

async function renderTab(search = "", shops?: VendorStore[]) {
  installMocks(search);
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  if (shops) client.setQueryData(catalogKeys.vendors, shops);
  return render(
    <QueryClientProvider client={client}>
      <VendorsTab />
    </QueryClientProvider>,
  );
}

describe("VendorsTab", () => {
  beforeEach(() => {
    sessionStorage.removeItem("ff-mock-settings");
    localStorage.removeItem("ff-page-size-vendors");
    localStorage.removeItem("ff-toolbar-filters-vendors");
  });
  afterEach(() => {
    clearMocks();
  });

  const card = (name: string) => page.getByRole("article").filter({ hasText: name });
  const nav = () => page.getByRole("navigation", { name: "Vendors" });
  /** Unfolds a sidebar group. */
  const unfold = (group: string) => userEvent.click(nav().getByRole("button", { name: `Expand ${group}`, exact: true }));

  it("lists the vendors in folded planets with their collected percentage", async () => {
    await renderTab();
    for (const group of ["Earth", "Duviri", "Relays", "Menus", "Rotating"]) {
      await expect.element(nav().getByRole("button", { name: new RegExp(`^${group} `) })).toBeVisible();
    }
    // Only the first planet starts unfolded.
    await expect.element(nav().getByRole("button", { name: "Collapse Earth" })).toHaveAttribute("aria-expanded", "true");
    await expect.element(nav().getByRole("button", { name: /^Hai-Luk/ })).toBeVisible();
    await expect.element(nav().getByRole("button", { name: "Expand Rotating" })).toHaveAttribute("aria-expanded", "false");
    await expect.element(nav().getByRole("button", { name: /^Baro Ki'Teer/ })).not.toBeInTheDocument();

    await unfold("Rotating");
    await expect.element(nav().getByRole("button", { name: /^Baro Ki'Teer/ })).toBeVisible();
    await unfold("Relays");
    await expect.element(nav().getByRole("button", { name: /^Teshin 1 \/ 3/ })).toBeVisible();
    await userEvent.click(nav().getByRole("button", { name: /^Teshin/ }));
    await userEvent.click(nav().getByRole("button", { name: "Collapse Relays" }));
    await expect.element(nav().getByRole("button", { name: /^Teshin/ })).not.toBeInTheDocument();
    await expect.element(page.getByRole("searchbox", { name: "Search Teshin" })).toBeVisible();
    await expect.element(page.getByRole("heading", { name: "Teshin", exact: true })).not.toBeInTheDocument();
  });

  it("shows each card's price, whether you can afford it and whether it rotates", async () => {
    const screen = await renderTab();
    await expect.element(card("Kuva").getByText("Can afford")).toBeVisible();
    await expect.element(card("Kuva").getByText("Rotates")).toBeVisible();
    await expect.element(card("Kuva").getByRole("definition").filter({ hasText: "20 for 10000" })).toBeVisible();
    await expect.element(card("Primary Arcane Adapter").getByText("Can afford")).not.toBeInTheDocument();
    await unfold("Relays");
    await userEvent.click(nav().getByRole("button", { name: /^Teshin/ }));
    await expect.element(screen.getByText(/1 \/ 3 offers collected/)).toBeVisible();
  });

  it("filters to what you can afford from the Filters dropdown", async () => {
    const screen = await renderTab();
    await userEvent.click(page.getByRole("button", { name: /^Filters/ }));
    await userEvent.click(page.getByRole("group", { name: "Currency" }).getByRole("button", { name: "Can afford" }));
    await userEvent.keyboard("{Escape}");
    await expect.element(card("Kuva")).toBeVisible();
    await expect.element(card("Primary Arcane Adapter")).not.toBeInTheDocument();
    await expect.element(screen.getByRole("button", { name: "Filters (1)" })).toBeVisible();
  });

  it("filters to one category with the category navigator", async () => {
    const screen = await renderTab();
    const categories = screen.getByRole("navigation", { name: "Categories" });
    await expect.element(screen.getByRole("heading", { name: "All vendor offers" })).not.toBeInTheDocument();
    await userEvent.click(categories.getByRole("button", { name: /^Mods/ }));
    await expect.element(card("Primed Chamber")).toBeVisible();
    await expect.element(card("Kuva")).not.toBeInTheDocument();
    await userEvent.click(categories.getByRole("button", { name: /^All\b/ }));
    await expect.element(card("Kuva")).toBeVisible();
  });

  it("sorts the offers by name and owned count", async () => {
    await renderTab();
    await unfold("Relays");
    await userEvent.click(nav().getByRole("button", { name: /^Teshin/ }));
    const sort = () => page.getByRole("combobox", { name: "Sort" });
    await expect.element(sort()).toHaveValue("default");
    await userEvent.selectOptions(sort(), "name");
    await expect.element(page.getByRole("article").first()).toMatchTextContent("Kuva");
    await userEvent.selectOptions(sort(), "owned");
    await expect.element(page.getByRole("article").first()).toMatchTextContent("Teshin Arms Blueprint");
  });

  it("places one filter on the toolbar from the popover's edit mode", async () => {
    await renderTab();
    await userEvent.click(page.getByRole("button", { name: /^Filters/ }));
    const dialog = page.getByRole("dialog", { name: "Filters" });
    await userEvent.click(dialog.getByRole("button", { name: "Edit toolbar filters" }));
    await userEvent.click(dialog.getByRole("button", { name: "Can afford", pressed: false }));
    await expect.element(dialog.getByRole("button", { name: "Can afford", pressed: true })).toBeVisible();
    await expect.element(page.getByRole("group", { name: "Can afford" }).getByRole("button", { name: "Can afford" })).toBeVisible();
    expect(localStorage.getItem("ff-toolbar-filters-vendors")).toBe('["affordable"]');
    await userEvent.click(dialog.getByRole("button", { name: "Finish editing toolbar filters" }));
    await expect.element(dialog.getByRole("button", { name: "Can afford" })).not.toBeInTheDocument();
  });

  it("shows the event-only shop's NPC and location even if offers are unavailable", async () => {
    const screen = await renderTab("", [
      {
        id: "dog-days",
        name: "Dog Days",
        group: "Events",
        npc: "Nakak",
        location: "Cetus, Earth",
        availability: "event_only",
        stock_unverified: true,
        items: [],
        complete: 0,
        total: 0,
        visit: null,
        standing: null,
        syndicate: null,
      },
    ]);
    await userEvent.click(nav().getByRole("button", { name: /^Dog Days/ }));
    await expect.element(screen.getByText("Nakak · Cetus, Earth · Event only")).toBeVisible();
    await expect.element(screen.getByText("No verified offers available for this shop.")).toBeVisible();
  });

  it("opens on the vendor another screen asked for", async () => {
    openVendor("dog-days");
    const screen = await renderTab("", [
      {
        id: "dog-days",
        name: "Dog Days",
        group: "Events",
        npc: "Nakak",
        location: "Cetus, Earth",
        availability: "event_only",
        stock_unverified: true,
        items: [],
        complete: 0,
        total: 0,
        visit: null,
        standing: null,
        syndicate: null,
      },
    ]);
    await expect.element(screen.getByText("Nakak · Cetus, Earth · Event only")).toBeVisible();
  });

  it("shows a rotating trader's next visit and that its offers are remembered", async () => {
    const screen = await renderTab();
    await unfold("Rotating");
    await userEvent.click(nav().getByRole("button", { name: /^Baro Ki'Teer/ }));
    await expect.element(screen.getByText(/^Next at Kronia Relay \(Saturn\) on .+ · offers from the visit seen /)).toBeVisible();
    await expect.element(card("Prisma Grakata").getByRole("definition").filter({ hasText: "500" })).toBeVisible();
  });

  it("shows an empty state without vendor data", async () => {
    const screen = await renderTab("?scenario=empty");
    await expect.element(screen.getByText("No vendor data yet")).toBeVisible();
  });

  it("shows an NPC's standing offers with your standing and the rank they need", async () => {
    const screen = await renderTab();
    await expect.element(nav().getByRole("button", { name: /^Hok/ })).toBeVisible();
    await userEvent.click(nav().getByRole("button", { name: /^Hai-Luk/ }));
    await expect.element(screen.getByText("Rank 3 · Trusted · 8,000 standing")).toBeVisible();
    await expect.element(card("Murkray Bait").getByText(/^R5/)).toBeVisible();
    await expect.element(card("Murkray Bait").getByText("Can afford")).not.toBeInTheDocument();
    await expect.element(card("Lanzo Fishing Spear").getByRole("definition").filter({ hasText: "500" })).toBeVisible();
    await expect.element(card("Charc Electroplax").getByText(/^R\d/)).not.toBeInTheDocument();
  });
});
