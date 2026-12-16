import type { ReactNode } from "react";
import { useClock } from "../../../api/statistics";
import { formatClockTime } from "../../../domain/changelog";
import { formatDuration, untilExpiry } from "../../../domain/time";
import { ScreenSection } from "../../../patterns/ScreenSection";
import { PinButton, type PinProps } from "./TimerTile";

type Props = {
  title: string;
  /** What happens at `expiry`, before its time: "Resets" when absent. */
  label?: string;
  /** When the reset is; absent when the worldstate does not say. */
  expiry: string | undefined;
  /** Names the local weekday too: the weekly reset falls on Sunday west of UTC. */
  showWeekday?: boolean;
  now: number;
  pin: PinProps;
  children: ReactNode;
};

/** What ends at one moment, such as a reset, under a heading with its countdown and local time. */
export function ResetSection({ title, label = "Resets", expiry, showWeekday = false, now, pin, children }: Props) {
  const { clock, locale } = useClock();
  const reset = expiry ? new Date(expiry) : null;
  const weekday = reset && showWeekday ? `${reset.toLocaleDateString(locale, { weekday: "short" })} ` : "";
  return (
    <ScreenSection
      title={title}
      actions={
        expiry &&
        reset && (
          <>
            <span className="text-xs text-muted">
              {label}{" "}
              <time dateTime={expiry}>
                {weekday}
                {formatClockTime(reset.getTime() / 1000, clock, locale)}
              </time>
            </span>
            <span className="text-sm font-semibold whitespace-nowrap tabular-nums">{formatDuration(untilExpiry(expiry, now))}</span>
            <PinButton {...pin} />
          </>
        )
      }
    >
      {children}
    </ScreenSection>
  );
}
