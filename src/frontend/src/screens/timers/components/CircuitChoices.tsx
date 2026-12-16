import type { WsCircuit } from "../../../domain/worldstate.types";

/** What The Circuit offers this week: warframes, and weapons on the Steel Path. */
export function CircuitChoices({ circuit }: { circuit: WsCircuit }) {
  return (
    <dl className="grid grid-cols-[auto_1fr] gap-x-3 gap-y-1 text-sm">
      <dt className="text-muted">Normal</dt>
      <dd>{circuit.normalFrames.join(" · ")}</dd>
      <dt className="text-muted">Steel Path</dt>
      <dd>{circuit.hardWeapons.join(" · ")}</dd>
    </dl>
  );
}
