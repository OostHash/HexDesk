import { MessageSquare, ShoppingCart } from "lucide-react";
import { useEffect, useId, useRef, useState, type ReactNode } from "react";
import { useItemInfo, useItemMarket, useWfmUser } from "../../api/market";
import { useCreateOrder } from "../../api/trading";
import {
  defaultDetails,
  fillsTrades,
  MAX_PER_TRADE,
  sparkline,
  statusLabel,
  whisper,
  wholeTrades,
  type OrderDetails,
  type WfmItemInfo,
  type WfmPublicOrder,
  type WfmStatPoint,
} from "../../domain/market";
import { Button, IconButton } from "../../primitives/actions";
import { Table, type TableColumn } from "../../primitives/data";
import { Alert } from "../../primitives/display";
import { FormField, Input, RadioGroup, Select } from "../../primitives/forms";
import { Tab, TabList, TabPanel, Tabs } from "../../primitives/navigation";
import { toast } from "../../primitives/overlay";
import { fmt, type MarketTarget } from "./shared";

type Side = "sell" | "buy";

function PriceChart({ history }: { history: readonly WfmStatPoint[] }) {
  const gradient = useId();
  const line = sparkline(history);
  if (!line) return null;
  return (
    <figure className="flex flex-col gap-1">
      <svg
        role="img"
        aria-label={`Price over the last three weeks: low ${fmt(line.low)}, now ${fmt(line.last)}, high ${fmt(line.high)} platinum`}
        viewBox="0 0 320 56"
        preserveAspectRatio="none"
        className="block h-14 w-full"
      >
        <defs>
          <linearGradient id={gradient} x1="0" y1="0" x2="0" y2="1">
            <stop offset="0%" stopColor="var(--hex-accent)" stopOpacity="0.3" />
            <stop offset="100%" stopColor="var(--hex-accent)" stopOpacity="0" />
          </linearGradient>
        </defs>
        <polygon points={line.area} fill={`url(#${gradient})`} />
        <polyline
          points={line.points}
          fill="none"
          stroke="var(--hex-accent)"
          strokeWidth="1.8"
          strokeLinejoin="round"
          vectorEffect="non-scaling-stroke"
        />
      </svg>
      <figcaption className="flex justify-between text-xs text-muted tabular-nums" aria-hidden="true">
        <span>{fmt(line.low)}p low</span>
        <span className="font-semibold text-text">{fmt(line.last)}p now</span>
        <span>{fmt(line.high)}p high</span>
      </figcaption>
    </figure>
  );
}

const STATUS_CLASS: Record<string, string> = { ingame: "text-success", online: "text-info", offline: "text-muted" };

/** Players you can trade with now come first. */
const STATUS_ORDER: Readonly<Record<string, number>> = { ingame: 0, online: 1, offline: 2 };

function OrderTable({
  side,
  itemName,
  orders,
  loading,
  error,
  showRank,
  onMatch,
}: {
  side: Side;
  itemName: string;
  orders: readonly WfmPublicOrder[];
  loading: boolean;
  error: boolean;
  showRank: boolean;
  onMatch: ((price: number) => void) | null;
}) {
  const title = side === "sell" ? "Sellers" : "Buyers";
  const best = orders[0]?.platinum;
  const copy = (o: WfmPublicOrder) => {
    navigator.clipboard
      .writeText(whisper(o, side, itemName))
      .then(() => toast({ title: `Whisper to ${o.user.ingameName} copied`, description: "Paste it in the chat of Warframe.", tone: "success" }))
      .catch(() => toast({ title: "Could not copy the whisper", tone: "danger" }));
  };
  const columns: Array<TableColumn<WfmPublicOrder>> = [
    // First, so the buttons are in view however narrow the table is.
    {
      id: "actions",
      header: "Actions",
      width: "sm",
      hideHeader: true,
      cell: (o) => (
        <span className="flex gap-1">
          <IconButton
            icon={MessageSquare}
            size="sm"
            variant="solid"
            label={`Copy whisper to ${o.user.ingameName}`}
            onClick={() => {
              copy(o);
            }}
          />
          {onMatch && (
            <IconButton
              icon={ShoppingCart}
              size="sm"
              variant="solid"
              label={`Match ${fmt(o.platinum)} platinum in your own order`}
              onClick={() => {
                onMatch(o.platinum);
              }}
            />
          )}
        </span>
      ),
    },
    {
      id: "price",
      header: "Price",
      width: "sm",
      align: "end",
      sortValue: (o) => o.platinum,
      cell: (o) => <span className="font-semibold tabular-nums">{fmt(o.platinum)}p</span>,
    },
    {
      id: "qty",
      header: "Qty",
      width: "xs",
      align: "end",
      sortValue: (o) => o.quantity,
      cell: (o) => <span className="tabular-nums">{o.quantity}</span>,
    },
    {
      id: "status",
      header: "Status",
      width: "md",
      sortValue: (o) => STATUS_ORDER[o.user.status] ?? null,
      cell: (o) => <span className={STATUS_CLASS[o.user.status] ?? "text-muted"}>{statusLabel(o.user.status)}</span>,
    },
    {
      id: "player",
      header: "Player",
      sortValue: (o) => o.user.ingameName,
      cell: (o) => <span className="block max-w-32 truncate">{o.user.ingameName}</span>,
    },
    ...(showRank
      ? [
          {
            id: "rank",
            header: "Rank",
            width: "sm" as const,
            align: "end" as const,
            sortValue: (o: WfmPublicOrder) => o.rank,
            cell: (o: WfmPublicOrder) => <span className="tabular-nums">{o.rank ?? "—"}</span>,
          },
        ]
      : []),
  ];
  return (
    <div className="flex min-w-0 flex-col gap-2">
      <p className="text-sm text-muted">
        {side === "sell" ? "You buy from these players." : "You sell to these players."}
        {best !== undefined && (
          <>
            {" "}
            {side === "sell" ? "Cheapest" : "Best offer"} <span className="font-semibold text-text tabular-nums">{fmt(best)}p</span>.
          </>
        )}
      </p>
      {error ? (
        <p className="text-xs text-danger">Could not load the orders.</p>
      ) : (
        <Table
          label={`${title} of ${itemName}`}
          columns={columns}
          data={orders}
          getRowId={(o) => `${o.user.ingameName}-${String(o.platinum)}-${String(o.rank ?? "")}`}
          loading={loading}
          empty={side === "sell" ? "No sellers found." : "No buyers found."}
        />
      )}
    </div>
  );
}

/** A whole number from `min` to `max`. */
function CountField({
  label,
  value,
  min = 0,
  max,
  className,
  onChange,
}: {
  label: string;
  value: number;
  min?: number;
  max: number;
  className: string;
  onChange: (value: number) => void;
}) {
  return (
    <FormField label={label} className={className}>
      <Input
        type="number"
        size="sm"
        min={min}
        max={max}
        value={value}
        onChange={(e) => {
          onChange(Math.max(min, Math.min(max, Math.round(Number(e.target.value)))));
        }}
      />
    </FormField>
  );
}

const capitalize = (text: string) => text.charAt(0).toUpperCase() + text.slice(1);

/** What warframe.market wants to know about this item besides its rank; nothing for most items. */
function DetailFields({ item, details, onChange }: { item: WfmItemInfo; details: OrderDetails; onChange: (patch: Partial<OrderDetails>) => void }) {
  return (
    <>
      {details.subtype !== null && (
        <FormField label="Type" className="w-36">
          <Select
            size="sm"
            value={details.subtype}
            onChange={(e) => {
              onChange({ subtype: e.target.value });
            }}
          >
            {item.subtypes.map((subtype) => (
              <option key={subtype} value={subtype}>
                {capitalize(subtype)}
              </option>
            ))}
          </Select>
        </FormField>
      )}
      {details.perTrade !== null && (
        <CountField
          label="Per trade"
          className="w-24"
          min={1}
          max={MAX_PER_TRADE}
          value={details.perTrade}
          onChange={(perTrade) => {
            onChange({ perTrade });
          }}
        />
      )}
      {details.amberStars !== null && item.maxAmberStars !== null && (
        <CountField
          label={`Amber stars (0–${String(item.maxAmberStars)})`}
          className="w-32"
          max={item.maxAmberStars}
          value={details.amberStars}
          onChange={(amberStars) => {
            onChange({ amberStars });
          }}
        />
      )}
      {details.cyanStars !== null && item.maxCyanStars !== null && (
        <CountField
          label={`Cyan stars (0–${String(item.maxCyanStars)})`}
          className="w-32"
          max={item.maxCyanStars}
          value={details.cyanStars}
          onChange={(cyanStars) => {
            onChange({ cyanStars });
          }}
        />
      )}
    </>
  );
}

function OrderForm({
  slug,
  item,
  side,
  price,
  rank,
  onRankChange,
  onDone,
}: {
  slug: string;
  item: WfmItemInfo;
  side: Side;
  price: number;
  rank: number;
  onRankChange: (rank: number) => void;
  onDone: () => void;
}) {
  const [type, setType] = useState<Side>(side);
  const [platinum, setPlatinum] = useState(price);
  const [quantity, setQuantity] = useState(1);
  const [visible, setVisible] = useState<"visible" | "hidden">("visible");
  const [details, setDetails] = useState(() => defaultDetails(item, rank));
  const create = useCreateOrder(slug);
  const formRef = useRef<HTMLFormElement>(null);
  // A price matched in the order book opens the form above it, out of view.
  useEffect(() => {
    formRef.current?.scrollIntoView({ block: "nearest" });
  }, []);
  const { maxRank } = item;
  const whole = fillsTrades(quantity, details.perTrade);

  return (
    <form
      ref={formRef}
      aria-label="New order"
      className="flex flex-col gap-3 rounded-lg border border-border p-3"
      onSubmit={(event) => {
        event.preventDefault();
        create.mutate(
          {
            itemId: item.id,
            orderType: type,
            platinum,
            quantity,
            visible: visible === "visible",
            details: { ...details, rank: maxRank !== null ? rank : null },
          },
          {
            onSuccess: () => {
              toast({ title: `Order posted${visible === "hidden" ? " as hidden" : ""}`, tone: "success" });
              onDone();
            },
          },
        );
      }}
    >
      <div className="flex flex-wrap items-end gap-3">
        <RadioGroup
          legend="Order type"
          appearance="segmented"
          value={type}
          onValueChange={setType}
          options={[
            { value: "sell", label: "Sell" },
            { value: "buy", label: "Buy" },
          ]}
        />
        <FormField label="Price (platinum)" className="w-28">
          <Input
            type="number"
            size="sm"
            min={1}
            step={1}
            value={platinum}
            onChange={(e) => {
              setPlatinum(Math.round(Number(e.target.value)));
            }}
          />
        </FormField>
        <FormField label="Quantity" className="w-20">
          <Input
            type="number"
            size="sm"
            min={1}
            max={99}
            value={quantity}
            onChange={(e) => {
              setQuantity(Math.max(1, Math.min(99, Math.round(Number(e.target.value)))));
            }}
          />
        </FormField>
        {maxRank !== null && <CountField label={`Rank (0–${String(maxRank)})`} className="w-24" max={maxRank} value={rank} onChange={onRankChange} />}
        <DetailFields
          item={item}
          details={details}
          onChange={(patch) => {
            setDetails({ ...details, ...patch });
          }}
        />
        <RadioGroup
          legend="Visibility"
          appearance="segmented"
          value={visible}
          onValueChange={setVisible}
          options={[
            { value: "visible", label: "Visible" },
            { value: "hidden", label: "Hidden" },
          ]}
        />
      </div>
      {!whole && <Alert tone="warning">{wholeTrades(details.perTrade)}</Alert>}
      {create.isError && (
        <Alert tone="danger" title="The order was not posted.">
          {create.error.message || String(create.error)}
        </Alert>
      )}
      <div className="flex justify-end gap-2">
        <Button variant="ghost" onClick={onDone}>
          Cancel
        </Button>
        <Button type="submit" variant="primary" loading={create.isPending} disabled={platinum < 1 || !whole}>
          Post order
        </Button>
      </div>
    </form>
  );
}

const NO_ORDERS: readonly WfmPublicOrder[] = [];
const NO_HISTORY: readonly WfmStatPoint[] = [];

/**
 * The Market tab of the item window: posting an order, what is known about
 * selling the item (`facts`), price history and the order book. Your own
 * listings of the item are above it (OwnListings).
 */
export function MarketPanel({ target, facts }: { target: MarketTarget; facts?: ReactNode }) {
  const user = useWfmUser();
  const info = useItemInfo(target.slug);
  const item = info.data ?? null;
  const maxRank = item?.maxRank ?? null;
  const [rankInput, setRankInput] = useState(target.rank ?? 0);
  const [rank, setRank] = useState(target.rank ?? 0);
  useEffect(() => {
    const id = window.setTimeout(() => {
      setRank(rankInput);
    }, 350);
    return () => {
      window.clearTimeout(id);
    };
  }, [rankInput]);
  const orders = useItemMarket(target.slug, maxRank !== null ? rank : null, !info.isPending);
  const [shownSide, setShownSide] = useState<Side>("sell");
  const [form, setForm] = useState<{ id: number; side: Side; price: number } | null>(null);
  // While another rank loads, the previous answer is a placeholder: its history still holds, its book does not.
  const market = orders.isPlaceholderData ? undefined : orders.data;
  const median = market?.median48h ?? null;
  const book = { sell: market?.sell ?? NO_ORDERS, buy: market?.buy ?? NO_ORDERS };
  const openForm = (side: Side, price?: number) => {
    // A new id each time, so matching the same price again shows the form again too.
    setForm((open) => ({ id: (open?.id ?? 0) + 1, side, price: Math.round(price ?? market?.prefill[side] ?? 0) }));
  };
  const loading = info.isPending || orders.isPending || orders.isPlaceholderData;

  return (
    <div className="flex flex-col gap-4">
      {/* First, so it is in view: the order book below it is long. */}
      {!user ? (
        <p className="text-sm text-muted">Log in to warframe.market in the Trading tab to place orders.</p>
      ) : info.isPending ? null : !item ? (
        <p className="text-sm text-danger">warframe.market did not say what a listing of this item needs, so you cannot place orders for it now.</p>
      ) : form ? (
        <OrderForm
          key={form.id}
          slug={target.slug}
          item={item}
          side={form.side}
          price={form.price}
          rank={rankInput}
          onRankChange={setRankInput}
          onDone={() => {
            setForm(null);
          }}
        />
      ) : (
        <div className="flex flex-wrap gap-2">
          <Button
            onClick={() => {
              openForm("sell");
            }}
          >
            Sell{book.sell[0] ? ` at ${fmt(book.sell[0].platinum)}p` : ""}
          </Button>
          <Button
            onClick={() => {
              openForm("buy");
            }}
          >
            Buy{book.buy[0] ? ` at ${fmt(book.buy[0].platinum)}p` : ""}
          </Button>
        </div>
      )}
      {facts}
      {median !== null && (
        <p className="text-sm text-muted">
          48h median <span className="font-semibold text-text tabular-nums">{fmt(median)}p</span>
        </p>
      )}
      <PriceChart history={orders.data?.history ?? NO_HISTORY} />
      {maxRank !== null && (
        <div className="flex items-end gap-2">
          <FormField label="Showing rank" className="w-28">
            <Input
              type="number"
              size="sm"
              min={0}
              max={maxRank}
              value={rankInput}
              onChange={(e) => {
                setRankInput(Math.max(0, Math.min(maxRank, Math.round(Number(e.target.value)))));
              }}
            />
          </FormField>
          <span className="pb-1.5 text-sm text-muted">of {maxRank}</span>
        </div>
      )}
      <Tabs selectedKey={shownSide} onSelectionChange={setShownSide}>
        <TabList label="Orders" appearance="pills">
          <Tab id="sell">Sellers</Tab>
          <Tab id="buy">Buyers</Tab>
        </TabList>
        {(["sell", "buy"] as const).map((side) => (
          <TabPanel key={side} id={side}>
            <OrderTable
              side={side}
              itemName={target.name}
              orders={book[side]}
              loading={loading}
              error={orders.isError}
              showRank={maxRank !== null}
              onMatch={
                user && item
                  ? (p) => {
                      openForm(side, p);
                    }
                  : null
              }
            />
          </TabPanel>
        ))}
      </Tabs>
    </div>
  );
}
