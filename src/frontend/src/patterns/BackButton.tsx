import { ArrowLeft } from "lucide-react";
import type { Ref } from "react";
import { Button } from "../primitives/actions";
import { useBackStep } from "../primitives/behavior";

type Props = {
  /** Where it leads, such as "All locations". */
  children: string;
  onBack: () => void;
  ref?: Ref<HTMLButtonElement>;
};

/** Leaves a details view. While it is on the screen, the mouse back button and Alt+Left do the same. */
export function BackButton({ children, onBack, ref }: Props) {
  useBackStep(true, onBack);
  return (
    <Button ref={ref} size="sm" variant="ghost" leadingIcon={ArrowLeft} onClick={onBack}>
      {children}
    </Button>
  );
}
