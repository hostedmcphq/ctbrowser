// What the app carries of this folder, in ../build/ui (git-ignored; `frontendDist`): the pages, their styles,
// fonts and compiled scripts. Tauri puts every file of that folder in the app, so the sources and the tests
// stay out of it. The texts keep their names once, in keys.json, and each language only its texts, in the
// same order and empty where it has none (src-tauri/src/i18n.rs `read`); docs/09 §8.5 has the sizes.
import { existsSync, mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const from = dirname(fileURLToPath(import.meta.url));
const to = join(from, "../build/ui");
const files = (folder) =>
  readdirSync(folder, { recursive: true, withFileTypes: true })
    .filter((e) => e.isFile())
    .map((e) => join(e.parentPath, e.name).slice(folder.length + 1));

const ship = new Map(["index.html", "overlay.html", "licences.js"].map((name) => [name, readFileSync(join(from, name))]));
for (const folder of ["dist", "styles", "fonts"]) {
  for (const name of files(join(from, folder))) ship.set(join(folder, name), readFileSync(join(from, folder, name)));
}
const texts = files(join(from, "i18n")).map((name) => [name, JSON.parse(readFileSync(join(from, "i18n", name), "utf8"))]);
const keys = [...new Set(texts.flatMap(([, text]) => Object.keys(text)))].sort();
ship.set(join("i18n", "keys.json"), Buffer.from(JSON.stringify(keys)));
for (const [name, text] of texts) ship.set(join("i18n", name), Buffer.from(JSON.stringify(keys.map((key) => text[key] ?? ""))));

// Only what changed is written: cargo builds the app again when these files are newer.
mkdirSync(to, { recursive: true });
for (const name of files(to)) if (!ship.has(name)) rmSync(join(to, name));
for (const [name, body] of ship) {
  const path = join(to, name);
  if (existsSync(path) && readFileSync(path).equals(body)) continue;
  mkdirSync(dirname(path), { recursive: true });
  writeFileSync(path, body);
}
