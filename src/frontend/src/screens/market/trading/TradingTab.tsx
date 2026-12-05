import { useQueryClient } from "@tanstack/react-query";
import { LogOut } from "lucide-react";
import { useEffect, useState } from "react";
import { markRead, useLogout, useSession, useSetKeepStatus, useSetStatus, useUnread } from "../../../api/trading";
import { connectionBadge, KEEP_STATUS_CHOICES, STATUS_LABEL, type SettableStatus } from "../../../domain/trading";
import { Button } from "../../../primitives/actions";
import { Alert, Badge, Spinner } from "../../../primitives/display";
import { RadioGroup, Select } from "../../../primitives/forms";
import type { MarketTarget } from "../shared";
import { ListingsPanel } from "./ListingsPanel";
import { LoginPanel } from "./LoginPanel";
import { MessagesPanel } from "./MessagesPanel";

type View = "listings" | "messages";

/** warframe.market account: login, status, listings and trade whispers. */
export function TradingTab({ onEdit }: { onEdit: (target: MarketTarget) => void }) {
  const queryClient = useQueryClient();
  const session = useSession();
  const setStatus = useSetStatus();
  const setKeep = useSetKeepStatus();
  const logout = useLogout();
  const unread = useUnread();
  const [view, setView] = useState<View>("listings");

  // Whispers that arrive while Messages is open are read right away.
  useEffect(() => {
    if (view === "messages" && unread > 0) markRead(queryClient);
  }, [view, unread, queryClient]);

  if (session.isPending) {
    return (
      <div className="flex flex-1 items-center justify-center p-6">
        <Spinner label="Connecting to warframe.market…" />
      </div>
    );
  }
  const user = session.data;
  if (!user) return <LoginPanel />;
  const badge = connectionBadge(user.connection, user.status);
  const connected = user.connection === "connected";
  const statusError = setStatus.error ?? setKeep.error;

  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <div className="flex shrink-0 flex-wrap items-center gap-3 border-b border-border bg-bg px-4 py-3 lg:px-6">
        <RadioGroup
          legend="Trading view"
          hideLegend
          appearance="segmented"
          value={view}
          onValueChange={setView}
          options={[
            { value: "listings", label: "Listings" },
            { value: "messages", label: unread > 0 ? `Messages (${String(unread)} new)` : "Messages" },
          ]}
        />
        <div className="ms-auto flex flex-wrap items-center gap-3">
          {badge && <Badge tone={badge.tone}>{badge.label}</Badge>}
          <RadioGroup
            legend="Status on warframe.market"
            hideLegend
            appearance="segmented"
            value={user.status === "offline" ? ("" as SettableStatus) : user.status}
            onValueChange={(status) => {
              setStatus.mutate(status);
            }}
            options={(["online", "ingame", "invisible"] as const).map((s) => ({ value: s, label: STATUS_LABEL[s], disabled: !connected }))}
          />
          {connected && user.untilMs != null && (
            <span className="text-xs text-muted">Until {new Date(user.untilMs).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" })}</span>
          )}
          <label className="flex items-center gap-2 text-xs text-muted">
            Keep status for
            <Select
              size="sm"
              value={user.keepMinutes == null ? "connected" : String(user.keepMinutes)}
              onChange={(e) => {
                setKeep.mutate(e.target.value === "connected" ? null : Number(e.target.value));
              }}
              className="w-40"
            >
              {KEEP_STATUS_CHOICES.map((c) => (
                <option key={c.label} value={c.minutes == null ? "connected" : String(c.minutes)}>
                  {c.label}
                </option>
              ))}
            </Select>
          </label>
          <span className="text-sm font-semibold">{user.user}</span>
          <Button size="sm" variant="ghost" leadingIcon={LogOut} onClick={logout}>
            Log out
          </Button>
        </div>
      </div>
      {statusError && (
        <Alert tone="danger" title="Could not change your status." className="m-3 shrink-0">
          {statusError.message || String(statusError)}
        </Alert>
      )}
      <div className="min-h-0 flex-1 overflow-y-auto p-4 lg:p-6">{view === "listings" ? <ListingsPanel onEdit={onEdit} /> : <MessagesPanel />}</div>
    </div>
  );
}
