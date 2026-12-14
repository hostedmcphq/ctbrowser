// selection.ts: ⌘/Ctrl-click toggles a tab into the selection (the active tab joins the first
// time), Shift-click selects the range from the active tab, a plain click clears it.
import { test } from "node:test";
import assert from "node:assert/strict";

globalThis.selection = await import("../dist/selection.js");
const { clicked } = globalThis.selection;
const sorted = (s) => [...s].sort((a, b) => a - b);

test("toggle_starts_with_the_active_tab", () => {
  assert.deepEqual(sorted(clicked(new Set(), [1, 2, 3], 1, 3, { toggle: true, range: false })), [1, 3]);
  assert.deepEqual(sorted(clicked(new Set([1, 3]), [1, 2, 3], 1, 3, { toggle: true, range: false })), [1]);
});

test("shift_selects_the_range_from_the_active_tab", () => {
  assert.deepEqual(sorted(clicked(new Set(), [1, 2, 3, 4], 3, 1, { toggle: false, range: true })), [1, 2, 3]);
  assert.deepEqual(sorted(clicked(new Set(), [1, 2, 3, 4], 2, 4, { toggle: false, range: true })), [2, 3, 4]);
});

test("a_plain_click_clears_the_selection", () => {
  assert.equal(clicked(new Set([1, 2]), [1, 2], 1, 2, { toggle: false, range: false }).size, 0);
});

test("the_tab_menu_acts_on_the_selection_it_was_opened_on", () => {
  const { menuTargets } = globalThis.selection;
  assert.deepEqual(menuTargets(new Set([1, 2, 3]), [1, 2, 3], 2), [1, 2, 3]);
  assert.deepEqual(menuTargets(new Set([1, 2]), [1, 2, 3], 3), [3]);
  assert.deepEqual(menuTargets(new Set(), [1, 2, 3], 2), [2]);
});
