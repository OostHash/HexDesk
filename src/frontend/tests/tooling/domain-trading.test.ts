import { describe, expect, it } from "vitest";
import {
  activeAuctions,
  auctionName,
  auctionPrice,
  completeWhisper,
  GHOST_MS,
  inviteText,
  isRivenOrder,
  orderName,
  pruneGhosts,
  revertHint,
  soldText,
  type WfmAuction,
  type WfmManagedOrder,
  type Whisper,
} from "../../src/domain/trading.ts";

const order = (id: string, item: WfmManagedOrder["item"], patch: Partial<WfmManagedOrder> = {}): WfmManagedOrder => ({
  id,
  type: "sell",
  platinum: 20,
  quantity: 2,
  visible: true,
  item,
  ...patch,
});
const names = new Map([["id-ash", "Ash Prime Set"]]);

describe("order names", () => {
  it("reads whichever field the API filled", () => {
    expect(orderName(order("1", { i18n: { en: { name: "Nova Prime Set" } } }), names)).toBe("Nova Prime Set");
    expect(orderName(order("2", { slug: "braton_prime_barrel" }), names)).toBe("Braton Prime Barrel");
    expect(orderName(order("3", undefined, { itemId: "id-ash" }), names)).toBe("Ash Prime Set");
    expect(orderName(order("4", undefined), names)).toBe("—");
  });

  it("splits rivens off", () => {
    expect(isRivenOrder(order("1", { slug: "rifle_riven_mod_veiled" }), names)).toBe(true);
    expect(isRivenOrder(order("2", { slug: "serration" }), names)).toBe(false);
  });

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
  const w = (id: string, from: string, completedAt?: number): Whisper => ({
    id,
    from,
    message: "",
    timestamp: "12:00",
    ...(completedAt !== undefined ? { completedAt } : {}),
  });

  it("completes the first open whisper of that player, case-insensitive", () => {
    const done = completeWhisper([w("1", "Tenno", 5), w("2", "tenno"), w("3", "Tenno")], "TENNO", 100);
    expect(done?.whisper.id).toBe("2");
    expect(done?.list.map((x) => x.completedAt)).toEqual([5, 100, undefined]);
    expect(completeWhisper([w("1", "Other")], "Tenno", 1)).toBeNull();
  });

  it("drops completed whispers after five minutes", () => {
    expect(pruneGhosts([w("1", "a", 0), w("2", "b")], GHOST_MS).map((x) => x.id)).toEqual(["2"]);
  });

  it("writes the whisper messages", () => {
    expect(inviteText("Tenno")).toBe("/w Tenno Hi! I'm online, come to my orbiter.");
    expect(soldText("Tenno", "Ash Prime Set")).toBe("/w Tenno Ash Prime Set sold! Thank you.");
    expect(soldText("Tenno")).toBe("/w Tenno Sold! Thank you.");
  });
});

describe("undo hints", () => {
  const revert = { orderId: "o", itemId: "i", platinum: 20, originalQty: 3, visible: true };
  it("says what an undo puts back", () => {
    expect(revertHint({ ...revert, newQty: 2 })).toBe("WFM quantity 3 → 2");
    expect(revertHint({ ...revert, newQty: 0 })).toBe("WFM listing sold (was ×3)");
  });
});
