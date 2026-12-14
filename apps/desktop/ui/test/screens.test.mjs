// screen.ts: which screen an address is (the same rule as src-tauri/src/screens.rs).
import { test } from "node:test";
import assert from "node:assert/strict";

globalThis.HTMLElement = class {};
globalThis.customElements = { define() {} };
const { parseScreen } = await import("../dist/screens/screen.js");

test("parse_known_roots", () => {
  assert.deepEqual(parseScreen("ctbrowser://settings/privacy"), { root: "settings", sub: "privacy" });
  assert.deepEqual(parseScreen("ctbrowser://history"), { root: "history", sub: "" });
  assert.deepEqual(parseScreen("ctbrowser://recent"), { root: "recent", sub: "" });
});

test("parse_rejects_unknown_and_other_schemes", () => {
  assert.equal(parseScreen("ctbrowser://nope"), null);
  assert.equal(parseScreen("https://settings"), null);
  assert.equal(parseScreen("about:blank"), null);
});
