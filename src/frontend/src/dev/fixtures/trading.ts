import { NO_DETAILS } from "../../domain/market";
import type { RevertInfo, WfmAuction, WfmManagedOrder, WfmSessionData, Whisper } from "../../domain/trading";
import type { Fixture } from "./scenario";

/**
 * warframe.market account in memory: listings (one riven order), two riven
 * auctions, and every write changes this state so the UI can be tested.
 * Login accepts any password except "wrong".
 */
/** The player's orders as the backend names them (src/backend/crates/market/src/orders.rs). */
const order = (
  o: Pick<WfmManagedOrder, "id" | "itemId" | "type" | "platinum" | "quantity" | "visible" | "name"> & Partial<WfmManagedOrder>,
): WfmManagedOrder => ({
  ...NO_DETAILS,
  slug: o.itemId,
  riven: false,
  ...o,
});

const initialOrders = (): WfmManagedOrder[] => [
  order({ id: "o1", itemId: "nova_prime_set", type: "sell", platinum: 180, quantity: 2, visible: true, name: "Nova Prime Set" }),
  order({ id: "o2", itemId: "serration", type: "sell", platinum: 14, quantity: 1, visible: false, rank: 10, name: "Serration" }),
  order({ id: "o3", itemId: "arcane_energize", type: "buy", platinum: 40, quantity: 1, visible: true, name: "Arcane Energize" }),
  order({ id: "o4", itemId: "braton_prime_barrel", type: "sell", platinum: 30, quantity: 1, visible: true, name: "Braton Prime Barrel" }),
  order({
    id: "o5",
    itemId: "rifle_riven_mod_veiled",
    type: "sell",
    platinum: 25,
    quantity: 3,
    visible: true,
    name: "Rifle Riven Mod (Veiled)",
    slug: "rifle_riven_mod_(veiled)",
    riven: true,
  }),
];

const initialAuctions = (): WfmAuction[] => [
  {
    id: "a1",
    starting_price: 400,
    buyout_price: null,
    top_bid: null,
    bids: 2,
    is_closed: false,
    is_direct_sell: false,
    visible: true,
    item: { weapon_url_name: "soma_prime", name: "critaata" },
  },
  {
    id: "a2",
    starting_price: 150,
    buyout_price: 150,
    top_bid: null,
    bids: 0,
    is_closed: false,
    is_direct_sell: true,
    visible: false,
    item: { weapon_url_name: "lato", name: "visi-tron" },
  },
  {
    id: "a3",
    starting_price: 90,
    buyout_price: null,
    top_bid: null,
    bids: 0,
    is_closed: true,
    is_direct_sell: true,
    visible: true,
    item: { weapon_url_name: "braton", name: "old" },
  },
];

let orders = initialOrders();
let auctions = initialAuctions();
/** A session with `status`, as the backend sends it. */
export const mockSession = (status = "invisible", patch: Partial<WfmSessionData> = {}): WfmSessionData => ({
  user: "Tenno",
  status,
  connection: status === "online" || status === "ingame" ? "connected" : "idle",
  untilMs: null,
  keepMinutes: null,
  ...patch,
});

let session: WfmSessionData | null = mockSession();
/** The backend's whisper inbox; mock mode reads no game log, so tests fill it. */
let whispers: Whisper[] = [];

/** Tests start from the same account. */
export function resetMockTrading(loggedIn = true) {
  orders = initialOrders();
  auctions = initialAuctions();
  session = loggedIn ? mockSession() : null;
  whispers = [];
}

/** Adds an order to the account, such as one for an item the backend does not know. */
export function addMockOrder(o: WfmManagedOrder) {
  orders = [...orders, o];
}

/** Changes the logged-in session, such as its connection, as the backend would. */
export function patchMockSession(patch: Partial<WfmSessionData>) {
  if (session) session = { ...session, ...patch };
}

/** Puts the inbox in the state the backend would have; returns it for the whispers-updated event. */
export function setMockWhispers(list: Whisper[]): Whisper[] {
  whispers = list;
  return whispers;
}

const patchOrder = (id: string, patch: Partial<WfmManagedOrder>) => {
  orders = orders.map((o) => (o.id === id ? { ...o, ...patch } : o));
};

export const tradingFixtures = {
  wfm_get_session: { default: () => session, empty: () => null } satisfies Fixture<WfmSessionData | null>,
  wfm_login: {
    alwaysDefault: true,
    default: ({ password }) => {
      if (password === "wrong") throw new Error("Invalid email or password");
      session = mockSession();
      return session;
    },
  } satisfies Fixture<WfmSessionData, { email: string; password: string; remember: boolean }>,
  wfm_logout: {
    alwaysDefault: true,
    default: () => {
      session = null;
      return null;
    },
  } satisfies Fixture<null>,
  wfm_set_status: {
    alwaysDefault: true,
    default: ({ status }) => {
      if (session) session = mockSession(status, { user: session.user, keepMinutes: session.keepMinutes });
      return null;
    },
  } satisfies Fixture<null, { status: "online" | "ingame" | "invisible" }>,
  wfm_set_keep_status: {
    alwaysDefault: true,
    default: ({ minutes }) => {
      if (session) session = { ...session, keepMinutes: minutes };
      return null;
    },
  } satisfies Fixture<null, { minutes: number | null }>,
  wfm_get_orders: { default: () => orders, empty: () => [] } satisfies Fixture<WfmManagedOrder[]>,
  wfm_update_order: {
    alwaysDefault: true,
    default: ({ orderId, platinum, quantity, visible }) => {
      patchOrder(orderId, { platinum, quantity, visible });
      return null;
    },
  } satisfies Fixture<unknown, { orderId: string; platinum: number; quantity: number; visible: boolean }>,
  wfm_delete_order: {
    alwaysDefault: true,
    default: ({ orderId }) => {
      orders = orders.filter((o) => o.id !== orderId);
      return null;
    },
  } satisfies Fixture<null, { orderId: string }>,
  get_whispers: { default: () => whispers, empty: () => [] } satisfies Fixture<Whisper[]>,
  dismiss_whisper: {
    alwaysDefault: true,
    default: ({ id }) => {
      whispers = whispers.filter((w) => w.id !== id);
      return null;
    },
  } satisfies Fixture<null, { id: number }>,
  dismiss_player_whispers: {
    alwaysDefault: true,
    default: ({ player }) => {
      whispers = whispers.filter((w) => w.from.toLowerCase() !== player.toLowerCase());
      return null;
    },
  } satisfies Fixture<null, { player: string }>,
  clear_whispers: {
    alwaysDefault: true,
    default: () => {
      whispers = [];
      return null;
    },
  } satisfies Fixture<null>,
  clear_whisper_revert: {
    alwaysDefault: true,
    default: ({ id }) => {
      whispers = whispers.map((w) => (w.id === id ? { ...w, revertInfo: null } : w));
      return null;
    },
  } satisfies Fixture<null, { id: number }>,
  wfm_revert_listing: {
    alwaysDefault: true,
    default: ({ revertInfo: r }) => {
      if (r.newQty > 0) patchOrder(r.orderId, { platinum: r.platinum, quantity: r.originalQty, visible: r.visible });
      else
        orders = [
          ...orders,
          order({
            id: `${r.orderId}-again`,
            itemId: r.itemId,
            type: "sell",
            platinum: r.platinum,
            quantity: r.originalQty,
            visible: r.visible,
            name: initialOrders().find((o) => o.itemId === r.itemId)?.name ?? "Unknown item",
          }),
        ];
      return null;
    },
  } satisfies Fixture<null, { revertInfo: RevertInfo }>,
  wfm_close_order: {
    alwaysDefault: true,
    default: ({ orderId, quantity }) => {
      const o = orders.find((x) => x.id === orderId);
      if (o && o.quantity > quantity) patchOrder(orderId, { quantity: o.quantity - quantity });
      else orders = orders.filter((x) => x.id !== orderId);
      return null;
    },
  } satisfies Fixture<unknown, { orderId: string; quantity: number }>,
  wfm_get_my_riven_auctions: { default: () => ({ payload: { auctions } }), empty: () => ({ payload: { auctions: [] } }) } satisfies Fixture<{
    payload?: { auctions?: WfmAuction[] };
  }>,
  wfm_set_auction_visible: {
    alwaysDefault: true,
    default: ({ auctionId, visible }) => {
      auctions = auctions.map((a) => (a.id === auctionId ? { ...a, visible } : a));
      return null;
    },
  } satisfies Fixture<null, { auctionId: string; visible: boolean }>,
  wfm_delete_auction: {
    alwaysDefault: true,
    default: ({ auctionId }) => {
      auctions = auctions.filter((a) => a.id !== auctionId);
      return null;
    },
  } satisfies Fixture<null, { auctionId: string }>,
  wfm_update_auction: {
    alwaysDefault: true,
    default: ({ auctionId, startingPrice, buyoutPrice, visible }) => {
      auctions = auctions.map((a) => (a.id === auctionId ? { ...a, starting_price: startingPrice, buyout_price: buyoutPrice, visible } : a));
      return null;
    },
  } satisfies Fixture<null, { auctionId: string; startingPrice: number; buyoutPrice: number | null; visible: boolean }>,
  wfm_switch_riven_type: {
    alwaysDefault: true,
    default: ({ auctionId, newIsDirectSell, startingPrice, buyoutPrice, visible }) => {
      auctions = auctions.map((a) =>
        a.id === auctionId
          ? { ...a, id: `${a.id}x`, is_direct_sell: newIsDirectSell, starting_price: startingPrice, buyout_price: buyoutPrice, visible, bids: 0 }
          : a,
      );
      return null;
    },
  } satisfies Fixture<unknown, { auctionId: string; newIsDirectSell: boolean; startingPrice: number; buyoutPrice: number | null; visible: boolean }>,
  add_trade: { alwaysDefault: true, default: () => 1 } satisfies Fixture<unknown, { params: unknown }>,
};
