import { Pencil } from "lucide-react";
import { useState } from "react";
import { useWfmUser } from "../../api/market";
import { updateOrder, useMyOrders, useTradingAction } from "../../api/trading";
import { fillsTrades, wholeTrades } from "../../domain/market";
import { orderSummary, type WfmManagedOrder } from "../../domain/trading";
import { Button, IconButton } from "../../primitives/actions";
import { Alert } from "../../primitives/display";
import { FormField, Input, RadioGroup } from "../../primitives/forms";
import { toast } from "../../primitives/overlay";
import { fmt } from "./shared";

function EditListingForm({ order, onDone }: { order: WfmManagedOrder; onDone: (saved: boolean) => void }) {
  const [platinum, setPlatinum] = useState(order.platinum);
  const [quantity, setQuantity] = useState(order.quantity);
  const [visible, setVisible] = useState<"visible" | "hidden">(order.visible ? "visible" : "hidden");
  const action = useTradingAction();
  const whole = fillsTrades(quantity, order.perTrade);
  return (
    <form
      aria-label={`Edit listing: ${orderSummary(order)}`}
      className="flex flex-col gap-3"
      onSubmit={(event) => {
        event.preventDefault();
        action.mutate(() => updateOrder({ orderId: order.id, platinum, quantity, visible: visible === "visible" }), {
          onSuccess: () => {
            toast({ title: "Listing saved", tone: "success" });
            onDone(true);
          },
        });
      }}
    >
      <div className="flex flex-wrap items-end gap-3">
        <FormField label="Price (platinum)" className="w-28">
          <Input
            type="number"
            size="sm"
            min={1}
            value={platinum}
            onChange={(e) => {
              setPlatinum(Math.max(1, Math.round(Number(e.target.value))));
            }}
          />
        </FormField>
        <FormField label="Quantity" className="w-20">
          <Input
            type="number"
            size="sm"
            min={1}
            value={quantity}
            onChange={(e) => {
              setQuantity(Math.max(1, Math.round(Number(e.target.value))));
            }}
          />
        </FormField>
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
      {!whole && <Alert tone="warning">{wholeTrades(order.perTrade)}</Alert>}
      {action.isError && (
        <Alert tone="danger" title="The listing was not saved.">
          {action.error.message || String(action.error)}
        </Alert>
      )}
      <div className="flex justify-end gap-2">
        <Button
          variant="ghost"
          onClick={() => {
            onDone(false);
          }}
        >
          Cancel
        </Button>
        <Button type="submit" variant="primary" loading={action.isPending} disabled={!whole}>
          Save listing
        </Button>
      </div>
    </form>
  );
}

const NO_ORDERS: readonly WfmManagedOrder[] = [];

/**
 * Your own listings of an item, above its market in the item window. `editing`
 * is the order whose form is open from the start; `onEdited` runs when that
 * form is saved or cancelled. The form of another listing opens with its pencil.
 */
export function OwnListings({ slug, editing, onEdited }: { slug: string; editing: string | null; onEdited: () => void }) {
  const user = useWfmUser();
  const orders = useMyOrders(user !== null);
  const [open, setOpen] = useState(editing);
  const own = (user === null ? NO_ORDERS : (orders.data ?? NO_ORDERS)).filter((o) => o.slug === slug);
  if (own.length === 0) return null;
  return (
    <section aria-labelledby="own-listings" className="flex flex-col gap-2 rounded-lg border border-accent p-3">
      <h3 id="own-listings" className="text-sm font-semibold">
        {own.length === 1 ? "Your listing" : "Your listings"}
      </h3>
      <ul className="flex flex-col gap-2">
        {own.map((order) => (
          <li key={order.id} className="flex flex-col gap-2">
            <div className="flex items-center gap-3 text-sm">
              <span className="min-w-0 flex-1">
                {orderSummary(order)}
                {!order.visible && <span className="text-muted"> · Hidden</span>}
              </span>
              <span className="font-semibold tabular-nums">{fmt(order.platinum)}p</span>
              <span className="text-muted tabular-nums">×{fmt(order.quantity)}</span>
              {open !== order.id && (
                <IconButton
                  icon={Pencil}
                  size="sm"
                  label={`Edit listing: ${orderSummary(order)}`}
                  onClick={() => {
                    setOpen(order.id);
                  }}
                />
              )}
            </div>
            {open === order.id && (
              <EditListingForm
                order={order}
                onDone={() => {
                  setOpen(null);
                  if (order.id === editing) onEdited();
                }}
              />
            )}
          </li>
        ))}
      </ul>
    </section>
  );
}
