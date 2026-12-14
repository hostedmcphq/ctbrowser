// report.ts: the privacy report's lines (Android PrivacyReportScreen, StorageItemsScreen).
import { test } from "node:test";
import assert from "node:assert/strict";

const { setStrings } = await import("../dist/i18n.js");
const { requestsText, itemDetail } = await import("../dist/report.js");

setStrings("en", {
  requests_count: "{1} requests",
  "requests_count.one": "{1} request",
  x_requests_x_tracking: "{1}, {2} tracking",
});

test("a_site_s_requests_are_counted_in_the_plural", () => {
  assert.equal(requestsText(1, 0), "1 request");
  assert.equal(requestsText(5, 0), "5 requests");
});

test("tracker_like_requests_are_named", () => {
  assert.equal(requestsText(5, 2), "5 requests, 2 tracking");
  assert.equal(requestsText(1, 1), "1 request, 1 tracking");
});

test("a_stored_item_shows_its_size_then_its_value", () => {
  const size = (n) => `${n} B`;
  assert.equal(itemDetail({ key: "a", size: 12, value: "hello" }, size), "12 B  hello");
  assert.equal(itemDetail({ key: "a", size: 0, value: "" }, size), "0 B");
  assert.equal(itemDetail({ key: "db", size: null, value: null }, size), "");
});
