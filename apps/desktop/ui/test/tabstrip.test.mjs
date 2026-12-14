// tabstrip.ts: tabs share the strip between 240 and 40 px, and show only their icon below 72 px.
import { test } from "node:test";
import assert from "node:assert/strict";

globalThis.HTMLElement = class {};
globalThis.customElements = { define() {} };
const { tabWidth, iconOnly, tabsRoom } = await import("../dist/tabstrip.js");

test("tabs_share_the_strip_within_bounds", () => {
  assert.equal(tabWidth(1000, 4), 240);
  assert.equal(tabWidth(1000, 20), 50);
  assert.equal(tabWidth(1000, 50), 40);
  assert.equal(tabWidth(1000, 0), 240);
});

test("narrow_tabs_show_only_their_icon", () => {
  assert.equal(iconOnly(50), true);
  assert.equal(iconOnly(72), false);
  assert.equal(iconOnly(100), false);
});

// New tab sits right after the last tab: the tabs get the strip less the button and its gap.
test("the_tabs_leave_room_for_new_tab", () => {
  assert.equal(tabsRoom(1000, 32, 4), 964);
  assert.equal(tabsRoom(30, 32, 4), 0);
  assert.equal(tabWidth(tabsRoom(1000, 32, 4), 2), 240);
});
