// groups.ts: the six group colours (lifted on dark chrome, as Android's groupColor) and which
// tabs a collapsed group keeps out of the strip.
import { test } from "node:test";
import assert from "node:assert/strict";

const { groupColor, hiddenByGroup } = await import("../dist/groups.js");

test("group_colours_lift_on_dark", () => {
  assert.equal(groupColor(0, false), "#34557a");
  assert.equal(groupColor(0, true), "#7188a2"); // 0x34+round(0xcb*.3)=0x71, 0x55+round(0xaa*.3)=0x88, 0x7a+round(0x85*.3)=0xa2
});

test("collapsed_groups_hide_all_but_the_active_tab", () => {
  const groups = [{ id: 7, collapsed: true }];
  assert.equal(hiddenByGroup({ id: 1, group: 7 }, groups, 2), true);
  assert.equal(hiddenByGroup({ id: 2, group: 7 }, groups, 2), false);
  assert.equal(hiddenByGroup({ id: 3, group: null }, groups, 2), false);
});
