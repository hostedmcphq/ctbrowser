// format.ts: numbers in the person's language and "x min ago" as Android's Format.ago.
import { test } from "node:test";
import assert from "node:assert/strict";

const { setStrings } = await import("../dist/i18n.js");
const { ago, digits } = await import("../dist/format.js");

test("ago_steps_like_android", () => {
  setStrings("en", { just_now: "Just now", x_min_ago: "{1} min ago", x_h_ago: "{1} h ago", yesterday_lower: "yesterday", x_days_ago: "{1} days ago" });
  const now = 1_000_000_000_000;
  assert.equal(ago(now - 30_000, now), "Just now");
  assert.equal(ago(now - 5 * 60_000, now), "5 min ago");
  assert.equal(ago(now - 3 * 3_600_000, now), "3 h ago");
  assert.equal(ago(now - 30 * 3_600_000, now), "yesterday");
  assert.equal(ago(now - 4 * 86_400_000, now), "4 days ago");
});

test("digits_group_in_the_locale", () => {
  setStrings("en", {});
  assert.equal(digits(12345), "12,345");
  setStrings("de", {});
  assert.equal(digits(12345), "12.345");
});
