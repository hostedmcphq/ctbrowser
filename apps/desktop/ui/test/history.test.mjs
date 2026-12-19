// history.ts: day headings (today, yesterday, a date).
import { test } from "node:test";
import assert from "node:assert/strict";

globalThis.HTMLElement = class {};
globalThis.customElements = { define() {} };
const { setStrings } = await import("../dist/i18n.js");
const { dayLabel } = await import("../dist/screens/history.js");

test("day_label_names_today_and_yesterday_then_dates", () => {
  setStrings("en", { today: "Today", yesterday: "Yesterday" });
  const now = new Date(2026, 11, 9, 15, 0).getTime();
  assert.equal(dayLabel(new Date(2026, 11, 9, 1, 0).getTime(), now), "Today");
  assert.equal(dayLabel(new Date(2026, 11, 8, 23, 59).getTime(), now), "Yesterday");
  assert.match(dayLabel(new Date(2026, 11, 6, 12, 0).getTime(), now), /December 6, 2026/);
});
