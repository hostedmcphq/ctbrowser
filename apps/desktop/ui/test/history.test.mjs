// history.ts: day headings (today, yesterday, a date) and the Clear browsing data ranges.
import { test } from "node:test";
import assert from "node:assert/strict";

globalThis.HTMLElement = class {};
globalThis.customElements = { define() {} };
const { setStrings } = await import("../dist/i18n.js");
const { dayLabel, rangeSince } = await import("../dist/screens/history.js");

test("day_label_names_today_and_yesterday_then_dates", () => {
  setStrings("en", { today: "Today", yesterday: "Yesterday" });
  const now = new Date(2026, 11, 9, 15, 0).getTime();
  assert.equal(dayLabel(new Date(2026, 11, 9, 1, 0).getTime(), now), "Today");
  assert.equal(dayLabel(new Date(2026, 11, 8, 23, 59).getTime(), now), "Yesterday");
  assert.match(dayLabel(new Date(2026, 11, 6, 12, 0).getTime(), now), /December 6, 2026/);
});

test("range_since_counts_back_from_now", () => {
  const now = 1_000_000_000_000;
  assert.equal(rangeSince("LastHour", now), now - 3_600_000);
  assert.equal(rangeSince("LastDay", now), now - 86_400_000);
  assert.equal(rangeSince("LastWeek", now), now - 7 * 86_400_000);
  assert.equal(rangeSince("All", now), null);
});
