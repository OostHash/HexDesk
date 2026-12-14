import { CalendarClock } from "lucide-react";
import { formatDuration, untilExpiry } from "../../domain/time";
import { ScreenSection } from "../../patterns/ScreenSection";
import { TileGrid } from "../../patterns/TileGrid";
import { Badge, EmptyState, domainTone } from "../../primitives/display";
import { ExpandableTile } from "./components/TimerTile";
import { WorldstateTimer } from "./components/WorldstateTimer";
import { stateTone } from "./stateTones";
import type { Disclosure, TimersTabProps } from "./tabs.types";

/** Daily & Weekly: everything that follows a reset. */
export function DailyWeeklyTab({ disclosure, ...props }: TimersTabProps & { disclosure: Disclosure }) {
  const { ws, now, pin } = props;
  const countdown = (expiry: string) => formatDuration(untilExpiry(expiry, now));
  const hasTimers = [ws.dailyReset, ws.weeklyReset, ws.kahl, ws.deepArchimedea, ws.sortie, ws.archonHunt, ws.circuit, ws.nightwave?.active].some(
    Boolean,
  );
  if (!hasTimers) return <EmptyState icon={CalendarClock} title="No daily or weekly activities right now." />;

  return (
    <ScreenSection title="Daily & Weekly">
      <TileGrid>
        <WorldstateTimer id="daily-reset" {...props} />
        <WorldstateTimer id="weekly-reset" {...props} />
        <WorldstateTimer id="kahl" {...props} />
        <WorldstateTimer id="deep-archimedea" {...props} />
        <WorldstateTimer id="nightwave" {...props} />
        {ws.sortie && (
          <ExpandableTile
            name="Sortie"
            state={ws.sortie.faction}
            tone={stateTone(ws.sortie.faction)}
            countdown={countdown(ws.sortie.expiry)}
            pin={pin("sortie")}
            collapsedDetail={ws.sortie.boss}
            {...disclosure("sortie")}
          >
            <ul aria-label="Sortie missions" className="flex flex-col">
              {ws.sortie.variants.map((v) => (
                <li key={v.node} className="flex items-center gap-2 border-b border-border/60 py-1 text-sm last:border-b-0">
                  <span>{v.missionType}</span>
                  {v.modifier && (
                    <Badge tone="domain" style={domainTone("ducat")}>
                      {v.modifier}
                    </Badge>
                  )}
                  <span className="ms-auto truncate text-muted">{v.node}</span>
                </li>
              ))}
            </ul>
          </ExpandableTile>
        )}
        {ws.archonHunt && (
          <ExpandableTile
            name="Archon Hunt"
            state={ws.archonHunt.boss}
            tone={stateTone(ws.archonHunt.boss)}
            countdown={countdown(ws.archonHunt.expiry)}
            pin={pin("archon-hunt")}
            {...disclosure("archon")}
          >
            <ul aria-label="Archon Hunt missions" className="flex flex-col">
              {ws.archonHunt.missions.map((m) => (
                <li key={m.node} className="flex items-center gap-2 border-b border-border/60 py-1 text-sm last:border-b-0">
                  <span>{m.type}</span>
                  <span className="ms-auto truncate text-muted">{m.node}</span>
                </li>
              ))}
            </ul>
          </ExpandableTile>
        )}
        {ws.circuit && (
          <ExpandableTile
            name="The Circuit"
            state="Duviri"
            tone={stateTone("Duviri", "circuit")}
            countdown={countdown(ws.circuit.expiry)}
            pin={pin("circuit")}
            {...disclosure("circuit")}
          >
            <dl className="grid grid-cols-[auto_1fr] gap-x-3 gap-y-1 text-sm">
              <dt className="text-muted">Normal</dt>
              <dd>{ws.circuit.normalFrames.join(" · ")}</dd>
              <dt className="text-muted">Steel Path</dt>
              <dd>{ws.circuit.hardWeapons.join(" · ")}</dd>
            </dl>
          </ExpandableTile>
        )}
      </TileGrid>
    </ScreenSection>
  );
}
