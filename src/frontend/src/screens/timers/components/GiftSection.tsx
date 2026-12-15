import { useGiftAlerts } from "../../../api/worldstate";
import { formatDuration, sharesExpiry, untilExpiry } from "../../../domain/time";
import type { WsAlert } from "../../../domain/worldstate.types";
import { ScreenSection } from "../../../patterns/ScreenSection";
import { TileGrid } from "../../../patterns/TileGrid";
import { AlertTile } from "./AlertTile";
import { RewardName } from "./RewardList";

/** The alerts of Gift From The Lotus under one heading, with the warframe or other item they are all for. */
export function GiftSection({ alerts, now }: { alerts: readonly WsAlert[]; now: number }) {
  const { item, rewards } = useGiftAlerts();
  const first = alerts[0];
  if (!first) return null;
  // Two sets can run at once; each alert then shows its own time.
  const shared = alerts.every((alert) => sharesExpiry(alert.expiry, first.expiry)) ? first.expiry : undefined;
  const countdown = (expiry: string) => formatDuration(untilExpiry(expiry, now));
  return (
    <ScreenSection
      title="Gift From The Lotus"
      actions={
        <>
          {item && (
            <span className="flex items-center gap-2 text-sm">
              <RewardName reward={item} />
            </span>
          )}
          {shared && <span className="text-sm font-semibold whitespace-nowrap tabular-nums">{countdown(shared)}</span>}
        </>
      }
    >
      <TileGrid>
        {alerts.map((alert) => (
          <AlertTile key={alert.id} alert={alert} countdown={shared ? undefined : countdown(alert.expiry)} rewards={rewards[alert.id]} />
        ))}
      </TileGrid>
    </ScreenSection>
  );
}
