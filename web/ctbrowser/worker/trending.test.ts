// node --test worker/  (Node 26 runs TypeScript as is; docs/decisions/2026-12-07-trending.md)
import { test } from "node:test";
import assert from "node:assert/strict";
import { geoFrom, termsFrom } from "./trending.ts";

test("a two-letter country from the app wins", () => {
  assert.equal(geoFrom("ID", "US"), "ID");
  assert.equal(geoFrom("in", undefined), "IN");
});

test("anything else falls back to the IP's country, then US", () => {
  assert.equal(geoFrom("IDN", "ID"), "ID");
  assert.equal(geoFrom("../", "JP"), "JP");
  assert.equal(geoFrom("", undefined), "US");
  assert.equal(geoFrom(null, "xx1"), "US");
});

const rss = `<?xml version="1.0" encoding="UTF-8"?>
<rss version="2.0" xmlns:ht="https://trends.google.com/trending/rss"><channel>
<title>Daily Search Trends</title>
<item><title>timnas indonesia</title><ht:approx_traffic>200+</ht:approx_traffic>
<ht:news_item><ht:news_item_title>Not this one</ht:news_item_title></ht:news_item></item>
<item><title>harga emas &amp; perak</title></item>
<item><title><![CDATA[Rock 'n' roll]]></title></item>
<item><title>It&#39;s here</title></item>
<item><title>timnas indonesia</title></item>
<item><title>   </title></item>
<item><title>${"x".repeat(101)}</title></item>
</channel></rss>`;

test("item titles, decoded, trimmed, without repeats, empties or very long ones", () => {
  assert.deepEqual(termsFrom(rss), ["timnas indonesia", "harga emas & perak", "Rock 'n' roll", "It's here"]);
});

test("at most max terms", () => {
  assert.deepEqual(termsFrom(rss, 2), ["timnas indonesia", "harga emas & perak"]);
});

test("not RSS: no terms", () => {
  assert.deepEqual(termsFrom("<html>error</html>"), []);
  assert.deepEqual(termsFrom(""), []);
});
