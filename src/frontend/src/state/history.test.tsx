import { describe, expect, it } from "vitest";
import { render } from "vitest-browser-react";
import { goBack, goForward, keepInHistory, openScreen, useCurrentScreen, useOpenItem, useView, type ScreenId } from "./history";
import { openItemInfo } from "./itemInfo";
import { closeItemWindow } from "./itemWindow";
import { clearVendorFocus, openVendor } from "./navigation";

const item = (name: string) => {
  openItemInfo({ uniqueName: `/${name}`, name, category: "Resources" });
};
const fissure = (key: string) => {
  openScreen("timers", { tab: "fissures", fissure: key });
};

function Where() {
  const screen = useCurrentScreen();
  const [timers] = useView("timers", "tab");
  const [inventory] = useView("inventory", "tab");
  const [settings] = useView("settings", "tab");
  const tabs: Partial<Record<ScreenId, string>> = { timers, inventory, settings };
  const [details] = useView("timers", "fissure");
  const name = useOpenItem()?.item?.name;
  return <p>{[screen, tabs[screen], screen === "timers" && details, name && `(${name})`].filter(Boolean).join(" ")}</p>;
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

  it("goes from one item to the item before it, and out of the item window", async () => {
    const at = await where();
    openScreen("foundry");
    item("Ferrite");
    item("Forma");
    item("Forma");
    await at().toBe("foundry (Forma)");
    goBack();
    await at().toBe("foundry (Ferrite)");
    goBack();
    await at().toBe("foundry");
    goForward();
    goForward();
    await at().toBe("foundry (Forma)");
    // Closing the window leaves every item, and is the same step as going back.
    closeItemWindow();
    await at().toBe("foundry");
    goForward();
    await at().toBe("foundry (Ferrite)");
    openScreen("market");
    await at().toBe("market");
  });

  it("closes details as going back does, unless they were opened from elsewhere", async () => {
    const at = await where();
    function Close() {
      const [, choose] = useView("timers", "fissure");
      return (
        <button
          type="button"
          onClick={() => {
            choose(null);
          }}
        >
          Close
        </button>
      );
    }
    openScreen("timers", { tab: "fissures" });
    fissure("a");
    const { container } = await render(<Close />);
    const close = () => {
      container.querySelector("button")?.click();
    };
    close();
    goForward();
    await at().toBe("timers fissures a");
    openScreen("timers", { tab: "world" });
    openScreen("timers", { tab: "fissures" });
    close();
    await at().toBe("timers fissures");
    goBack();
    await at().toBe("timers fissures a");
  });

  it("leaves out the steps to what is gone", async () => {
    const at = await where();
    openScreen("timers", { tab: "fissures" });
    fissure("a");
    openScreen("timers", { fissure: null });
    fissure("b");
    openScreen("foundry");
    goBack();
    keepInHistory("timers", "fissure", ["b", "c"]);
    await at().toBe("timers fissures b");
    goBack();
    await at().toBe("timers fissures");
    goBack();
    await at().toBe("inventory items");
    goForward();
    goForward();
    goForward();
    await at().toBe("foundry");
  });
});
