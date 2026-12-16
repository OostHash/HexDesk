/**
 * Writes the list of third-party libraries in the app with their licence
 * texts, which the installer ships. Run by the desktop build after the
 * frontend build; fails when a library has a licence about.toml does not
 * accept.
 *
 * The Rust crates come from cargo-about, the frontend packages from the list
 * Vite writes of what is in its bundle.
 */
import { execFileSync } from "node:child_process";
import { readFileSync, rmSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..");
const BUNDLED = join(ROOT, "src/frontend/dist/third-party-licences.json");
const OUTPUT = join(ROOT, "src/backend/resources/THIRD-PARTY-LICENCES.txt");
const CARGO_ABOUT = "cargo-about@0.9.3";
const RULE = "-".repeat(78);

function fail(message) {
  console.error(`third-party-licences: ${message}`);
  process.exit(1);
}

/** The licence ids about.toml accepts. */
function acceptedLicences() {
  const list = /^accepted = \[([^\]]*)\]/m.exec(readFileSync(join(ROOT, "about.toml"), "utf8"));
  return new Set([...list[1].matchAll(/"([^"]+)"/g)].map((match) => match[1]));
}

/** Whether one side of every choice in an SPDX expression without nested choices is accepted. */
function isAccepted(expression, accepted) {
  return expression
    .replace(/[()]/g, "")
    .split(" OR ")
    .some((choice) => choice.split(" AND ").every((id) => accepted.has(id.trim())));
}

function rustLicences() {
  let json;
  try {
    json = execFileSync(
      "cargo",
      ["about", "generate", "--locked", "--fail", "--format", "json", "-c", "about.toml", "-m", "src/backend/Cargo.toml"],
      { cwd: ROOT, encoding: "utf8", maxBuffer: 64 * 1024 * 1024, stdio: ["ignore", "pipe", "inherit"] },
    );
  } catch {
    fail(`cargo-about failed. When it is not installed: cargo install --locked ${CARGO_ABOUT} --features cli`);
  }
  return JSON.parse(json).licenses.map(({ name, text, used_by }) => ({
    name,
    text,
    libraries: used_by.map(({ crate }) => ({ name: crate.name, version: crate.version, licence: crate.license, url: crate.repository })),
  }));
}

function frontendLicences(accepted) {
  let packages;
  try {
    packages = JSON.parse(readFileSync(BUNDLED, "utf8"));
  } catch {
    fail("the frontend is not built. Run `pnpm build` first.");
  }
  // Its base styles are in the bundle, but Vite lists packages with code only.
  const require = createRequire(join(ROOT, "src/frontend/package.json"));
  const tailwind = require("tailwindcss/package.json");
  packages.push({
    name: tailwind.name,
    version: tailwind.version,
    identifier: tailwind.license,
    text: readFileSync(join(dirname(require.resolve("tailwindcss/package.json")), "LICENSE"), "utf8"),
  });
  return packages.map(({ name, version, identifier, text }) => {
    if (!identifier || !isAccepted(identifier, accepted)) fail(`${name} ${version} has a licence about.toml does not accept: ${identifier}`);
    if (!text) fail(`${name} ${version} comes without a licence text`);
    return { name: identifier, text, libraries: [{ name, version, licence: identifier, url: `https://www.npmjs.com/package/${name}` }] };
  });
}

/** Licences with the same text become one, used by the libraries of all of them. */
function merged(licences) {
  const byText = new Map();
  for (const licence of licences) {
    const text = licence.text.replaceAll("\r\n", "\n").trim();
    const known = byText.get(text);
    if (known) known.libraries.push(...licence.libraries);
    else byText.set(text, { ...licence, text, libraries: [...licence.libraries] });
  }
  return [...byText.values()];
}

const label = ({ name, version }) => `${name} ${version}`;
const unique = (libraries) =>
  [...new Map(libraries.map((library) => [label(library), library])).values()].sort((a, b) => a.name.localeCompare(b.name, "en"));

const licences = merged([...rustLicences(), ...frontendLicences(acceptedLicences())]);
const libraries = unique(licences.flatMap((licence) => licence.libraries));

const list = libraries.map((library) => `${label(library)}\n    ${library.licence}\n    ${library.url ?? ""}`.trimEnd());
const texts = licences.map(
  (licence) => `${RULE}\n${licence.name}\nUsed by: ${unique(licence.libraries).map(label).join(", ")}\n${RULE}\n\n${licence.text}`,
);
writeFileSync(
  OUTPUT,
  [
    "THIRD-PARTY LICENCES",
    "HexDesk contains the open-source libraries below. Their licence texts follow the list.",
    list.join("\n"),
    ...texts,
  ].join("\n\n") + "\n",
);
// Only this list needs it, so it stays out of the app.
rmSync(BUNDLED);
console.log(`third-party-licences: ${libraries.length} libraries, ${licences.length} licence texts`);
