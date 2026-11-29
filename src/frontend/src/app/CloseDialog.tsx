import { useState } from "react";
import { Button } from "../primitives/actions";
import { Checkbox } from "../primitives/forms";
import { Modal } from "../primitives/overlay";

type Props = {
  open: boolean;
  onCancel: () => void;
  /** The chosen action, and whether to use it from now on without asking. */
  onChoose: (action: "tray" | "quit", remember: boolean) => void;
};

/** Asks what closing the main window does, for "On close" set to Ask. */
export function CloseDialog({ open, onCancel, onChoose }: Props) {
  const [remember, setRemember] = useState(false);
  return (
    <Modal
      open={open}
      onClose={onCancel}
      title="Close HexDesk?"
      description="In the tray, HexDesk keeps running: overlays, the trade watcher, timers and notifications carry on."
      size="sm"
      hideCloseButton
      footer={
        // autoFocus inside a <dialog> is the native way to choose initial focus
        // (HTML dialog focusing steps); jsx-a11y flags every autoFocus.
        /* eslint-disable jsx-a11y/no-autofocus */
        <>
          <Button variant="ghost" onClick={onCancel}>
            Cancel
          </Button>
          <Button
            onClick={() => {
              onChoose("quit", remember);
            }}
          >
            Quit
          </Button>
          <Button
            variant="primary"
            autoFocus
            onClick={() => {
              onChoose("tray", remember);
            }}
          >
            Minimize to tray
          </Button>
        </>
        /* eslint-enable jsx-a11y/no-autofocus */
      }
    >
      <Checkbox checked={remember} onCheckedChange={setRemember}>
        Remember my choice
      </Checkbox>
    </Modal>
  );
}
