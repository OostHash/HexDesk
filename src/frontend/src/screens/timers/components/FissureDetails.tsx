import { ArrowLeft, BellOff, BellRing } from "lucide-react";
import type { Ref } from "react";
import {
  describeWatch,
  sameWatch,
  watchFor,
  WATCH_VARIANTS,
  type BoardFissure,
  type FissureRelics,
  type FissureWatch,
} from "../../../domain/fissures";
import { formatDuration, untilExpiry } from "../../../domain/time";
import { ScreenSection } from "../../../patterns/ScreenSection";
import { Button } from "../../../primitives/actions";
import { Alert, Card } from "../../../primitives/display";
import { BestRelics } from "./BestRelics";
import { Facts } from "./Facts";

type Props = {
  fissure: BoardFissure;
  now: number;
  backRef: Ref<HTMLButtonElement>;
  onBack: () => void;
  /** The player's relics for this tier; absent without inventory data. */
  relics: FissureRelics | undefined;
  watches: readonly FissureWatch[];
  /** Whether a watch matches this fissure, its own or a wider one. */
  watched: boolean;
  onAddWatch: (watch: Omit<FissureWatch, "id">) => void;
  onRemoveWatch: (id: string) => void;
  notificationsEnabled: boolean;
  onEnableNotifications: () => void;
};

/** Details of one fissure, in place of the board: a watch for the next one like it and the best relics for it. */
export function FissureDetails(props: Props) {
  const { fissure, now, backRef, onBack, relics, watches, watched, onAddWatch, onRemoveWatch, notificationsEnabled, onEnableNotifications } = props;
  const watch = watchFor(fissure);
  const saved = sameWatch(watches, watch);

  return (
    <ScreenSection
      title={`${fissure.tier} ${fissure.missionType}`}
      actions={
        <Button ref={backRef} size="sm" variant="ghost" leadingIcon={ArrowLeft} onClick={onBack}>
          All fissures
        </Button>
      }
    >
      <div className="flex flex-col gap-4">
        <Card padding="md" className="max-w-xl">
          <Facts
            facts={[
              ["Mission", fissure.missionType],
              ["Location", fissure.node],
              ["Faction", fissure.enemy],
              ["Mode", WATCH_VARIANTS.find((v) => v.value === fissure.variant)?.label ?? null],
              ["Time left", formatDuration(untilExpiry(fissure.expiry, now))],
            ]}
          />
          <div className="flex flex-wrap items-center gap-3 border-t border-border pt-3">
            {saved ? (
              <Button
                size="sm"
                leadingIcon={BellOff}
                onClick={() => {
                  onRemoveWatch(saved.id);
                }}
              >
                Stop watching
              </Button>
            ) : (
              <Button
                size="sm"
                variant="primary"
                leadingIcon={BellRing}
                onClick={() => {
                  onAddWatch(watch);
                }}
              >
                Notify me next time
              </Button>
            )}
            <span className="text-xs text-muted">
              {saved ? "Watching" : "Watches"} {describeWatch(watch)}
              {!saved && watched && ". Another watch already matches this fissure."}
            </span>
          </div>
          {saved && !notificationsEnabled && (
            <Alert
              tone="info"
              title="Notifications are off"
              action={
                <Button size="sm" onClick={onEnableNotifications}>
                  Turn on
                </Button>
              }
            >
              This watch only marks fissures on the board.
            </Alert>
          )}
        </Card>
        {relics && <BestRelics relics={relics} />}
      </div>
    </ScreenSection>
  );
}
