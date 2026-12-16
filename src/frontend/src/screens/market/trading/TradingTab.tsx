import { useQueryClient } from "@tanstack/react-query";
import { Timer } from "lucide-react";
import { useEffect, useState } from "react";
import { markRead, useLogout, useSession, useSetKeepStatus, useSetStatus, useUnread } from "../../../api/trading";
import { wfmStatus, wfmStatusBlocked } from "../../../domain/status";
import { KEEP_STATUS_CHOICES, STATUS_LABEL, statusUntil, type SettableStatus } from "../../../domain/trading";
import { Button } from "../../../primitives/actions";
import { Alert, Icon, Spinner } from "../../../primitives/display";
import { RadioGroup, Select } from "../../../primitives/forms";
import type { MarketTarget } from "../shared";
import { ListingsPanel } from "./ListingsPanel";
import { LoginPanel } from "./LoginPanel";
import { MessagesPanel } from "./MessagesPanel";
import { useClock } from "../../../api/statistics";

type View = "listings" | "messages";

/** warframe.market on Trading: login, status, listings and trade whispers. */
export function TradingTab({ onEdit }: { onEdit: (target: MarketTarget) => void }) {
  const queryClient = useQueryClient();
  const session = useSession();
  const setStatus = useSetStatus();
  const setKeep = useSetKeepStatus();
  const logout = useLogout();
  const unread = useUnread();
  const { clock, locale } = useClock();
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
  const connected = user.connection === "connected";
  const blocked = wfmStatusBlocked(user.connection);
  // A closed connection gets its own notice below the toolbar, with a new login.
  const waiting = user.connection === "closed" ? null : blocked;
  const invisible = user.status === "invisible";
  const until = connected ? statusUntil(user.untilMs, clock, locale) : null;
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
        {/* Compact on purpose: the account and Log out live in the WFM chip and Settings → Market. */}
        <div className="ms-auto flex flex-wrap items-center gap-2">
          {waiting && (
            <span role="status" title={waiting} className="text-xs text-warning">
              {wfmStatus(user).detail}
            </span>
          )}
          <RadioGroup
            legend="Status on warframe.market"
            hideLegend
            appearance="segmented"
            value={user.status === "offline" ? ("" as SettableStatus) : user.status}
            onValueChange={(status) => {
              setStatus.mutate(status);
            }}
            options={(["online", "ingame", "invisible"] as const).map((s) => ({
              value: s,
              label: STATUS_LABEL[s],
              disabled: blocked !== null || setStatus.isPending,
            }))}
          />
          <label className="flex items-center gap-1 text-muted" title={invisible ? "Invisible has no duration." : "Keep status for"}>
            <Icon icon={Timer} size="sm" />
            <span className="sr-only">Keep status for</span>
            <Select
              size="sm"
              value={user.keepMinutes == null ? "connected" : String(user.keepMinutes)}
              disabled={invisible}
              onChange={(e) => {
                setKeep.mutate(e.target.value === "connected" ? null : Number(e.target.value));
              }}
              className="w-36"
            >
              {KEEP_STATUS_CHOICES.map((c) => (
                <option key={c.label} value={c.minutes == null ? "connected" : String(c.minutes)}>
                  {c.label}
                </option>
              ))}
            </Select>
          </label>
          {until && <span className="text-xs text-muted">until {until}</span>}
        </div>
      </div>
      {user.connection === "closed" && (
        <Alert
          tone="warning"
          className="m-3 shrink-0"
          action={
            <Button size="sm" onClick={logout}>
              Log in again
            </Button>
          }
        >
          {wfmStatusBlocked("closed")}
        </Alert>
      )}
      {statusError && (
        <Alert tone="danger" title="Could not change your status." className="m-3 shrink-0">
          {statusError.message || String(statusError)}
        </Alert>
      )}
      <div className="min-h-0 flex-1 overflow-y-auto p-4 lg:p-6">{view === "listings" ? <ListingsPanel onEdit={onEdit} /> : <MessagesPanel />}</div>
    </div>
  );
}
