import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { page, userEvent } from "vitest/browser";
import { cleanup, render } from "vitest-browser-react";
import "../../theme/index.css";
import { handleCommand } from "../../dev/fixtures";
import { resetMockRivens } from "../../dev/fixtures/rivens";
import { resetMockTrading } from "../../dev/fixtures/trading";
import { installMocks } from "../../dev/installMocks";
import { ToastRegion } from "../../primitives/overlay";
import { openRiven, useRivenFocus } from "../../state/navigation";
import { RivensScreen } from "./RivensScreen";

async function renderScreen({ search = "", loggedIn = true } = {}) {
  installMocks(search);
  resetMockRivens();
  resetMockTrading(loggedIn);
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  return render(
    <QueryClientProvider client={client}>
      <RivensScreen />
      <ToastRegion />
    </QueryClientProvider>,
  );
}

const weapon = () => page.getByRole("combobox", { name: "Weapon" });

async function pick(name: string, typed: string) {
  await userEvent.fill(weapon(), typed);
  await userEvent.click(page.getByRole("option", { name }));
}

describe("RivensScreen", () => {
  afterEach(async () => {
    // Unmount first: the analyzer unlistens riven-unveiled and needs the event mocks.
    await cleanup();
    clearMocks();
  });
  beforeEach(() => {
    sessionStorage.removeItem("ff-mock-settings");
  });

  it("opens on My rivens at a riven another screen asked for, once", async () => {
    openRiven("riv2");
    const screen = await renderScreen();
    await expect.element(screen.getByRole("tab", { name: "My rivens" })).toHaveAttribute("aria-selected", "true");
    const focused = page.getByRole("listitem").filter({ has: page.getByRole("heading", { name: /^Lato/ }) });
    await expect.element(focused).toHaveAttribute("aria-current", "true");
    const Probe = () => <span>focus: {useRivenFocus() ?? "none"}</span>;
    await render(<Probe />);
    await expect.element(page.getByText("focus: none")).toBeInTheDocument();
  });

  it("picks a weapon from the suggestions and analyses the roll", async () => {
    const screen = await renderScreen();
    await pick("Soma", "som");
    await userEvent.click(screen.getByRole("button", { name: "Critical Damage", exact: true }));
    await userEvent.click(screen.getByRole("button", { name: "Critical Chance", exact: true }));
    await userEvent.click(screen.getByRole("button", { name: "Multishot", exact: true }));
    const analysis = screen.getByRole("region", { name: "Analysis" });
    // Every wanted stat, but no negative: a harmless one is still to come.
    await expect.element(analysis.getByText("MEDIOCRE — reroll").first()).toBeVisible();
    await expect.element(analysis.getByText(/^A harmless negative: Zoom \/ Recoil \/ Impact/)).toBeVisible();
    await userEvent.click(screen.getByRole("button", { name: "Zoom", exact: true }));
    await expect.element(analysis.getByText("Not needed").first()).toBeVisible();
    await userEvent.click(screen.getByRole("button", { name: "Zoom is positive; make it negative" }));
    await expect.element(analysis.getByText("GREAT — sell it")).toBeVisible();
    await expect.element(analysis.getByText("Safe negative")).toBeVisible();
    await userEvent.click(screen.getByRole("button", { name: "Multishot is positive; make it negative" }));
    await expect.element(analysis.getByText("Harmful").first()).toBeVisible();
  });

  it("saves a roll only with values", async () => {
    const screen = await renderScreen();
    await pick("Lato", "lat");
    await userEvent.click(screen.getByRole("button", { name: "Heat", exact: true }));
    await userEvent.click(screen.getByRole("button", { name: "Save roll" }));
    await expect.element(page.getByText("Add a value to every stat before saving.")).toBeVisible();
    await userEvent.fill(screen.getByRole("textbox", { name: "Heat value" }), "90");
    await userEvent.click(screen.getByRole("button", { name: "Save roll" }));
    await expect.element(page.getByText("Roll saved")).toBeVisible();
    await expect.element(screen.getByRole("heading", { name: /Saved rolls \(3\/50\)/ })).toBeVisible();
  });

  it("renames, edits, compares and deletes saved rolls", async () => {
    const screen = await renderScreen();
    const name = screen.getByRole("textbox", { name: "Name of Soma · 2 Nov 2026" });
    await userEvent.fill(name, "Keeper");
    await userEvent.keyboard("{Enter}");
    await expect.element(screen.getByRole("button", { name: "Compare Keeper" })).toBeVisible();

    await userEvent.click(screen.getByRole("button", { name: "Edit Keeper" }));
    const form = screen.getByRole("form", { name: "Edit Keeper" });
    await userEvent.fill(form.getByRole("textbox", { name: "Multishot value" }), "95");
    await userEvent.click(form.getByRole("button", { name: "Save changes" }));
    await expect.element(page.getByText("Roll updated")).toBeVisible();

    await userEvent.click(screen.getByRole("button", { name: "Compare Keeper" }));
    await userEvent.click(screen.getByRole("button", { name: "Compare Soma · 5 Nov 2026" }));
    await expect.element(screen.getByRole("region", { name: "Comparison" })).toBeVisible();

    await userEvent.click(screen.getByRole("button", { name: "Delete Soma · 5 Nov 2026" }));
    await userEvent.click(page.getByRole("dialog").getByRole("button", { name: "Delete" }));
    await expect.element(screen.getByRole("heading", { name: /Saved rolls \(1\/50\)/ })).toBeVisible();
    await expect.element(screen.getByRole("region", { name: "Comparison" })).not.toBeInTheDocument();
  });

  it("rates a saved roll again when a stat changes", async () => {
    const screen = await renderScreen();
    const card = page.getByRole("article").filter({ has: page.getByRole("button", { name: "Compare Soma · 2 Nov 2026" }) });
    await expect.element(card.getByText("GOOD · 67%")).toBeVisible();
    await expect.element(card.getByText("-34% Zoom")).toBeVisible();

    await userEvent.click(screen.getByRole("button", { name: "Edit Soma · 2 Nov 2026" }));
    await userEvent.click(screen.getByRole("button", { name: "Multishot is positive; make it negative" }));
    await userEvent.click(screen.getByRole("button", { name: "Save changes" }));
    await expect.element(card.getByText("-88% Multishot")).toBeVisible();
    await expect.element(card.getByText("BAD · 33%")).toBeVisible();
  });

  it("keeps the saved roll when an edit fails", async () => {
    const screen = await renderScreen();
    const commands: string[] = [];
    mockIPC(
      (cmd, args) => {
        commands.push(cmd);
        if (cmd === "update_saved_riven_roll") throw new Error("disk full");
        return handleCommand(cmd, args, "default");
      },
      { shouldMockEvents: true },
    );
    await userEvent.click(screen.getByRole("button", { name: "Edit Soma · 2 Nov 2026" }));
    await userEvent.fill(screen.getByRole("textbox", { name: "Multishot value" }), "95");
    await userEvent.click(screen.getByRole("button", { name: "Save changes" }));
    await expect.element(page.getByText("Could not update the roll")).toBeVisible();
    // What was typed stays in the form, and the saved roll is untouched.
    await expect.element(screen.getByRole("textbox", { name: "Multishot value" })).toHaveValue("95");
    await userEvent.click(screen.getByRole("button", { name: "Cancel" }));
    await expect.element(screen.getByText("+88% Multishot")).toBeVisible();
    expect(commands).not.toContain("delete_saved_riven_roll");
  });

  it("lists owned rivens with computed stats and posts an auction", async () => {
    const screen = await renderScreen();
    await userEvent.click(screen.getByRole("tab", { name: "My rivens" }));
    await expect.element(screen.getByText("+102.3% Critical Damage")).toBeVisible();
    await expect.element(screen.getByText("x1.47 Damage to Grineer")).toBeVisible();
    await userEvent.click(screen.getByRole("button", { name: "Sell Soma riven" }));
    const dialog = page.getByRole("dialog", { name: "Post riven auction" });
    await userEvent.click(dialog.getByText("Direct sale", { exact: true }));
    await userEvent.fill(dialog.getByRole("spinbutton", { name: "Selling price (platinum)" }), "250");
    await userEvent.click(dialog.getByRole("button", { name: "Post direct sale" }));
    await expect.element(page.getByText("Direct sale posted")).toBeVisible();
  });

  it("lists an unrevealed riven as unrevealed, under the name warframe.market uses", async () => {
    const screen = await renderScreen();
    const orders: unknown[] = [];
    mockIPC(
      (cmd, args) => {
        if (cmd === "wfm_create_order") orders.push(args);
        return handleCommand(cmd, args, "default");
      },
      { shouldMockEvents: true },
    );
    await userEvent.click(screen.getByRole("tab", { name: "My rivens" }));
    await userEvent.click(screen.getByRole("button", { name: "Sell unrevealed Shotgun riven" }));
    await userEvent.click(page.getByRole("dialog").getByRole("button", { name: "Create sell order" }));
    await expect.element(page.getByText("Sell order created")).toBeVisible();
    expect(orders).toMatchObject([{ itemId: "shotgun_riven_mod_veiled", details: { subtype: "unrevealed", rank: null } }]);
  });

  it("asks to log in before selling", async () => {
    const screen = await renderScreen({ loggedIn: false });
    await userEvent.click(screen.getByRole("tab", { name: "My rivens" }));
    await expect.element(screen.getByText(/to sell rivens/)).toBeVisible();
    await userEvent.click(screen.getByRole("button", { name: "Sell unrevealed Shotgun riven" }));
    await expect.element(page.getByText("Log in to warframe.market first")).toBeVisible();
    await expect.element(page.getByRole("dialog")).not.toBeInTheDocument();
  });
});
