import { readFile } from "node:fs/promises";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";
import { LINK_HOSTS } from "../../src/api/links.ts";

type Permission = string | { identifier: string; allow: { url: string }[] };
type Capability = { windows: string[]; permissions: Permission[] };

const backend = async (path: string) =>
  JSON.parse(await readFile(fileURLToPath(new URL(`../../../backend/${path}`, import.meta.url)), "utf8")) as unknown;

const capability = async (name: string) => (await backend(`capabilities/${name}.json`)) as Capability;
const identifier = (permission: Permission) => (typeof permission === "string" ? permission : permission.identifier);

describe("content security policy", () => {
  it("allows scripts and styles of the app only", async () => {
    const conf = (await backend("tauri.conf.json")) as { app: { security: { csp: Record<string, string> } } };
    const { csp } = conf.app.security;
    expect(csp["default-src"]).toBe("'self'");
    expect(csp["script-src"]).toBe("'self'");
    expect(csp["style-src"]).toBe("'self'");
    expect(csp["connect-src"]).toBe("'self' ipc: http://ipc.localhost");
    for (const directive of ["object-src", "frame-src", "base-uri", "form-action"]) {
      expect(csp[directive]).toBe("'none'");
    }
  });
});

describe("capabilities", () => {
  it("open links on the hosts openExternal allows only", async () => {
    const { permissions } = await capability("default");
    const opener = permissions.filter((p) => identifier(p).startsWith("opener:"));
    expect(opener).toEqual([{ identifier: "opener:allow-open-url", allow: LINK_HOSTS.map((host) => ({ url: `https://${host}/*` })) }]);
  });

  it("grant no default set of a core plugin, the opener, notifications or the updater", async () => {
    for (const name of ["default", "overlays"]) {
      const { permissions } = await capability(name);
      const defaults = permissions.map(identifier).filter((id) => id.endsWith(":default"));
      expect(defaults).toEqual(["snap-layout:default"]);
      expect(permissions.map(identifier).filter((id) => id.startsWith("updater:"))).toEqual([]);
    }
  });

  it("let overlay windows open no links", async () => {
    const { permissions } = await capability("overlays");
    expect(permissions.map(identifier).filter((id) => id.startsWith("opener:"))).toEqual([]);
  });
});
