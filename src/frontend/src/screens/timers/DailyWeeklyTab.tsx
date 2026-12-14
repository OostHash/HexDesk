import { CalendarClock } from "lucide-react";
import { formatDuration, sharesExpiry, untilExpiry } from "../../domain/time";
import { TileGrid } from "../../patterns/TileGrid";
import { Badge, EmptyState, domainTone } from "../../primitives/display";
import { NightwaveCard } from "./components/NightwaveCard";
import { ResetSection } from "./components/ResetSection";
import { ExpandableTile } from "./components/TimerTile";
import { WorldstateTimer } from "./components/WorldstateTimer";
import { stateTone } from "./stateTones";
import type { Disclosure, TimersTabProps } from "./tabs.types";

/** Daily & Weekly: what follows the daily reset and what follows the weekly one. */
export function DailyWeeklyTab({ disclosure, ...props }: TimersTabProps & { disclosure: Disclosure }) {
  const { ws, now, pin } = props;
  const countdown = (expiry: string) => formatDuration(untilExpiry(expiry, now));
  const weekly = ws.weeklyReset?.expiry;
  const weeklyCountdown = (expiry: string) => (sharesExpiry(expiry, weekly) ? undefined : countdown(expiry));
  const nightwave = ws.nightwave?.active ? ws.nightwave : undefined;
  const dailyChallenges = nightwave?.challenges.filter((c) => c.kind === "daily") ?? [];
  const weeklyChallenges = nightwave?.challenges.filter((c) => c.kind !== "daily") ?? [];
  const hasToday = [ws.dailyReset, ws.sortie, dailyChallenges.length].some(Boolean);
  const hasWeek = [ws.weeklyReset, ws.archonHunt, ws.circuit, ws.deepArchimedea, ws.kahl, nightwave].some(Boolean);
  if (!hasToday && !hasWeek) return <EmptyState icon={CalendarClock} title="No daily or weekly activities right now." />;

  return (
    <>
      {hasToday && (
        <ResetSection title="Today" expiry={ws.dailyReset?.expiry} now={now} pin={pin("daily-reset")}>
          <TileGrid>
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
            {dailyChallenges.length > 0 && (
              <NightwaveCard label="Daily Nightwave challenges" challenges={dailyChallenges} now={now} sharedExpiry={ws.dailyReset?.expiry} />
            )}
          </TileGrid>
        </ResetSection>
      )}
      {hasWeek && (
        <ResetSection title="This week" expiry={weekly} showWeekday now={now} pin={pin("weekly-reset")}>
          <TileGrid>
            {ws.archonHunt && (
              <ExpandableTile
                name="Archon Hunt"
                state={ws.archonHunt.boss}
                tone={stateTone(ws.archonHunt.boss)}
                countdown={weeklyCountdown(ws.archonHunt.expiry)}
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
                countdown={weeklyCountdown(ws.circuit.expiry)}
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
            {ws.deepArchimedea && (
              <ExpandableTile
                name="Deep Archimedea"
                state="Weekly"
                tone={stateTone("Weekly")}
                countdown={weeklyCountdown(ws.deepArchimedea.expiry)}
                pin={pin("deep-archimedea")}
                {...disclosure("deep-archimedea")}
              >
                <ul aria-label="Deep Archimedea missions" className="flex flex-col">
                  {ws.deepArchimedea.missions.map((m, index) => (
                    <li key={index} className="flex items-center gap-2 border-b border-border/60 py-1 text-sm last:border-b-0">
                      <span>{m.type}</span>
                      <span className="ms-auto truncate text-muted">{m.faction}</span>
                    </li>
                  ))}
                </ul>
              </ExpandableTile>
            )}
            <WorldstateTimer id="kahl" sharedExpiry={weekly} {...props} />
            {nightwave && (
              <NightwaveCard
                label="Weekly Nightwave challenges"
                challenges={weeklyChallenges}
                now={now}
                sharedExpiry={weekly}
                season={{ name: `Season ${String(nightwave.season)}`, expiry: nightwave.expiry, pin: pin("nightwave") }}
              />
            )}
          </TileGrid>
        </ResetSection>
      )}
    </>
  );
}
