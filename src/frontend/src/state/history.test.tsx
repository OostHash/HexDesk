import { describe, expect, it } from "vitest";
import { render } from "vitest-browser-react";
import { goBack, goForward, openScreen, useCurrentScreen, useView, type ScreenId } from "./history";
import { openVendor, clearVendorFocus } from "./navigation";

function Where() {
  const screen = useCurrentScreen();
  const [timers] = useView("timers", "tab");
  const [inventory] = useView("inventory", "tab");
  const [settings] = useView("settings", "tab");
  const tabs: Partial<Record<ScreenId, string>> = { timers, inventory, settings };
  const tab = tabs[screen];
  return <p>{tab ? `${screen} ${tab}` : screen}</p>;
}

async function where() {
  const { container } = await render(<Where />);
  return () => expect.poll(() => container.textContent);
}

describe("the history of the main window", () => {
  it("goes back and forward through screens and tabs", async () => {
    const at = await where();
    openScreen("timers");
    openScreen("timers", { tab: "duviri" });
    openScreen("foundry");
    await at().toBe("foundry");
    goBack();
    await at().toBe("timers duviri");
    goBack();
    await at().toBe("timers world");
    goBack();
    await at().toBe("inventory items");
    goBack();
    await at().toBe("inventory items");
    goForward();
    goForward();
    await at().toBe("timers duviri");
  });

  it("drops the steps forward when the player goes somewhere else", async () => {
    const at = await where();
    openScreen("timers");
    openScreen("foundry");
    goBack();
    openScreen("market");
    goForward();
    await at().toBe("market");
    goBack();
    await at().toBe("timers world");
  });

  it("takes opening what is already shown for no step", async () => {
    const at = await where();
    openScreen("timers", { tab: "duviri" });
    openScreen("timers");
    openScreen("timers", { tab: "duviri" });
    await at().toBe("timers duviri");
    goBack();
    await at().toBe("inventory items");
  });

  it("opens a vendor in one step", async () => {
    const at = await where();
    openScreen("timers", { tab: "nightwave" });
    openVendor("nightwave");
    clearVendorFocus();
    await at().toBe("inventory vendors");
    goBack();
    await at().toBe("timers nightwave");
  });

  it("starts a screen on its first tab, and Settings on the category used last", async () => {
    const at = await where();
    openScreen("timers", { tab: "duviri" });
    openScreen("settings", { tab: "data" });
    openScreen("timers");
    await at().toBe("timers world");
    openScreen("settings");
    await at().toBe("settings data");
  });
});
