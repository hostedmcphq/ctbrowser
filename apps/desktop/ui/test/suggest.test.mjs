// suggestrows.ts: the order of the suggestion rows, and inline completion only while typing forward.
import { test } from "node:test";
import assert from "node:assert/strict";

globalThis.HTMLElement = class {};
globalThis.customElements = { define() {} };
const { rows, completion } = await import("../dist/suggestrows.js");

const local = [{ title: "Kompas", url: "https://kompas.com/", source: "History", inline_completion: "pas.com" }];
const base = { text: "", untouched: false, page: null, copied: null, local: [], remote: [], trending: [], trendingTitle: "Trending in Indonesia" };

test("rows_put_this_page_and_the_copied_link_first", () => {
  const r = rows({ ...base, text: "https://a.example/", untouched: true, page: { url: "https://a.example/", title: "A" }, copied: "https://b.example/" });
  assert.deepEqual(r.map((x) => x.kind), ["page", "copied"]);
});

test("rows_while_typing_are_local_then_remote", () => {
  const r = rows({ ...base, text: "kom", local, remote: ["kompas", "kompas tv"] });
  assert.deepEqual(r.map((x) => x.kind), ["local", "remote", "remote"]);
});

test("an_empty_field_shows_trending_under_its_title", () => {
  const r = rows({ ...base, copied: "https://b.example/", trending: ["one", "two"] });
  assert.deepEqual(r.map((x) => x.kind), ["copied", "header", "trending", "trending"]);
  assert.equal(rows({ ...base }).length, 0);
});

test("completion_only_when_the_text_grew", () => {
  assert.equal(completion("ko", "kom", local), "pas.com");
  assert.equal(completion("kom", "ko", local), null);
  assert.equal(completion("", "kom", []), null);
});
