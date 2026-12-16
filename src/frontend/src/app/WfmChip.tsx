import { LogOut } from "lucide-react";
import { useState } from "react";
import { useLogout, useSession, useSetKeepStatus, useSetStatus, type Session } from "../api/trading";
import { wfmStatus, wfmStatusBlocked } from "../domain/status";
import { KEEP_STATUS_CHOICES, STATUS_LABEL, statusUntil, type SettableStatus, type WfmConnection } from "../domain/trading";
import { StatusChip, type StatusState } from "../patterns/StatusChip";
import { Button } from "../primitives/actions";
import { Alert } from "../primitives/display";
import { RadioGroup, Select } from "../primitives/forms";
import { Popover } from "../primitives/overlay";
import { useClock } from "../api/statistics";

type Props = {
  /** Opens Market, which opens on Trading. */
  onOpenTrading: () => void;
};

const CONNECTION_STATUS: Record<WfmConnection, { state: StatusState; detail: string; hint: string }> = {
  connected: { state: "online", detail: "Open", hint: "Connected to warframe.market" },
  idle: { state: "offline", detail: "Idle", hint: "The connection opens when you change your status" },
  connecting: { state: "warn", detail: "Connecting…", hint: "Waiting for warframe.market to report your status" },
  reconnecting: { state: "warn", detail: "Reconnecting…", hint: "Reconnecting to warframe.market" },
  closed: { state: "offline", detail: "Closed", hint: "Log in again to reconnect" },
};

/**
 * The warframe.market status in the header. Logged out it opens Trading to log in; logged in it opens a panel to
 * change the status, how long it lasts and the account.
 */
export function WfmChip({ onOpenTrading }: Props) {
  const { data: session } = useSession();
  const [open, setOpen] = useState(false);
  const status = wfmStatus(session ?? null);
  if (!session) {
    return <StatusChip label="WFM" state={status.state} detail={status.detail} hint={status.hint} onClick={onOpenTrading} />;
  }
  const leave = () => {
    setOpen(false);
    onOpenTrading();
  };
  return (
    <Popover
      label="warframe.market status"
      placement="bottom-end"
      className="w-80"
      open={open}
      onOpenChange={setOpen}
      trigger={(props) => (
        <StatusChip label="WFM" state={status.state} detail={status.detail} hint={`${status.hint} — click to change it`} {...props} />
      )}
    >
      <StatusPanel session={session} onOpenTrading={leave} />
    </Popover>
  );
}

function StatusPanel({ session, onOpenTrading }: { session: NonNullable<Session> } & Props) {
  const setStatus = useSetStatus();
  const setKeep = useSetKeepStatus();
  const logout = useLogout();
  const { clock, locale } = useClock();
  const blocked = wfmStatusBlocked(session.connection);
  const invisible = session.status === "invisible";
  const error = setStatus.error ?? setKeep.error;
  const until = session.connection === "connected" ? statusUntil(session.untilMs, clock, locale) : null;

  return (
    <div className="flex flex-col gap-3">
      <div role="status">
        <StatusChip label="Connection" {...CONNECTION_STATUS[session.connection]} />
      </div>
      {session.connection === "closed" && (
        <Alert
          tone="warning"
          action={
            <Button
              size="sm"
              onClick={() => {
                logout();
                onOpenTrading();
              }}
            >
              Log in again
            </Button>
          }
        >
          {blocked}
        </Alert>
      )}
      <RadioGroup
        legend="Status on warframe.market"
        hideLegend
        appearance="segmented"
        value={session.status === "offline" ? ("" as SettableStatus) : session.status}
        onValueChange={(status) => {
          setStatus.mutate(status);
        }}
        options={(["online", "ingame", "invisible"] as const).map((s) => ({
          value: s,
          label: STATUS_LABEL[s],
          disabled: blocked !== null || setStatus.isPending,
        }))}
      />
      {until && <p className="text-xs text-muted">Until {until}</p>}
      <label className="flex items-center justify-between gap-2 text-xs text-muted">
        Keep status for
        <Select
          size="sm"
          value={session.keepMinutes == null ? "connected" : String(session.keepMinutes)}
          disabled={invisible}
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
      {error && (
        <Alert tone="danger" title="Could not change your status.">
          {error.message || String(error)}
        </Alert>
      )}
      <div className="flex items-center justify-between gap-2 border-t border-border pt-3">
        <span className="min-w-0 truncate text-xs text-muted">
          Logged in as <span className="font-semibold text-text">{session.user}</span>
        </span>
        <Button size="sm" variant="ghost" leadingIcon={LogOut} onClick={logout}>
          Log out
        </Button>
      </div>
      <Button size="sm" variant="secondary" onClick={onOpenTrading}>
        Open Trading
      </Button>
    </div>
  );
}
