import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { clearMocks } from "@tauri-apps/api/mocks";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { page, userEvent } from "vitest/browser";
import { render } from "vitest-browser-react";
import "../../../theme/index.css";
import { NO_DETAILS } from "../../../domain/market";
import { applyListingChanges, applyWhispers, handleTradeCompleted, whisperArrived } from "../../../api/trading";
import { addMockOrder, patchMockSession, resetMockTrading, setMockWhispers } from "../../../dev/fixtures/trading";
import type { WfmManagedOrder, WfmSessionData, Whisper } from "../../../domain/trading";
import { installMocks } from "../../../dev/installMocks";
import { ToastRegion } from "../../../primitives/overlay";
import { closeItemWindow } from "../../../state/itemWindow";
import { ItemWindowHost } from "../../../dev/hosts";
import { MarketScreen } from "../MarketScreen";

let client: QueryClient;

async function renderScreen({
  loggedIn = true,
  session = {},
  orders = [],
}: { loggedIn?: boolean; session?: Partial<WfmSessionData>; orders?: WfmManagedOrder[] } = {}) {
  installMocks();
  resetMockTrading(loggedIn);
  patchMockSession(session);
  orders.forEach(addMockOrder);
  client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  return render(
    <QueryClientProvider client={client}>
      <MarketScreen />
      <ItemWindowHost />
      <ToastRegion />
    </QueryClientProvider>,
  );
}

const listings = () => page.getByRole("table", { name: "Active listings" });

/** Saves the current filters as a preset through the Presets popover. */
async function savePreset(name: string) {
  await userEvent.click(page.getByRole("button", { name: "Presets" }));
  await userEvent.click(page.getByRole("button", { name: "Save current filters" }));
  await userEvent.fill(page.getByRole("textbox", { name: "Preset name" }), name);
  await userEvent.click(page.getByRole("button", { name: "Save", exact: true }));
  await userEvent.keyboard("{Escape}");
}

/** Applies a saved preset from the Presets popover. */
async function applyPreset(name: string) {
  await userEvent.click(page.getByRole("button", { name: "Presets" }));
  await userEvent.click(page.getByRole("button", { name, exact: true }));
  await userEvent.keyboard("{Escape}");
}

describe("Trading", () => {
  beforeEach(() => {
    sessionStorage.removeItem("ff-mock-settings");
  });
  afterEach(() => {
    closeItemWindow();
    clearMocks();
  });

  it("logs in with email and password", async () => {
    const screen = await renderScreen({ loggedIn: false });
    await userEvent.fill(screen.getByRole("textbox", { name: "Email" }), "tenno@example.test");
    await userEvent.fill(screen.getByLabelText("Password"), "wrong");
    await userEvent.click(screen.getByRole("button", { name: "Log in" }));
    await expect.element(screen.getByText("Invalid email or password")).toBeVisible();
    await userEvent.fill(screen.getByLabelText("Password"), "test-password");
    await userEvent.click(screen.getByRole("button", { name: "Log in" }));
    await expect.element(screen.getByRole("radio", { name: "Invisible" })).toBeChecked();
    expect(screen.getByRole("button", { name: "Log out" }).query()).toBeNull();
  });

  it("keeps a visible status for the chosen time", async () => {
    const screen = await renderScreen();
    await userEvent.click(screen.getByText("Online", { exact: true }));
    await expect.element(screen.getByRole("radio", { name: "Online" })).toBeChecked();
    const keep = screen.getByRole("combobox", { name: "Keep status for" });
    await expect.element(keep).toHaveValue("connected");
    await keep.selectOptions("1 hour");
    await expect.element(keep).toHaveValue("60");
  });

  it("offers status changes while the connection is idle", async () => {
    const screen = await renderScreen();
    await expect.element(screen.getByRole("radio", { name: "Invisible" })).toBeChecked();
    await expect.element(screen.getByRole("combobox", { name: "Keep status for" })).toBeDisabled();
    await expect.element(screen.getByRole("radio", { name: "Online" })).toBeEnabled();
  });

  it("says why no status can be set while reconnecting", async () => {
    const screen = await renderScreen({ session: { connection: "reconnecting" } });
    await expect
      .element(screen.getByRole("status").filter({ hasText: "Reconnecting…" }))
      .toHaveAttribute("title", "Reconnecting to warframe.market…");
    await expect.element(screen.getByRole("radio", { name: "Online" })).toBeDisabled();
  });

  it("offers a new login when the connection closed", async () => {
    const screen = await renderScreen({ session: { connection: "closed" } });
    await expect.element(screen.getByText(/connection to warframe.market closed/)).toBeVisible();
    await userEvent.click(screen.getByRole("button", { name: "Log in again" }));
    await expect.element(screen.getByRole("textbox", { name: "Email" })).toBeVisible();
  });

  it("lists my orders without rivens and searches them", async () => {
    const screen = await renderScreen();
    await expect.element(listings().getByText("Nova Prime Set")).toBeVisible();
    await expect.element(listings().getByText("Braton Prime Barrel")).toBeVisible();
    await expect.element(listings().getByText("Rifle Riven Mod (Veiled)")).not.toBeInTheDocument();
    await expect.element(screen.getByRole("table", { name: "Riven listings" }).getByRole("row", { name: /Soma Prime Critaata/ })).toBeVisible();
    await userEvent.fill(screen.getByRole("searchbox", { name: "Search listings" }), "serr");
    await expect.element(listings().getByText(/^Serration/)).toBeVisible();
    await expect.element(listings().getByText("Nova Prime Set")).not.toBeInTheDocument();
  });

  it("lists an order for an item the backend does not know, but cannot edit it", async () => {
    const unknown: WfmManagedOrder = {
      id: "o9",
      itemId: "gone_item",
      type: "sell",
      platinum: 5,
      quantity: 1,
      ...NO_DETAILS,
      visible: true,
      name: "Unknown item",
      slug: null,
      riven: false,
    };
    const screen = await renderScreen({ orders: [unknown] });
    await expect.element(listings().getByText("Unknown item")).toBeVisible();
    await expect.element(screen.getByRole("button", { name: "Edit Unknown item" })).toBeDisabled();
    await expect.element(screen.getByRole("button", { name: "Delete Unknown item" })).toBeEnabled();
  });

  it("saves and applies a Listings preset", async () => {
    const screen = await renderScreen();
    const search = screen.getByRole("searchbox", { name: "Search listings" });
    await userEvent.fill(search, "serr");
    await savePreset("Serration");
    await userEvent.click(screen.getByRole("button", { name: "Clear filters" }));
    await expect.element(search).toHaveValue("");
    await applyPreset("Serration");
    await expect.element(search).toHaveValue("serr");
    await expect.element(listings().getByText("Nova Prime Set")).not.toBeInTheDocument();
  });

  it("hides a listing and deletes one after confirming", async () => {
    const screen = await renderScreen();
    await userEvent.click(screen.getByRole("button", { name: "Hide Nova Prime Set" }));
    await expect.element(screen.getByRole("button", { name: "Show Nova Prime Set" })).toHaveAttribute("aria-pressed", "false");
    await userEvent.click(screen.getByRole("button", { name: "Delete Braton Prime Barrel" }));
    const dialog = page.getByRole("dialog", { name: "Delete Braton Prime Barrel?" });
    await userEvent.click(dialog.getByRole("button", { name: "Delete" }));
    await expect.element(listings().getByText("Braton Prime Barrel")).not.toBeInTheDocument();
  });

  it("edits a listing in the item window", async () => {
    const screen = await renderScreen();
    await userEvent.click(screen.getByRole("button", { name: "Edit Nova Prime Set" }));
    const form = page.getByRole("form", { name: "Edit listing: Sell" });
    // Above the order book, which fills the window, so it shows without scrolling.
    const book = page.getByRole("table", { name: "Sellers of Nova Prime Set" });
    await expect.element(book).toBeInTheDocument();
    await expect.element(form).toBeVisible();
    expect(form.element().compareDocumentPosition(book.element()) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    await userEvent.fill(form.getByRole("spinbutton", { name: "Price (platinum)" }), "199");
    await userEvent.click(form.getByRole("button", { name: "Save listing" }));
    await expect.element(page.getByText("Listing saved")).toBeVisible();
    await expect.element(listings().getByText("199p")).toBeVisible();
  });

  it("warns before switching an auction to a direct sale", async () => {
    const screen = await renderScreen();
    await userEvent.click(screen.getByRole("button", { name: "Edit Soma Prime Critaata" }));
    const form = page.getByRole("form", { name: "Edit auction" });
    await userEvent.click(form.getByText("Direct sale", { exact: true }));
    await expect.element(form.getByText(/deletes and recreates the listing/)).toBeVisible();
    await userEvent.click(form.getByRole("button", { name: "Save auction" }));
    await expect.element(page.getByText("Auction saved")).toBeVisible();
  });

  it("shows whispers, counts them as new and handles a finished sale", async () => {
    const write = vi.spyOn(navigator.clipboard, "writeText").mockResolvedValue();
    const screen = await renderScreen();
    await expect.element(listings()).toBeVisible();
    // What the backend sends: the new whisper, then its inbox at each step.
    const whisper: Whisper = {
      id: 1,
      from: "Buyer1",
      message: "WTB",
      item: "Nova Prime Set",
      price: 180,
      timestamp: "12:00",
      completedAt: null,
      expiresAt: null,
      revertInfo: null,
    };
    whisperArrived(client);
    applyWhispers(client, setMockWhispers([whisper]));
    await expect.element(screen.getByRole("tab", { name: "Trading (1 new)" })).toBeVisible();
    await userEvent.click(screen.getByText("Messages (1 new)"));
    const card = screen.getByRole("article").filter({ hasText: "Buyer1" });
    await expect.element(card.getByText("Nova Prime Set")).toBeVisible();
    await expect.element(screen.getByRole("tab", { name: "Trading", exact: true })).toBeVisible();

    const answered = { ...whisper, completedAt: 1_000, expiresAt: 301_000 };
    applyWhispers(client, setMockWhispers([answered]));
    handleTradeCompleted({ withPlayer: "buyer1", tradeType: "sale", offeredItems: [{ name: "Nova Prime Blueprint", qty: 1 }], whisper: answered });
    await expect.element(card.getByText("Completed in game · closes in 5 min")).toBeVisible();
    // What the backend reports after lowering the Nova Prime Set listing.
    const revertInfo = { orderId: "o1", itemId: "nova_prime_set", platinum: 180, originalQty: 2, newQty: 1, visible: true, ...NO_DETAILS };
    applyListingChanges(client, {
      withPlayer: "buyer1",
      changes: [
        {
          id: "1-o1",
          timestamp: 1,
          action: "decreased",
          itemName: "Nova Prime Set",
          withPlayer: "buyer1",
          platinum: 180,
          oldQty: 2,
          newQty: 1,
          revertInfo,
        },
      ],
    });
    applyWhispers(client, setMockWhispers([{ ...answered, revertInfo }]));
    await expect.element(card.getByText("WFM quantity 2 → 1")).toBeVisible();
    expect(write).toHaveBeenCalledWith("/w Buyer1 Nova Prime Set sold! Thank you.");

    await userEvent.click(card.getByRole("button", { name: "Revert" }));
    await expect.element(page.getByText("Listing restored")).toBeVisible();
    await userEvent.click(screen.getByText("Listings", { exact: true }));
    await expect.element(screen.getByRole("heading", { name: /^Auto-updated listings/ })).toBeVisible();
    write.mockRestore();
  });
});
