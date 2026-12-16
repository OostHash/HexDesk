import { X } from "lucide-react";
import { useEffect, useId, useRef, type ReactNode } from "react";
import { IconButton } from "../actions/IconButton";
import { useBackStep } from "../behavior/backSteps";
import { cn } from "../cn";
import { strings } from "../strings";

const SIZE = { sm: "max-w-sm", md: "max-w-lg", lg: "max-w-2xl", xl: "max-w-4xl" } as const;

type Props = {
  open: boolean;
  /** Called on Escape, the close button, or a backdrop click. The parent sets open=false. */
  onClose: () => void;
  title: ReactNode;
  description?: ReactNode;
  footer?: ReactNode;
  size?: keyof typeof SIZE;
  /**
   * "center" (default) centres the dialog. "top" keeps its top edge in place,
   * so a dialog whose content changes height (tabs) grows and shrinks at the
   * bottom instead of jumping.
   */
  placement?: "center" | "top";
  closeOnBackdrop?: boolean;
  closeOnEscape?: boolean;
  /** The parent keeps the dialog in the history of the window, so going back and forward is not up to the dialog. */
  inHistory?: boolean;
  /** Hide the × in the header (e.g. ConfirmDialog, which has explicit buttons). */
  hideCloseButton?: boolean;
  className?: string;
  children?: ReactNode;
};

/**
 * Modal dialog on the native <dialog> element. The mouse back button and
 * Alt+Left close it like Escape. showModal() gives
 * the top layer, a focus trap, an inert background, Escape handling (only
 * the topmost dialog receives it) and focus restore on close.
 * Initial focus: the first element with `autoFocus`, otherwise the first
 * focusable element.
 */
export function Modal({
  open,
  onClose,
  title,
  description,
  footer,
  size = "md",
  placement = "center",
  closeOnBackdrop = true,
  closeOnEscape = true,
  inHistory = false,
  hideCloseButton = false,
  className,
  children,
}: Props) {
  const ref = useRef<HTMLDialogElement>(null);
  // Whether the current press started on the backdrop (see onClick).
  const pressOnBackdrop = useRef(false);
  const titleId = useId();
  const descriptionId = useId();

  useEffect(() => {
    const dialog = ref.current;
    if (!dialog) return;
    if (open && !dialog.open) dialog.showModal();
    if (!open && dialog.open) dialog.close();
  }, [open]);

  // Going back is Escape with the mouse. A dialog that Escape does not close
  // still takes the step, so nothing behind it goes back.
  useBackStep(open && !inHistory, () => {
    if (closeOnEscape) onClose();
  });

  // Unmounting while open must also release the top layer.
  useEffect(
    () => () => {
      ref.current?.close();
    },
    [],
  );

  // Backdrop click is a mouse convenience; keyboard users close with Escape or
  // the close button, so no key handler is needed on the <dialog> itself.
  /* eslint-disable jsx-a11y/click-events-have-key-events, jsx-a11y/no-noninteractive-element-interactions */
  return (
    <dialog
      ref={ref}
      aria-labelledby={titleId}
      aria-describedby={description ? descriptionId : undefined}
      onCancel={(event) => {
        // React propagates `cancel` from a nested dialog to this one; only
        // the dialog that received Escape may react.
        if (event.target !== event.currentTarget) return;
        // Escape: keep the dialog open until the parent decides (controlled).
        event.preventDefault();
        if (closeOnEscape) onClose();
      }}
      onPointerDown={(event) => {
        pressOnBackdrop.current = event.target === event.currentTarget;
      }}
      onClick={(event) => {
        // A click on the <dialog> itself (not its content) is a backdrop click,
        // but only when the press started there too: a press inside that ends
        // outside (content that shrinks under the pointer, a drag to select
        // text) reaches the <dialog> as the common ancestor and must not close.
        if (closeOnBackdrop && pressOnBackdrop.current && event.target === event.currentTarget) onClose();
      }}
      className={cn(
        "mx-auto max-h-[85dvh] w-full overflow-hidden rounded-lg border border-border bg-surface-raised p-0 text-text shadow-3",
        placement === "top" ? "mt-16 mb-auto" : "my-auto",
        "backdrop:bg-backdrop open:flex open:flex-col",
        SIZE[size],
        className,
      )}
    >
      <header className="flex items-start gap-3 border-b border-border px-4 py-3">
        <div className="flex min-w-0 flex-1 flex-col gap-0.5">
          <h2 id={titleId} className="text-base font-semibold">
            {title}
          </h2>
          {description && (
            <p id={descriptionId} className="text-sm text-muted">
              {description}
            </p>
          )}
        </div>
        {!hideCloseButton && <IconButton icon={X} label={strings.close} size="sm" onClick={onClose} />}
      </header>
      {children !== undefined && <div className="min-h-0 flex-1 overflow-y-auto px-4 py-3">{children}</div>}
      {footer && <footer className="flex items-center justify-end gap-2 border-t border-border px-4 py-3">{footer}</footer>}
    </dialog>
  );
  /* eslint-enable jsx-a11y/click-events-have-key-events, jsx-a11y/no-noninteractive-element-interactions */
}
