// welcome.ts: the first run's blocking levels are the core's filter presets.
import { test } from "node:test";
import assert from "node:assert/strict";

globalThis.HTMLElement = class {};
globalThis.customElements = { define() {} };
globalThis.window = {
  __TAURI_INTERNALS__: {
    metadata: { currentWebview: { label: "chrome-w1" } },
    transformCallback: () => 1,
    invoke: async () => '{"ok":null}',
  },
};
const { presetOf } = await import("../dist/screens/welcome.js");

test("levels_map_to_core_presets", () => {
  assert.equal(presetOf("standard"), "standar");
  assert.equal(presetOf("maximum"), "maksimal");
});
