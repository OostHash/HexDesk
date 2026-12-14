import { CalendarDays, ExternalLink } from "lucide-react";
import { useQuantities } from "../../api/inventory";
import { openExternal } from "../../api/links";
import { formatDuration, untilExpiry } from "../../domain/time";
import { ScreenSection } from "../../patterns/ScreenSection";
import { TileGrid } from "../../patterns/TileGrid";
import { Button } from "../../primitives/actions";
import { Badge, Card, EmptyState, domainTone } from "../../primitives/display";
import { Manifest } from "./components/Manifest";
import { ExpandableTile, TimerTile } from "./components/TimerTile";
import { stateTone } from "./stateTones";
import type { Disclosure, TimersTabProps } from "./tabs.types";

/** Events: traders, deals, events, news, alerts and invasions. */
export function EventsTab({ ws, now, pin, disclosure }: TimersTabProps & { disclosure: Disclosure }) {
  const { data: quantities = {} } = useQuantities();
  const countdown = (expiry: string) => formatDuration(untilExpiry(expiry, now));
  const trader = ws.voidTrader;
  const hasEvents = [trader, ws.darvo, ws.primeResurgence?.active, ws.events?.length].some(Boolean);
  if (!hasEvents && !ws.news?.length && !ws.alerts?.length && !ws.invasions?.length) {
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
            {ws.events?.map((event) => (
              <TimerTile key={event.label} name={event.label} state="Event" tone={stateTone("Event")} countdown={countdown(event.expiry)} />
            ))}
            {ws.darvo && (
              <TimerTile
                name={`Darvo: ${ws.darvo.item}`}
                state={`-${String(ws.darvo.discount)}%`}
                tone={{ tone: "accent" }}
                countdown={countdown(ws.darvo.expiry)}
                detail={`${String(ws.darvo.salePrice)} platinum`}
              />
            )}
          </TileGrid>
        </ScreenSection>
      )}

      {ws.news && ws.news.length > 0 && (
        <ScreenSection title="News & Promotions">
          <TileGrid>
            {ws.news.map((item) => (
              <li key={`${item.link}-${String(item.date)}`}>
                <Card padding="sm" className="h-full">
                  <p className="line-clamp-2 text-sm font-semibold">{item.message}</p>
                  <div className="mt-auto flex items-center gap-2">
                    <time dateTime={new Date(item.date).toISOString()} className="text-xs text-muted">
                      {new Date(item.date).toLocaleDateString("en-US", { month: "short", day: "numeric" })}
                    </time>
                    {item.primeAccess && (
                      <Badge tone="domain" style={domainTone("news-prime")}>
                        Prime
                      </Badge>
                    )}
                    {item.stream && (
                      <Badge tone="domain" style={domainTone("news-stream")}>
                        Stream
                      </Badge>
                    )}
                    {item.update && (
                      <Badge tone="domain" style={domainTone("news-update")}>
                        Update
                      </Badge>
                    )}
                    <Button size="sm" variant="ghost" trailingIcon={ExternalLink} className="ms-auto" onClick={() => void openExternal(item.link)}>
                      Open
                    </Button>
                  </div>
                </Card>
              </li>
            ))}
          </TileGrid>
        </ScreenSection>
      )}

      {ws.alerts && ws.alerts.length > 0 && (
        <ScreenSection title={`Alerts (${String(ws.alerts.length)})`}>
          <TileGrid>
            {ws.alerts.map((alert) => (
              <li key={alert.id}>
                <Card padding="sm" className="h-full">
                  <div className="flex items-center gap-2">
                    <span className="min-w-0 flex-1 truncate text-sm font-semibold">{alert.missionType}</span>
                    <span className="shrink-0 text-sm font-semibold whitespace-nowrap tabular-nums">{countdown(alert.expiry)}</span>
                  </div>
                  <div className="flex items-center gap-2">
                    <Badge>{alert.faction}</Badge>
                    {alert.rewardItem && <span className="min-w-0 truncate text-xs">{alert.rewardItem}</span>}
                  </div>
                </Card>
              </li>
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
                    <dd className="truncate text-end text-muted">{inv.attReward || "—"}</dd>
                    <dt>{inv.defender}</dt>
                    <dd className="truncate text-end text-muted">{inv.defReward || "—"}</dd>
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
