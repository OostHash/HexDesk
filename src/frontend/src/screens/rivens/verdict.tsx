import { verdictShort, type VerdictLevel } from "../../domain/rivens";
import { Badge, type Tone } from "../../primitives/display";

/** The colour of a verdict level. */
export const VERDICT_TONE: Readonly<Record<VerdictLevel, Tone>> = { great: "success", good: "info", mediocre: "warning", bad: "danger" };

/** Verdict as text in a coloured badge (colour never alone). */
export function VerdictBadge({ verdict, level, short = false, score }: { verdict: string; level: VerdictLevel; short?: boolean; score?: number }) {
  return (
    <Badge tone={VERDICT_TONE[level]} size="md">
      {short ? verdictShort(verdict) : verdict}
      {score !== undefined && ` · ${String(Math.round(score * 100))}%`}
    </Badge>
  );
}
