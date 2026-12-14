// findbar.ts: the match count reads "current/total" (Android x_of_y).
import { test } from "node:test";
import assert from "node:assert/strict";

globalThis.HTMLElement = class {};
globalThis.customElements = { define() {} };
const { setStrings } = await import("../dist/i18n.js");
const { countText } = await import("../dist/findbar.js");

test("count_text_is_current_of_total", () => {
  setStrings("en", { x_of_y: "{1}/{2}" });
  assert.equal(countText(3, 0), "1/3");
  assert.equal(countText(3, 2), "3/3");
  assert.equal(countText(0, 0), "0/0");
});
