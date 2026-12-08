import { Star } from "lucide-react";
import { IconButton } from "../primitives/actions";
import { cn } from "../primitives/cn";

/** Toggles an item's place in the Foundry tracker. */
export function TrackButton({ name, tracked, onToggle }: { name: string; tracked: boolean; onToggle: () => void }) {
  return (
    <IconButton
      icon={Star}
      size="sm"
      pressed={tracked}
      label={tracked ? `Stop tracking ${name}` : `Track ${name}`}
      className={cn(tracked && "text-warning [&_svg]:fill-current")}
      onClick={onToggle}
    />
  );
}
