import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { afterEach, expect, it, vi } from "vitest";
import { page } from "vitest/browser";
import { cleanup, render } from "vitest-browser-react";
import { appKeys } from "../api/app";
import { quantitiesKeys } from "../api/inventory";
import { settingsKeys } from "../api/settings";
import { InventoryNotice } from "./InventoryNotice";

afterEach(async () => {
  await cleanup();
  clearMocks();
});

async function mount(scanner: boolean, quantities: Record<string, number>, running = false) {
  mockIPC((cmd) =>
    cmd === "load_settings" ? JSON.stringify({ memoryScannerEnabled: scanner }) : cmd === "get_current_quantities" ? quantities : null,
  );
  const client = new QueryClient({ defaultOptions: { queries: { retry: false, staleTime: Infinity } } });
  client.setQueryData(appKeys.game, { running, scannedAt: null });
  const onOpenSettings = vi.fn();
  await render(
    <QueryClientProvider client={client}>
      <InventoryNotice onOpenSettings={onOpenSettings} />
    </QueryClientProvider>,
  );
  return { client, onOpenSettings };
}

it("says the inventory is no longer updated while the scanner is off, and leads to the switch", async () => {
  const { onOpenSettings } = await mount(false, { "/Res/Ferrite": 5 });
  await expect.element(page.getByRole("alert").getByText("so your inventory is not updated", { exact: false })).toBeVisible();
  await page.getByRole("button", { name: "Open scanner settings" }).click();
  expect(onOpenSettings).toHaveBeenCalledOnce();
});

it("asks for a mission until the first inventory is there", async () => {
  const { client } = await mount(true, {});
  await expect
    .element(page.getByRole("status").getByText("Start Warframe, then complete a mission or visit a relay.", { exact: false }))
    .toBeVisible();
  client.setQueryData(appKeys.game, { running: true, scannedAt: null });
  await expect.element(page.getByRole("status").getByText("Warframe is running", { exact: false })).toBeVisible();
  client.setQueryData(quantitiesKeys.all, { "/Res/Ferrite": 5 });
  await expect.element(page.getByRole("status")).not.toBeInTheDocument();
});

it("stays closed until the reason changes", async () => {
  const { client } = await mount(false, { "/Res/Ferrite": 5 });
  await page.getByRole("button", { name: "Dismiss" }).click();
  await expect.element(page.getByRole("alert")).not.toBeInTheDocument();
  client.setQueryData(quantitiesKeys.all, {});
  await expect.element(page.getByRole("alert").getByText("so HexDesk cannot see your inventory", { exact: false })).toBeVisible();
  client.setQueryData(settingsKeys.all, { memoryScannerEnabled: true });
  await expect.element(page.getByRole("status").getByText("has not been read yet", { exact: false })).toBeVisible();
});
