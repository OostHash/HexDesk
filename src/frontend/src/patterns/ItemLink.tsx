import { createContext, useContext, type ReactNode } from "react";
import { cn } from "../primitives/cn";

/** Tabs of the item window a link can ask for. */
type LinkTab = "crafting" | "rewards";
/** An item on warframe.market, by its slug. */
type MarketItem = { slug: string; name: string; rank?: number | null };

export type ItemLinks = {
  /** Whether the catalogue knows the item, so there is something to open. */
  knows: (uniqueName: string) => boolean;
  open: (uniqueName: string, tab?: LinkTab) => void;
  openMarket: (item: MarketItem) => void;
};

/** How item names open the item window, set by the window's providers; without it they are plain text. */
export const ItemLinksContext = createContext<ItemLinks | null>(null);

function LinkButton({ className, onClick, children }: { className?: string | undefined; onClick: () => void; children: ReactNode }) {
  return (
    <button
      type="button"
      aria-haspopup="dialog"
      onClick={onClick}
      className={cn("min-w-0 rounded-sm text-start hover:text-accent hover:underline", className)}
    >
      {children}
    </button>
  );
}

type Props = {
  /** The item to open; null or absent when it is not known. */
  uniqueName: string | null | undefined;
  /** The tab to open on; without one the window picks it. */
  tab?: LinkTab;
  className?: string;
  children: ReactNode;
};

/** An item's name that opens its item window, or plain text for an item the catalogue does not know. */
export function ItemLink({ uniqueName, tab, className, children }: Props) {
  const links = useContext(ItemLinksContext);
  if (!links || uniqueName == null || !links.knows(uniqueName)) return <span className={className}>{children}</span>;
  return (
    <LinkButton
      className={className}
      onClick={() => {
        links.open(uniqueName, tab);
      }}
    >
      {children}
    </LinkButton>
  );
}

/** The name of a warframe.market item that opens the item window on its market, or plain text without a slug. */
export function MarketItemLink({
  slug,
  name,
  rank = null,
  className,
}: {
  slug: string | null;
  name: string;
  rank?: number | null;
  className?: string;
}) {
  const links = useContext(ItemLinksContext);
  if (!links || slug === null) return <span className={className}>{name}</span>;
  return (
    <LinkButton
      className={className}
      onClick={() => {
        links.openMarket({ slug, name, rank });
      }}
    >
      {name}
    </LinkButton>
  );
}
