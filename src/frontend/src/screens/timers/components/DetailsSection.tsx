import { useId, type ReactNode } from "react";

type Props = {
  title: string;
  /** Gets the id of the title, to name a list after it. */
  children: (titleId: string) => ReactNode;
};

/** A titled part of a details screen whose content brings its own cards. The part is a labelled region. */
export function DetailsSection({ title, children }: Props) {
  const id = useId();
  return (
    <section aria-labelledby={id} className="flex flex-col gap-2">
      <h3 id={id} className="text-sm font-semibold">
        {title}
      </h3>
      {children(id)}
    </section>
  );
}
