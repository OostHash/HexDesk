import { ArrowLeft } from "lucide-react";
import type { Ref } from "react";
import { Button } from "../primitives/actions";

type Props = {
  /** Where it leads, such as "All locations". */
  children: string;
  onBack: () => void;
  ref?: Ref<HTMLButtonElement>;
};

/** Leaves a details view. */
export function BackButton({ children, onBack, ref }: Props) {
  return (
    <Button ref={ref} size="sm" variant="ghost" leadingIcon={ArrowLeft} onClick={onBack}>
      {children}
    </Button>
  );
}
