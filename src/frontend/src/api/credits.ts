import { useCallback } from "react";
import { CREDITS_STYLE, creditsStyleFrom, nameCredits, type CreditsStyle } from "../domain/credits";
import { useSaveSettings, useSettings } from "./settings";

/** The name Credits are shown under (settings key creditsStyle). */
export function useCreditsStyle() {
  const { data, isSuccess } = useSettings();
  const { mutate } = useSaveSettings();
  const style = creditsStyleFrom(data?.creditsStyle);
  return {
    style,
    name: CREDITS_STYLE[style].name,
    /** Saving before the file is read would clobber it. */
    loaded: isSuccess,
    setStyle: (creditsStyle: CreditsStyle, onError: (error: Error) => void) => {
      mutate({ creditsStyle }, { onError });
    },
  };
}

/** A query `select` that gives Credits in an item list the chosen name. */
export function useNameCredits() {
  const { name } = useCreditsStyle();
  return useCallback(<T extends { unique_name: string; name: string }>(items: T[]) => nameCredits(items, name), [name]);
}
