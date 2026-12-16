import type { WsCondition } from "../../../domain/worldstate.types";
import { Badge } from "../../../primitives/display";

/** A condition or upgrade with what it does, as a list item. `elite` marks one only the elite version has. */
export function Condition({ condition, elite = false }: { condition: WsCondition; elite?: boolean }) {
  return (
    <li className="flex flex-col gap-0.5 py-1">
      <span className="flex items-center gap-2 text-sm font-medium">
        {condition.name}
        {elite && <Badge tone="accent">Elite</Badge>}
      </span>
      {condition.description && <span className="text-xs text-muted">{condition.description}</span>}
    </li>
  );
}

/** A small heading above a group of conditions, such as "Risks". */
export function ConditionLabel({ children }: { children: string }) {
  return <span className="pt-1 text-xs font-semibold tracking-wide text-muted uppercase">{children}</span>;
}
