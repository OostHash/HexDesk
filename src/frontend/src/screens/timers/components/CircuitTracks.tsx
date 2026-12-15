import { useCircuit } from "../../../api/worldstate";
import type { WsCircuit } from "../../../domain/worldstate.types";
import { CircuitChoices } from "./CircuitChoices";
import { CircuitTrackCard } from "./CircuitTrackCard";

/** Both tracks of The Circuit, or the choices of this week while the tracks are not known. */
export function CircuitTracks({ circuit }: { circuit: WsCircuit }) {
  const tracks = useCircuit();
  if (tracks.length === 0) return <CircuitChoices circuit={circuit} />;
  return (
    <div className="grid items-start gap-3 md:grid-cols-2">
      {tracks.map((track) => (
        <CircuitTrackCard key={track.id} track={track} />
      ))}
    </div>
  );
}
