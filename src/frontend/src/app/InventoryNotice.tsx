import { useState } from "react";
import { useInventorySource } from "../api/inventorySource";
import { INVENTORY_NOTICE, type InventoryNoticeKind } from "../domain/status";
import { Button } from "../primitives/actions";
import { Alert } from "../primitives/display";

/**
 * Says above a screen that shows the inventory why it is empty or no longer
 * changes, and what to do about it. Closing it hides it until the reason
 * changes or HexDesk starts again.
 */
export function InventoryNotice({ onOpenSettings }: { onOpenSettings: () => void }) {
  const kind = useInventorySource();
  const [dismissed, setDismissed] = useState<InventoryNoticeKind | null>(null);
  if (kind === null || kind === dismissed) return null;
  const { title, text, scannerOff } = INVENTORY_NOTICE[kind];
  return (
    <div className="shrink-0 border-b border-border px-4 py-3">
      <Alert
        tone={scannerOff ? "warning" : "info"}
        title={title}
        onDismiss={() => {
          setDismissed(kind);
        }}
        action={
          scannerOff && (
            <Button size="sm" onClick={onOpenSettings}>
              Open scanner settings
            </Button>
          )
        }
      >
        {text}
      </Alert>
    </div>
  );
}
