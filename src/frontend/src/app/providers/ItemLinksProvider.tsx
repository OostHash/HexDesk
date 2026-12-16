import { useEffect, useMemo, type ReactNode } from "react";
import { focusMainWindow } from "../../api/changelogPopout";
import { isTauri } from "../../api/env";
import { emitWith, onEvent } from "../../api/events";
import { useCatalogByUniqueName } from "../../api/relics";
import { ItemLinksContext, type ItemLinks } from "../../patterns/ItemLink";
import { openItemInfo } from "../../state/itemInfo";
import { openItemWindow } from "../../state/itemWindow";

/** Opens the items chosen in a pop-out window in this one, the main window. */
function PopoutRequests() {
  useEffect(() => {
    if (!isTauri()) return;
    let unlisten: (() => void) | undefined;
    let disposed = false;
    void onEvent("open-item", ({ tab, ...item }) => {
      openItemInfo(item, tab);
      void focusMainWindow().catch(() => undefined);
    }).then((fn) => {
      if (disposed) fn();
      else unlisten = fn;
    });
    return () => {
      disposed = true;
      unlisten?.();
    };
  }, []);
  return null;
}

/**
 * Lets item names open the item window. Only the main window has one; with
 * `popout` the main window is asked to open it.
 */
export function ItemLinksProvider({ popout = false, children }: { popout?: boolean; children: ReactNode }) {
  const catalog = useCatalogByUniqueName();
  const links = useMemo(
    (): ItemLinks => ({
      knows: (uniqueName) => catalog.has(uniqueName),
      open: (uniqueName, tab) => {
        const found = catalog.get(uniqueName);
        if (!found) return;
        const item = { uniqueName, name: found.name, category: found.category };
        if (popout) void emitWith("open-item", { ...item, tab: tab ?? null }).catch(() => undefined);
        else openItemInfo(item, tab ?? null);
      },
      openMarket: ({ slug, name, rank }) => {
        openItemWindow({ slug, name, rank: rank ?? null });
      },
    }),
    [catalog, popout],
  );
  return (
    <ItemLinksContext value={links}>
      {!popout && <PopoutRequests />}
      {children}
    </ItemLinksContext>
  );
}
