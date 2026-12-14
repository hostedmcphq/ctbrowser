// recent.ts: a closed tab's row reads its title, else its site.
import { test } from "node:test";
import assert from "node:assert/strict";

globalThis.HTMLElement = class {};
globalThis.customElements = { define() {} };
const { recentLabel } = await import("../dist/screens/recent.js");

test("recent_label_is_the_title_else_the_site", () => {
  assert.deepEqual(recentLabel({ seq: 1, title: "", url: "https://a.example/x" }), { title: "a.example", site: "a.example" });
  assert.deepEqual(recentLabel({ seq: 2, title: "News", url: "https://www.b.example/" }), { title: "News", site: "b.example" });
  assert.deepEqual(recentLabel({ seq: 3, title: "", url: "ctbrowser://settings" }), { title: "ctbrowser://settings", site: "ctbrowser://settings" });
});
