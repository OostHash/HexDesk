import { openUrl } from "@tauri-apps/plugin-opener";

/** Opens a link in the user's browser (never inside the app window). */
export function openExternal(url: string): Promise<void> {
  return openUrl(url);
}

/** The HexDesk Discord invite. `src/frontend/src/assets/welcome/discord-qr.svg` encodes it; regenerate that image when it changes. */
export const DISCORD_INVITE_URL = "https://discord.gg/GTCrhPMPQY";

/** GitHub's issue chooser for HexDesk, for bug reports. */
export const BUG_REPORT_URL = "https://github.com/OostHash/HexDesk/issues/new/choose";
