// source.ts: View page source's lines and its search (Android ViewSourceScreen's search()).
import { test } from "node:test";
import assert from "node:assert/strict";

globalThis.HTMLElement = class {};
globalThis.customElements = { define() {} };
const { findAll, lineOf, lineStarts } = await import("../dist/screens/source.js");

test("lines_start_after_each_line_break", () => {
  assert.deepEqual(lineStarts("a\nbc\n\nd"), [0, 2, 5, 6]);
  assert.deepEqual(lineStarts(""), [0]);
});

test("an_offset_finds_its_line", () => {
  const starts = lineStarts("a\nbc\n\nd");
  assert.deepEqual([0, 1, 2, 4, 5, 6, 7].map((at) => lineOf(starts, at)), [0, 0, 1, 1, 2, 3, 3]);
});

test("the_search_ignores_case_and_counts_overlaps", () => {
  assert.deepEqual(findAll("<P>p</p>", "p"), [1, 3, 6]);
  assert.deepEqual(findAll("aaaa", "aa"), [0, 1, 2]);
  assert.deepEqual(findAll("abc", ""), []);
  assert.deepEqual(findAll("abc", "x"), []);
});

test("the_search_keeps_offsets_where_lower_case_changes_length", () => {
  // "İ" lower-cases to two characters; the offsets still point into the source.
  assert.deepEqual(findAll("İx İX", "x"), [1, 4]);
  assert.deepEqual(findAll("İaaa", "aa"), [1, 2]);
  assert.deepEqual(findAll("a.b", "."), [1]);
});

test("the_search_stops_counting_at_ten_thousand", () => {
  assert.equal(findAll("a".repeat(20_000), "a").length, 10_000);
});
