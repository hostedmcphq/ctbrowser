// What the app carries (ui/ship.mjs): the compiled chrome and each language whole, and no source or test.
import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import { test } from "node:test";

const ui = new URL("../", import.meta.url);
const shipped = new URL("../../build/ui/", import.meta.url);
const read = (url) => JSON.parse(readFileSync(url, "utf8"));

test("the_app_carries_no_source_and_no_test", () => {
  const all = readdirSync(shipped, { recursive: true }).map((name) => name.replaceAll("\\", "/"));
  assert.deepEqual([...new Set(all.map((name) => name.split("/")[0]))].sort(), ["dist", "fonts", "i18n", "index.html", "licences.js", "overlay.html", "styles"]);
  assert.deepEqual(all.filter((name) => /\.(ts|mjs)$/.test(name)), []);
  for (const page of ["dist/main.js", "dist/overlay.js", "styles/chrome.css", "fonts/atkinson_regular.ttf"]) assert.ok(all.includes(page), page);
});

test("each_language_is_shipped_whole", () => {
  const keys = read(new URL("i18n/keys.json", shipped));
  for (const name of readdirSync(new URL("i18n/", ui))) {
    const texts = read(new URL(`i18n/${name}`, shipped));
    assert.equal(texts.length, keys.length, name);
    assert.deepEqual(Object.fromEntries(keys.map((key, i) => [key, texts[i]]).filter(([, text]) => text)), read(new URL(`i18n/${name}`, ui)), name);
  }
});
