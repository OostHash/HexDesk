import { describe, expect, it } from "vitest";
import { NO_DETAILS } from "../../src/domain/market.ts";
import { activeAuctions, auctionName, auctionPrice, inviteText, revertHint, soldText, type WfmAuction } from "../../src/domain/trading.ts";

describe("auctions", () => {
  it("names and prices auctions", () => {
    const a: WfmAuction = {
      id: "a",
      starting_price: 100,
      buyout_price: 300,
      top_bid: null,
      bids: 0,
      is_closed: false,
      is_direct_sell: false,
      visible: false,
      item: { weapon_url_name: "soma_prime", name: "critaata" },
    };
    expect(auctionName(a)).toEqual({ weapon: "Soma Prime", mod: "Critaata" });
    expect(auctionPrice(a)).toBe(100);
    expect(auctionPrice({ ...a, is_direct_sell: true })).toBe(300);
    expect(activeAuctions([a, { ...a, id: "b", visible: true }, { ...a, id: "c", is_closed: true }]).map((x) => x.id)).toEqual(["b", "a"]);
  });
});

describe("whispers", () => {
  it("writes the whisper messages", () => {
    expect(inviteText("Tenno")).toBe("/w Tenno Hi! I'm online, come to my orbiter.");
    expect(soldText("Tenno", "Ash Prime Set")).toBe("/w Tenno Ash Prime Set sold! Thank you.");
    expect(soldText("Tenno")).toBe("/w Tenno Sold! Thank you.");
  });
});

describe("undo hints", () => {
  const revert = { orderId: "o", itemId: "i", platinum: 20, originalQty: 3, visible: true, ...NO_DETAILS };
  it("says what an undo puts back", () => {
    expect(revertHint({ ...revert, newQty: 2 })).toBe("WFM quantity 3 → 2");
    expect(revertHint({ ...revert, newQty: 0 })).toBe("WFM listing sold (was ×3)");
  });
});
