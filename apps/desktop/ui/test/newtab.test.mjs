// newtab.ts: the week card adds up the last seven days; screen.ts shows the new tab page for a
// blank tab that is not incognito.
import { test } from "node:test";
import assert from "node:assert/strict";

globalThis.HTMLElement = class {};
globalThis.customElements = { define() {} };
const { normalizeShortcutUrl, weekTotal } = await import("../dist/screens/newtab.js");
const { screenOf } = await import("../dist/screens/screen.js");

test("week_total_adds_the_blocked_requests", () => {
  assert.equal(weekTotal([{ requests_blocked: 3 }, { requests_blocked: 4 }]), 7);
  assert.equal(weekTotal([]), 0);
});

test("custom_shortcut_urls_are_normalized_and_restricted_to_http", () => {
  assert.equal(normalizeShortcutUrl("example.com"), "https://example.com/");
  assert.equal(normalizeShortcutUrl("http://example.com/path"), "http://example.com/path");
  assert.equal(normalizeShortcutUrl("javascript:alert(1)"), null);
  assert.equal(normalizeShortcutUrl("https://"), null);
  assert.equal(normalizeShortcutUrl(`https://example.com/${"a".repeat(2048)}`), null);
});

test("a_blank_normal_tab_shows_the_new_tab_page", () => {
  const tab = (url, incognito, problem = null) => ({ url, incognito, problem });
  assert.deepEqual(screenOf(tab("about:blank", false)), { root: "newtab", sub: "" });
  assert.equal(screenOf(tab("about:blank", true)), null);
  assert.deepEqual(screenOf(tab("ctbrowser://history", false)), { root: "history", sub: "" });
  assert.equal(screenOf(tab("https://a.example/", false)), null);
  assert.equal(screenOf(tab("https://a.example/", false, "https://a.example/")), null);
});
