// picker.ts: the Block element panel says what Android's ElementPicker does.
import { test } from "node:test";
import assert from "node:assert/strict";

globalThis.HTMLElement = class {};
globalThis.customElements = { define() {} };
const { setStrings, t } = await import("../dist/i18n.js");
const { spec } = await import("../dist/picker.js");

setStrings("en", {
  tap_the_part_to_block: "Tap the part of the page to block",
  matches_x: "Matches on this page: {1}",
  smaller: "Smaller",
  larger: "Larger",
  cancel: "Cancel",
  block: "Block",
});

test("before_a_pick_the_panel_shows_the_hint_and_waits", () => {
  const s = spec("", 0, t);
  assert.equal(s.line, "Tap the part of the page to block");
  assert.equal(s.code, false);
  assert.equal(s.matches, "");
  assert.deepEqual([s.smaller, s.larger, s.cancel, s.block], ["Smaller", "Larger", "Cancel", "Block"]);
  assert.equal(s.picked, false, "Smaller, Larger and Block are disabled");
});

test("a_pick_shows_its_selector_and_matches", () => {
  const s = spec("#ad", 2, t);
  assert.equal(s.line, "#ad");
  assert.equal(s.code, true);
  assert.equal(s.matches, "Matches on this page: 2");
  assert.equal(s.picked, true);
  assert.equal(spec("#ad", 12345, t).matches, "Matches on this page: 12,345");
});
