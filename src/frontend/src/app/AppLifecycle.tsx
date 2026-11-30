import { useQueryClient } from "@tanstack/react-query";
import { useCallback, useEffect, useRef, useState } from "react";
import {
  appKeys,
  checkForUpdate,
  hideMainWindow,
  onCloseRequested,
  quitApp,
  onWindowMovedOrResized,
  readWindowGeometry,
  refreshCatalogue,
  setBlobStatus,
  setScanner,
} from "../api/app";
import { isTauri } from "../api/env";
import { onEvent } from "../api/events";
import { invoke } from "../api/invoke";
import { settingsKeys, useSaveSettings, useSettings, type SettingsFile } from "../api/settings";
import { goInvisible, useSession } from "../api/trading";
import { autoInvisibleMinutes, closeActionFrom } from "../domain/settings";
import { toast } from "../primitives/overlay";
import { openScreen } from "../state/navigation";
import { CloseDialog } from "./CloseDialog";

/** How long "done" from the blob capture stays visible. */
export const BLOB_DONE_MS = 4000;
/** Closing waits at most this long for warframe.market. */
export const CLOSE_INVISIBLE_TIMEOUT_MS = 8000;
const GEOMETRY_DEBOUNCE_MS = 400;

const withTimeout = (work: Promise<unknown>, ms: number) => Promise.race([work, new Promise<void>((resolve) => window.setTimeout(resolve, ms))]);

/**
 * The app core of the main window: memory scanner,
 * catalogue at start, updater, blob status, warframe.market auto-invisible,
 * closing, the tray menu and window geometry. Renders only the close dialog;
 * the header and Settings show and drive the state it keeps in the query
 * cache.
 */
export function AppLifecycle() {
  const queryClient = useQueryClient();
  const { data: settings, isSuccess: settingsLoaded } = useSettings();
  const { data: session } = useSession();
  const loggedIn = session != null;

  // ── Memory scanner follows the setting ────────────────────────────────────
  const scannerEnabled = settings?.memoryScannerEnabled === true;
  const appliedScanner = useRef<boolean | null>(null);
  useEffect(() => {
    if (!settingsLoaded || appliedScanner.current === scannerEnabled) return;
    appliedScanner.current = scannerEnabled;
    setScanner(queryClient, scannerEnabled).catch((error: unknown) => {
      appliedScanner.current = null;
      console.error("memory scanner: switching failed", error);
    });
  }, [queryClient, scannerEnabled, settingsLoaded]);

  // ── Once at start ─────────────────────────────────────────────────────────
  const started = useRef(false);
  useEffect(() => {
    if (started.current) return;
    started.current = true;
    // A failure keeps the cached catalogue; Settings offers a manual refresh.
    refreshCatalogue(queryClient, false).catch(() => undefined);
    // Fills the backend top-items cache so Statistics opens at once.
    invoke("get_wfm_top_items").catch(() => undefined);
    // A dev build must never download a release over itself.
    if (!import.meta.env.DEV) void checkForUpdate(queryClient);
  }, [queryClient]);

  // ── Blob capture status ───────────────────────────────────────────────────
  useEffect(() => {
    if (!isTauri()) return;
    let disposed = false;
    let unlisten: (() => void) | undefined;
    let clear: number | undefined;
    void onEvent("blob-status", (status) => {
      window.clearTimeout(clear);
      if (status.stage === "scanning") setBlobStatus(queryClient, status);
      else if (status.stage === "done") {
        setBlobStatus(queryClient, status);
        clear = window.setTimeout(() => {
          setBlobStatus(queryClient, null);
        }, BLOB_DONE_MS);
      }
    }).then((fn) => {
      if (disposed) fn();
      else unlisten = fn;
    });
    return () => {
      disposed = true;
      window.clearTimeout(clear);
      unlisten?.();
    };
  }, [queryClient]);

  // ── warframe.market: invisible after N minutes ────────────────────────────
  const autoInvisible = settings?.wfmAutoInvisible === true;
  const autoInvisibleMins = autoInvisibleMinutes(settings?.wfmAutoInvisibleMins);
  useEffect(() => {
    if (!autoInvisible || !loggedIn) return;
    const id = window.setTimeout(() => {
      void goInvisible(queryClient);
    }, autoInvisibleMins * 60_000);
    return () => {
      window.clearTimeout(id);
    };
  }, [autoInvisible, autoInvisibleMins, loggedIn, queryClient]);

  // ── Closing: by "On close", and Quit from the tray ────────────────────────
  const [asking, setAsking] = useState(false);
  const { mutateAsync: saveSettings } = useSaveSettings();
  // Settings are read at the moment of quitting, so the latest choice counts.
  const quit = useCallback(
    () =>
      quitApp(async () => {
        const current = queryClient.getQueryData<SettingsFile>(settingsKeys.all);
        if (current?.wfmInvisibleOnClose === true) await withTimeout(goInvisible(queryClient), CLOSE_INVISIBLE_TIMEOUT_MS);
      }),
    [queryClient],
  );
  useEffect(() => {
    if (!isTauri()) return;
    let disposed = false;
    const unlisteners: Array<() => void> = [];
    const keep = (fn: () => void) => {
      if (disposed) fn();
      else unlisteners.push(fn);
    };
    void onCloseRequested(async () => {
      const action = closeActionFrom(queryClient.getQueryData<SettingsFile>(settingsKeys.all)?.closeAction);
      if (action === "quit") await quit();
      else if (action === "tray") await hideMainWindow();
      else setAsking(true);
    }).then(keep);
    void onEvent("tray-quit", () => {
      void quit();
    }).then(keep);
    void onEvent("tray-check-update", () => {
      openScreen("settings");
      invoke("check_for_update")
        .then((version) => {
          queryClient.setQueryData(appKeys.update, version);
          toast(version ? { title: `Version ${version} is available.`, tone: "success" } : { title: "HexDesk is up to date.", tone: "success" });
        })
        .catch((error: unknown) => {
          toast({ title: "Update check failed", description: String(error), tone: "danger" });
        });
    }).then(keep);
    return () => {
      disposed = true;
      for (const fn of unlisteners) fn();
    };
  }, [queryClient, quit]);

  // ── Window position and size ──────────────────────────────────────────────
  // Saved straight to the file: the window moving is not a settings change
  // the UI needs to see.
  useEffect(() => {
    if (!isTauri()) return;
    let disposed = false;
    let unlisten: (() => void) | undefined;
    let pending: number | undefined;
    void onWindowMovedOrResized(() => {
      window.clearTimeout(pending);
      pending = window.setTimeout(() => {
        readWindowGeometry()
          .then((geometry) => invoke("save_settings", { json: JSON.stringify(geometry) }))
          .catch(() => undefined);
      }, GEOMETRY_DEBOUNCE_MS);
    }).then((fn) => {
      if (disposed) fn();
      else unlisten = fn;
    });
    return () => {
      disposed = true;
      window.clearTimeout(pending);
      unlisten?.();
    };
  }, []);

  return (
    <CloseDialog
      open={asking}
      onCancel={() => {
        setAsking(false);
      }}
      onChoose={(action, remember) => {
        setAsking(false);
        // Saved before quitting, or the process could end before the write.
        const saved = remember ? saveSettings({ closeAction: action }).catch(() => undefined) : Promise.resolve();
        void saved.then(() => (action === "quit" ? quit() : hideMainWindow()));
      }}
    />
  );
}
