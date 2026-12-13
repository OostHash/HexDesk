import { openUrl } from "@tauri-apps/plugin-opener";
import { invoke } from "./invoke";

/**
 * The only hosts a link may open. Some links come from downloaded data, so a
 * link to any other host is refused. The opener scope in
 * `src/backend/capabilities/default.json` lists the same hosts.
 */
export const LINK_HOSTS: readonly string[] = [
  "wiki.warframe.com",
  "warframe.market",
  "docs.google.com",
  "steamstore-a.akamaihd.net",
  "github.com",
  "discord.gg",
];

/** Why a link may not be opened. */
export type LinkRefusal = "invalid" | "scheme" | "credentials" | "host";

/** The link as it may be opened, or why it may not. */
export function checkLink(link: string): { href: string } | { refused: LinkRefusal } {
  const url = URL.parse(link);
  if (!url) return { refused: "invalid" };
  if (url.protocol !== "https:") return { refused: "scheme" };
  if (url.username || url.password) return { refused: "credentials" };
  // `host` carries a port when the link names one, which no allowed link does.
  if (!LINK_HOSTS.includes(url.host)) return { refused: "host" };
  return { href: url.href };
}

/** Opens a link in the user's browser (never inside the app window). A link that may not be opened is logged instead. */
export async function openExternal(link: string): Promise<void> {
  const checked = checkLink(link);
  if ("refused" in checked) {
    await invoke("log_refused_link", { link, reason: checked.refused }).catch(() => undefined);
    return;
  }
  await openUrl(checked.href);
}

/** The HexDesk Discord invite. `src/frontend/src/assets/welcome/discord-qr.svg` encodes it; regenerate that image when it changes. */
export const DISCORD_INVITE_URL = "https://discord.gg/GTCrhPMPQY";

/** The HexDesk repository. */
export const SOURCE_URL = "https://github.com/OostHash/HexDesk";

/** The licence HexDesk is released under. */
export const LICENSE_URL = `${SOURCE_URL}/blob/master/LICENSE`;

/** Everyone whose data and tools HexDesk uses, in README.md. */
export const CREDITS_URL = `${SOURCE_URL}#credits-and-data-sources`;

/** GitHub's issue chooser for HexDesk, for bug reports. */
export const BUG_REPORT_URL = "https://github.com/OostHash/HexDesk/issues/new/choose";
