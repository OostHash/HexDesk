/** Inputs without text to cut, copy or paste. */
const NO_TEXT = ["button", "checkbox", "color", "file", "image", "radio", "range", "reset", "submit"];

const TEXT_FIELD = `textarea, input${NO_TEXT.map((type) => `:not([type=${type}])`).join("")}`;

const isTextField = (target: EventTarget | null) =>
  target instanceof Element && (target.matches(TEXT_FIELD) || (target instanceof HTMLElement && target.isContentEditable));

/**
 * Keeps the right-click menu of the webview to text fields, where it cuts,
 * copies and pastes. Elsewhere it offers to reload or print the page, which
 * has no place in a desktop app. An element's own right-click action still
 * runs. Development keeps the menu everywhere, for Inspect.
 * Returns a function that undoes it.
 */
export function limitContextMenu(development: boolean = import.meta.env.DEV): () => void {
  if (development) return () => undefined;
  const onContextMenu = (event: MouseEvent) => {
    if (!isTextField(event.target)) event.preventDefault();
  };
  window.addEventListener("contextmenu", onContextMenu);
  return () => {
    window.removeEventListener("contextmenu", onContextMenu);
  };
}
