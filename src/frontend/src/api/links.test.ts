import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { afterEach, describe, expect, it } from "vitest";
import { BUG_REPORT_URL, checkLink, DISCORD_INVITE_URL, openExternal } from "./links";
import { marketUrl } from "../domain/market";

afterEach(() => {
  clearMocks();
});

function calls() {
  const seen: { cmd: string; args: unknown }[] = [];
  mockIPC((cmd, args) => {
    seen.push({ cmd, args });
    return null;
  });
  return seen;
}

describe("checkLink", () => {
  it.each([
    "https://wiki.warframe.com/w/Serration",
    "https://wiki.warframe.com/w/Special:Search?search=Soma%20Prime",
    "https://warframe.market/settings/account",
    "https://steamstore-a.akamaihd.net/news/externalpost/steam_community_announcements/1",
    DISCORD_INVITE_URL,
    BUG_REPORT_URL,
  ])("allows %s", (link) => {
    expect(checkLink(link)).toEqual({ href: link });
  });

  it.each([
    ["javascript:alert(1)", "scheme"],
    ["file:///C:/Windows/System32/calc.exe", "scheme"],
    ["data:text/html,<script>alert(1)</script>", "scheme"],
    ["http://wiki.warframe.com/w/Serration", "scheme"],
    ["ms-settings:", "scheme"],
    ["wiki.warframe.com/w/Soma", "invalid"],
    ["", "invalid"],
    ["https://example.com/", "host"],
    ["https://wiki.warframe.com.example.com/", "host"],
    ["https://wiki.warframe.com:8443/", "host"],
    ["https://wiki.warframe.com@example.com/", "credentials"],
    ["https://user:secret@wiki.warframe.com/", "credentials"],
  ])("refuses %s (%s)", (link, refused) => {
    expect(checkLink(link)).toEqual({ refused });
  });
});

describe("openExternal", () => {
  it("opens an allowed link", async () => {
    const seen = calls();
    await openExternal("https://wiki.warframe.com/w/Soma");
    expect(seen.map((c) => c.cmd)).toEqual(["plugin:opener|open_url"]);
    expect(seen[0]?.args).toMatchObject({ url: "https://wiki.warframe.com/w/Soma" });
  });

  it("logs a refused link and does not open it", async () => {
    const seen = calls();
    await openExternal("javascript:alert(1)");
    expect(seen).toEqual([{ cmd: "log_refused_link", args: { link: "javascript:alert(1)", reason: "scheme" } }]);
  });
});

it("opens an item's page on warframe.market, and keeps a slug inside the path", () => {
  expect(checkLink(marketUrl("nova_prime_set"))).toEqual({ href: "https://warframe.market/items/nova_prime_set" });
  expect(checkLink(marketUrl("../x?y"))).toEqual({ href: "https://warframe.market/items/..%2Fx%3Fy" });
});
