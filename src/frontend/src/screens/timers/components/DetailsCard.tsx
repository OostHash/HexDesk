import { useId, type ReactNode } from "react";
import { cn } from "../../../primitives/cn";
import { Card } from "../../../primitives/display";

type Props = {
  title: string;
  className?: string;
  /** Gets the id of the title, to name a list after it. */
  children: (titleId: string) => ReactNode;
};

/** A titled card of a details screen. The card is a labelled region. */
export function DetailsCard({ title, className, children }: Props) {
  const id = useId();
  return (
    <section aria-labelledby={id} className={cn(className)}>
      <Card padding="md">
        <h3 id={id} className="text-sm font-semibold">
          {title}
        </h3>
        {children(id)}
      </Card>
    </section>
  );
}
