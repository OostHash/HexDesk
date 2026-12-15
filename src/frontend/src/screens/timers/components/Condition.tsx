import type { WsCondition } from "../../../domain/worldstate.types";
import { Badge } from "../../../primitives/display";

/** A condition or upgrade with what it does, as a list item. `elite` marks one only the elite version has. */
export function Condition({ condition, elite = false }: { condition: WsCondition; elite?: boolean }) {
  return (
    <li className="flex flex-col py-1">
      <span className="flex items-center gap-2 text-sm">
        {condition.name}
        {elite && <Badge tone="accent">Elite</Badge>}
      </span>
      {condition.description && <span className="text-xs text-muted">{condition.description}</span>}
    </li>
  );
}
