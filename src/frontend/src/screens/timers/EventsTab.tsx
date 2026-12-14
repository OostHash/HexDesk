import { CalendarDays } from "lucide-react";
import { Fragment } from "react";
import { useQuantities } from "../../api/inventory";
import { rewardText } from "../../domain/rewards";
import { formatDuration, untilExpiry } from "../../domain/time";
import { ScreenSection } from "../../patterns/ScreenSection";
import { TileGrid } from "../../patterns/TileGrid";
import { Card, EmptyState } from "../../primitives/display";
import { AlertTile } from "./components/AlertTile";
import { Manifest } from "./components/Manifest";
import { ExpandableTile, TimerTile } from "./components/TimerTile";
import { stateTone } from "./stateTones";
import type { Disclosure, TimersTabProps } from "./tabs.types";

/** Labelled details of a tile. A fact without a value is left out. */
function Facts({ facts }: { facts: ReadonlyArray<readonly [label: string, value: string | null]> }) {
  return (
    <dl className="grid grid-cols-[auto_1fr] gap-x-3 gap-y-1 text-sm">
      {facts.map(
        ([label, value]) =>
          value && (
            <Fragment key={label}>
              <dt className="text-muted">{label}</dt>
              <dd>{value}</dd>
            </Fragment>
          ),
      )}
    </dl>
  );
}

/** Events: traders, deals, events, alerts and invasions. */
export function EventsTab({ ws, now, pin, disclosure }: TimersTabProps & { disclosure: Disclosure }) {
  const { data: quantities = {} } = useQuantities();
  const countdown = (expiry: string) => formatDuration(untilExpiry(expiry, now));
  const trader = ws.voidTrader;
  const darvo = ws.darvo;
  const hasEvents = [trader, darvo, ws.primeResurgence?.active, ws.events?.length].some(Boolean);
  if (!hasEvents && !ws.alerts?.length && !ws.invasions?.length) {
    return <EmptyState icon={CalendarDays} title="No events right now." />;
  }

  return (
    <>
      {hasEvents && (
        <ScreenSection title="Events">
          <TileGrid>
            {trader && (
              <ExpandableTile
                name={trader.character}
                state={trader.active ? "Here" : "Away"}
                tone={stateTone(trader.active ? "Here" : "Away")}
                countdown={countdown(trader.active ? trader.expiry : trader.activation)}
                pin={pin("void-trader")}
                expandable={trader.active}
                collapsedDetail={trader.active ? trader.location : "arrives in"}
                {...disclosure("baro")}
              >
                <Manifest label={`${trader.character} inventory`} items={trader.manifest} quantities={quantities} currency="baro" />
              </ExpandableTile>
            )}
            {ws.primeResurgence?.active && (
              <ExpandableTile
                name="Prime Resurgence"
                state="Active"
                tone={stateTone("Active")}
                countdown={countdown(ws.primeResurgence.expiry)}
                pin={pin("prime-resurgence")}
                {...disclosure("resurgence")}
              >
                <Manifest label="Prime Resurgence offers" items={ws.primeResurgence.manifest} quantities={quantities} currency="aya" />
              </ExpandableTile>
            )}
            {ws.events?.map((event) => {
              const tile = { name: event.label, state: "Event", tone: stateTone("Event"), countdown: countdown(event.expiry) };
              if (!event.description && !event.node && event.rewards.length === 0) return <TimerTile key={event.label} {...tile} />;
              return (
                <ExpandableTile
                  key={event.label}
                  {...tile}
                  {...(event.node ? { collapsedDetail: event.node } : {})}
                  {...disclosure(`event:${event.label}`)}
                >
                  {event.description && <p className="pb-2 text-sm">{event.description}</p>}
                  <Facts
                    facts={[
                      ["Location", event.node],
                      ["Rewards", rewardText(event.rewards)],
                    ]}
                  />
                </ExpandableTile>
              );
            })}
            {darvo && (
              <ExpandableTile
                name={`Darvo: ${darvo.item}`}
                state={`-${String(darvo.discount)}%`}
                tone={{ tone: "accent" }}
                countdown={countdown(darvo.expiry)}
                collapsedDetail={`${String(darvo.salePrice)} platinum`}
                {...disclosure("darvo")}
              >
                <Facts
                  facts={[
                    ["Price", `${String(darvo.salePrice)} platinum`],
                    ["Regular price", `${String(darvo.originalPrice)} platinum`],
                    ["Left", `${String(Math.max(0, darvo.amountTotal - darvo.amountSold))} of ${String(darvo.amountTotal)}`],
                  ]}
                />
              </ExpandableTile>
            )}
          </TileGrid>
        </ScreenSection>
      )}

      {ws.alerts && ws.alerts.length > 0 && (
        <ScreenSection title={`Alerts (${String(ws.alerts.length)})`}>
          <TileGrid>
            {ws.alerts.map((alert) => (
              <AlertTile key={alert.id} alert={alert} countdown={countdown(alert.expiry)} />
            ))}
          </TileGrid>
        </ScreenSection>
      )}

      {ws.invasions && ws.invasions.length > 0 && (
        <ScreenSection title={`Invasions (${String(ws.invasions.length)})`}>
          <TileGrid>
            {ws.invasions.map((inv) => (
              <li key={inv.id}>
                <Card padding="sm" className="h-full">
                  <span className="truncate text-sm font-semibold">{inv.node}</span>
                  <progress
                    value={Math.min(100, Math.max(0, inv.pct))}
                    max={100}
                    aria-label={`${inv.attacker} progress`}
                    className="h-1 w-full overflow-hidden rounded-full [&::-webkit-progress-bar]:bg-hover [&::-webkit-progress-value]:bg-accent"
                  />
                  <dl className="grid grid-cols-[auto_1fr] gap-x-2 text-xs">
                    <dt>{inv.attacker}</dt>
                    <dd className="truncate text-end text-muted">{rewardText(inv.attRewards) || "—"}</dd>
                    <dt>{inv.defender}</dt>
                    <dd className="truncate text-end text-muted">{rewardText(inv.defRewards) || "—"}</dd>
                  </dl>
                </Card>
              </li>
            ))}
          </TileGrid>
        </ScreenSection>
      )}
    </>
  );
}
