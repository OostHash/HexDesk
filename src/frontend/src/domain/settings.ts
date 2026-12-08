/** Settings rules that are not owned by one screen. */

/** What closing the main window does. The stored values match `closeAction` in settings.json. */
export type CloseAction = "ask" | "tray" | "quit";
/** Where minimizing the main window puts it. The backend reads the same `minimizeAction` values. */
export type MinimizeAction = "taskbar" | "tray";

/** The stored close action; anything else asks. */
export const closeActionFrom = (v: unknown): CloseAction => (v === "tray" || v === "quit" ? v : "ask");
/** The stored minimize action; anything else is the taskbar. */
export const minimizeActionFrom = (v: unknown): MinimizeAction => (v === "tray" ? "tray" : "taskbar");

/** How much of the OCR models is downloaded, in bytes. */
export type OcrModelProgress = { received: number; total: number };

/** One OCR model as the backend knows it; `bytes` is the size of the pinned model. */
export type OcrModelStatus = { name: string; bytes: number; state: "missing" | "invalid" | "verified" | "candidate" };

/**
 * Whether the ocrs models are allowed, as the backend reads it: an older settings file that chose ocrs as an
 * engine (`ocrEngine`, `ocrEngines`) has them on disk already.
 */
export function ocrModelsFrom(settings: Readonly<Record<string, unknown>>): boolean {
  if (typeof settings.ocrModels === "boolean") return settings.ocrModels;
  const engines = settings.ocrEngines;
  const chosen = engines !== null && typeof engines === "object" ? Object.values(engines as Record<string, unknown>) : [];
  return settings.ocrEngine === "ocrs" || chosen.includes("ocrs");
}
