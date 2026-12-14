// tabsearch.ts: Search your tabs filters open and recent tabs by title or address.
import { test } from "node:test";
import assert from "node:assert/strict";

globalThis.HTMLElement = class {};
globalThis.customElements = { define() {} };
const { filterTabs } = await import("../dist/tabsearch.js");

test("filter_tabs_matches_title_or_address", () => {
  const tabs = [
    { title: "Rust docs", url: "https://doc.rust-lang.org/" },
    { title: "News", url: "https://example.com/rust" },
    { title: "Mail", url: "https://mail.example/" },
  ];
  assert.deepEqual(filterTabs(tabs, "RUST").map((t) => t.title), ["Rust docs", "News"]);
  assert.equal(filterTabs(tabs, "  ").length, 3);
  assert.deepEqual(filterTabs(tabs, "zzz"), []);
});
