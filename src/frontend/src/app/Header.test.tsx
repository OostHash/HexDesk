import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { clearMocks, mockIPC, mockWindows } from "@tauri-apps/api/mocks";
import { afterEach, expect, it, vi } from "vitest";
import { page } from "vitest/browser";
import { cleanup, render } from "vitest-browser-react";
import { appKeys } from "../api/app";
import { Header } from "./Header";
import { mockSession } from "../dev/fixtures/trading";
import type { WfmSessionData } from "../domain/trading";

afterEach(async () => {
  await cleanup();
  clearMocks();
});

type Backend = { settings?: Record<string, unknown>; session?: WfmSessionData | null; monitoring?: boolean; reportFlows?: number };

function setup(backend: Backend = {}) {
  const calls: string[] = [];
  mockWindows("main");
  mockIPC((cmd, args) => {
    calls.push(cmd);
    switch (cmd) {
      case "load_settings":
        return JSON.stringify(backend.settings ?? {});
      case "wfm_get_session":
        return backend.session ?? null;
      case "wfm_set_status": {
        const status = (args as { status: string }).status;
        if (backend.session) backend.session = mockSession(status, { user: backend.session.user, keepMinutes: backend.session.keepMinutes });
        return null;
      }
      case "get_monitor_status":
        return backend.monitoring ?? false;
      case "get_player_name":
        return "Tenno";
      case "test_report_flows":
        return backend.reportFlows ?? 0;
      case "export_test_report":
        backend.reportFlows = 0;
        return "C:/Users/Tenno/Downloads/hexdesk-test-report.zip";
      case "discard_test_report":
        backend.reportFlows = 0;
        return null;
      case "get_cache_statuses":
        return {
          worldstate: { state: "fresh", last_success: null, last_attempt: null, next_refresh: null, warning: null },
          catalogue: { state: "stale", last_success: null, last_attempt: null, next_refresh: null, warning: null },
        };
      default:
        return null;
    }
  });
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  const onOpenScreen = vi.fn();
  const onOpenSettings = vi.fn();
  return { calls, client, onOpenScreen, onOpenSettings };
}

const mount = ({ client, onOpenScreen, onOpenSettings }: { client: QueryClient; onOpenScreen: (id: string) => void; onOpenSettings: () => void }) =>
  render(
    <QueryClientProvider client={client}>
      <Header onOpenScreen={onOpenScreen} onOpenSettings={onOpenSettings} />
    </QueryClientProvider>,
  );

it("shows the account, and the memory scanner as OFF by default", async () => {
  const ctx = setup();
  ctx.client.setQueryData(appKeys.player, { name: null, masteryRank: 27 });
  await mount(ctx);
  await expect.element(page.getByText("MR 27")).toBeVisible();
  await expect.element(page.getByText("Memory")).toBeVisible();
  await expect.element(page.getByText("OFF")).toBeVisible();
  // OFF opens Settings.
  await page.getByRole("button", { name: /^Memory ?: OFF$/ }).click();
  expect(ctx.onOpenSettings).toHaveBeenCalledOnce();
});

it("pokes the scanner when the game is not found", async () => {
  const ctx = setup({ settings: { memoryScannerEnabled: true }, monitoring: true });
  await mount(ctx);
  const chip = page.getByRole("button", { name: /^Memory ?: No Game$/ });
  await chip.click();
  await expect.element(page.getByText("Checking…")).toBeVisible();
  expect(ctx.calls).toContain("poke_scan");
});

it("opens Market from the WFM chip when logged out", async () => {
  const ctx = setup();
  await mount(ctx);
  await page.getByRole("button", { name: /^WFM ?: Not logged in$/ }).click();
  expect(ctx.onOpenScreen).toHaveBeenCalledWith("market");
});

const statusPanel = () => page.getByRole("dialog", { name: "warframe.market status" });

it("shows the reported status and changes it from the header", async () => {
  const ctx = setup({ session: mockSession("ingame", { user: "tenno" }) });
  await mount(ctx);
  await page.getByRole("button", { name: /^WFM ?: In game$/ }).click();
  const panel = statusPanel();
  await expect.element(panel.getByRole("radio", { name: "In game" })).toBeChecked();
  await expect.element(panel.getByText("tenno")).toBeVisible();
  await panel.getByText("Online", { exact: true }).click();
  await expect.element(panel.getByRole("radio", { name: "Online" })).toBeChecked();
  expect(ctx.calls).toContain("wfm_set_status");
});

it("keeps a visible status for the chosen time", async () => {
  const ctx = setup({ session: mockSession("online") });
  await mount(ctx);
  await page.getByRole("button", { name: /^WFM ?: Online$/ }).click();
  const keep = statusPanel().getByRole("combobox", { name: "Keep status for" });
  await expect.element(keep).toHaveValue("connected");
  await keep.selectOptions("1 hour");
  await expect.element(keep).toHaveValue("60");
  expect(ctx.calls).toContain("wfm_set_keep_status");
});

it("shows when the connection is idle and reopens it when setting a visible status", async () => {
  const ctx = setup({ session: mockSession("invisible") });
  await mount(ctx);
  await page.getByRole("button", { name: /^WFM ?: Invisible$/ }).click();
  const panel = statusPanel();
  const connection = panel.getByRole("status");
  await expect.element(connection).toHaveTextContent("Connection: Idle");
  await expect.element(panel.getByRole("combobox", { name: "Keep status for" })).toBeDisabled();
  await panel.getByText("Online", { exact: true }).click();
  await expect.element(connection).toHaveTextContent("Connection: Open");
  await expect.element(panel.getByRole("radio", { name: "Online" })).toBeChecked();
  await panel.getByText("Invisible", { exact: true }).click();
  await expect.element(connection).toHaveTextContent("Connection: Idle");
  await expect.element(panel.getByRole("radio", { name: "Invisible" })).toBeChecked();
});

it("says why the status cannot be set while reconnecting", async () => {
  const ctx = setup({ session: mockSession("online", { connection: "reconnecting" }) });
  await mount(ctx);
  await page.getByRole("button", { name: /^WFM ?: Reconnecting…$/ }).click();
  await expect.element(statusPanel().getByRole("status")).toHaveTextContent("Connection: Reconnecting…");
  await expect.element(statusPanel().getByRole("radio", { name: "Online" })).toBeDisabled();
});

it("offers a new login when the connection closed", async () => {
  const ctx = setup({ session: mockSession("invisible", { connection: "closed" }) });
  await mount(ctx);
  await page.getByRole("button", { name: /^WFM ?: Not connected$/ }).click();
  await statusPanel().getByRole("button", { name: "Log in again" }).click();
  expect(ctx.calls).toContain("wfm_logout");
  expect(ctx.onOpenScreen).toHaveBeenCalledWith("market");
  await expect.element(page.getByRole("button", { name: /^WFM ?: Not logged in$/ })).toBeVisible();
});

it("logs out from the header", async () => {
  const ctx = setup({ session: mockSession("online") });
  await mount(ctx);
  await page.getByRole("button", { name: /^WFM ?: Online$/ }).click();
  await statusPanel().getByRole("button", { name: "Log out" }).click();
  expect(ctx.calls).toContain("wfm_logout");
  await expect.element(page.getByRole("button", { name: /^WFM ?: Not logged in$/ })).toBeVisible();
});

it("lists the data caches and refreshes them all", async () => {
  const ctx = setup();
  await mount(ctx);
  await page.getByRole("button", { name: /^Data ?: stale$/ }).click();
  const panel = page.getByRole("dialog", { name: "Data caches" });
  await expect.element(panel.getByText("Worldstate")).toBeVisible();
  await expect.element(panel.getByText("stale · never")).toBeVisible();
  await panel.getByRole("button", { name: "Refresh all data" }).click();
  await expect.element(panel.getByRole("button", { name: /Refreshing…/ })).toHaveAttribute("aria-busy", "true");
  expect(ctx.calls).toContain("refresh_all_caches");
});

it("shows no test report while nothing was marked wrong", async () => {
  const ctx = setup();
  ctx.client.setQueryData(appKeys.player, { name: null, masteryRank: 27 });
  await mount(ctx);
  await expect.element(page.getByText("MR 27")).toBeVisible();
  await vi.waitFor(() => {
    expect(ctx.calls).toContain("test_report_flows");
  });
  expect(page.getByText(/Test report/).query()).toBeNull();
});

it("exports the waiting test report only when asked", async () => {
  const ctx = setup({ reportFlows: 2 });
  await mount(ctx);
  await page.getByRole("button", { name: /Test report · 2 screens/ }).click();
  const panel = page.getByRole("dialog", { name: "Test report" });
  expect(ctx.calls).not.toContain("export_test_report");
  await panel.getByRole("button", { name: "Export to Downloads" }).click();
  await vi.waitFor(() => {
    expect(ctx.calls).toContain("export_test_report");
  });
  await expect.element(page.getByRole("button", { name: /Test report/ })).not.toBeInTheDocument();
});

it("asks before discarding the waiting test report", async () => {
  const ctx = setup({ reportFlows: 1 });
  await mount(ctx);
  await page.getByRole("button", { name: /Test report · 1 screen/ }).click();
  const panel = page.getByRole("dialog", { name: "Test report" });
  await panel.getByRole("button", { name: "Discard…" }).click();
  await expect.element(panel.getByText("Discard 1 screen without saving a report?", { exact: false })).toBeVisible();
  expect(ctx.calls).not.toContain("discard_test_report");
  await panel.getByRole("button", { name: "Discard", exact: true }).click();
  await vi.waitFor(() => {
    expect(ctx.calls).toContain("discard_test_report");
  });
});
