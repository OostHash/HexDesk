import { QueryClientProvider } from "@tanstack/react-query";
import { useEffect, useState, type ReactNode } from "react";
import { ToastRegion } from "../../primitives/overlay";
import { overlayPrefsFrom } from "../../api/overlays";
import { useSettings } from "../../api/settings";
import type { OffsetTarget } from "../../domain/overlayOffsets";
import { startPreferenceSync, usePreferences } from "../../state/preferences";
import { applyTextScale } from "../textScale";
import { overlayTargetOf, type WindowKind } from "../windowKind";
import { createQueryClient } from "./queryClient";
import { TauriEventBridge } from "./TauriEventBridge";

const zoom = (scale: number) => {
  applyTextScale(scale).catch((error: unknown) => {
    console.error("text scale: setZoom failed", error);
  });
};

/** Zooms one of the app's own windows to the text size. */
function TextZoom() {
  const { textScale } = usePreferences();
  useEffect(() => {
    zoom(textScale);
  }, [textScale]);
  return null;
}

/**
 * Zooms an overlay window to that overlay's own size from the settings file,
 * so the app's text size does not also resize what is drawn over the game.
 */
function OverlayZoom({ target }: { target: OffsetTarget }) {
  const scale = overlayPrefsFrom(useSettings().data).scales[target];
  useEffect(() => {
    zoom(scale);
  }, [scale]);
  return null;
}

/** Every window's provider stack: server state (TanStack Query) and UI preferences. */
export function AppProviders({ children, kind = "main" }: { children: ReactNode; kind?: WindowKind }) {
  const [queryClient] = useState(createQueryClient);
  const target = overlayTargetOf(kind);

  useEffect(() => startPreferenceSync(), []);

  return (
    <QueryClientProvider client={queryClient}>
      {target ? <OverlayZoom target={target} /> : <TextZoom />}
      <TauriEventBridge />
      {children}
      <ToastRegion />
    </QueryClientProvider>
  );
}
