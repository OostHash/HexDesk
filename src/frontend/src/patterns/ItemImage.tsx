import { createContext, useContext, useState } from "react";
import { useIconInk, withInk } from "./iconInk";
import { cn } from "../primitives/cn";

type Props = {
  /** Candidate URLs in order, from imageSources (api/catalog.ts). Empty: fallback only. */
  sources: readonly string[];
  /** Used for the fallback letter. The image itself is decorative (alt=""). */
  name: string;
  size?: "sm" | "md" | "lg" | "xl";
  className?: string;
};

/** False hides item images (the screen's Images setting); the item name stays. */
export const ItemImagesContext = createContext(true);

/** Replaces an icon URL with the one to show, such as the Credits icon the user chose. */
export const IconSwapContext = createContext<(source: string) => string>((source) => source);

const SIZE = { sm: "size-6 text-xs", md: "size-8 text-sm", lg: "size-16 text-xl", xl: "size-28 text-4xl" } as const;

/**
 * Item icon: tries each source in turn and falls back to the item's first
 * letter. Decorative, because the item name is always shown next to it.
 */
export function ItemImage({ sources, name, size = "md", className }: Props) {
  const [index, setIndex] = useState(0);
  const show = useContext(ItemImagesContext);
  const swap = useContext(IconSwapContext);
  const ink = useIconInk();
  if (!show) return null;
  const source = sources[index];
  const src = source === undefined ? undefined : withInk(swap(source), ink);
  if (src === undefined) {
    return (
      <span
        aria-hidden="true"
        className={cn(
          "inline-flex shrink-0 items-center justify-center rounded-md border border-border bg-hover font-semibold text-muted",
          SIZE[size],
          className,
        )}
      >
        {name.charAt(0).toUpperCase() || "?"}
      </span>
    );
  }
  return (
    <img
      key={src}
      src={src}
      alt=""
      loading="lazy"
      onError={() => {
        setIndex(index + 1);
      }}
      className={cn("shrink-0 rounded-md object-contain", SIZE[size], className)}
    />
  );
}
