import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { clearMocks } from "@tauri-apps/api/mocks";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { page, userEvent } from "vitest/browser";
import { cleanup, render } from "vitest-browser-react";
import "../../theme/index.css";
import { resetMockStatistics } from "../../dev/fixtures/statistics";
import { installMocks } from "../../dev/installMocks";
import { ItemReport } from "./ItemReport";

function renderReport(search = "") {
  installMocks(search);
  resetMockStatistics();
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  return render(
    <QueryClientProvider client={client}>
      {/* The margin of a screen: at the edge of the window the suggestions keep moving. */}
      <div className="p-4">
        <ItemReport />
      </div>
    </QueryClientProvider>,
  );
}

describe("ItemReport", () => {
  beforeEach(() => {
    // The fixtures sit on 2026-11-12 and snapshots are filtered against the wall
    // clock. Only Date is faked so the async matchers keep their timers.
    vi.useFakeTimers({ toFake: ["Date"] });
    vi.setSystemTime(new Date("2026-11-12T12:00:00Z"));
    localStorage.removeItem("ff-item-report-order");
  });
  afterEach(async () => {
    await cleanup();
    clearMocks();
    vi.useRealTimers();
  });

  it("tracks an item, reorders and stops tracking after confirming", async () => {
    const screen = await renderReport();
    await userEvent.fill(screen.getByRole("combobox", { name: "Track an item" }), "soma");
    await userEvent.click(page.getByRole("option", { name: /^Soma/ }).first());
    await expect.element(screen.getByRole("heading", { name: "Soma" })).toBeVisible();

    await userEvent.click(screen.getByRole("button", { name: "Move Orokin Cell up" }));
    const headings = screen.getByRole("list", { name: "Tracked items" }).getByRole("heading");
    await expect.element(headings.first()).toHaveTextContent("Orokin Cell");
    expect(localStorage.getItem("ff-item-report-order")).toContain("/Res/OrokinCell");

    await userEvent.click(screen.getByRole("button", { name: "Stop tracking Plastids" }));
    await userEvent.click(page.getByRole("dialog").getByRole("button", { name: "Delete history" }));
    await expect.element(screen.getByRole("heading", { name: "Plastids" })).not.toBeInTheDocument();
  });

  it("reads the chart with the keyboard", async () => {
    const screen = await renderReport();
    const chart = screen.getByRole("slider", { name: "Orokin Cell quantity, last 30 days" });
    await expect.element(chart).toHaveAttribute("aria-valuenow", "20");
    await userEvent.click(chart);
    await userEvent.keyboard("{Home}");
    await expect.element(chart).toHaveAttribute("aria-valuenow", "0");
    await userEvent.keyboard("{ArrowRight}");
    await expect.element(chart).toHaveAttribute("aria-valuenow", "1");
  });

  it("says when no item is tracked", async () => {
    const screen = await renderReport("?scenario=empty");
    await expect.element(screen.getByText("No items tracked yet.")).toBeVisible();
  });
});
