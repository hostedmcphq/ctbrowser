// find.ts: the Settings search matches every word, ignoring case and accents, and marks the
// matched words as text (never HTML).
import { test } from "node:test";
import assert from "node:assert/strict";

globalThis.document = {
  createElement: (tag) => ({
    tagName: tag,
    textContent: "",
    append(x) {
      this.textContent += x;
    },
  }),
};

const { matches, marked } = await import("../dist/screens/find.js");

test("matches_case_and_accents", () => {
  assert.ok(matches("Sécure DNS", "secure dns"));
  assert.ok(matches("Always use secure connections", "SECURE always"));
});
test("matches_every_word", () => assert.equal(matches("Search engine", "search tabs"), false));
test("blank_query_matches_nothing", () => assert.equal(matches("Search engine", "  "), false));
test("marked_keeps_text", () =>
  assert.equal(marked("Search engine", "eng").map((p) => (typeof p === "string" ? p : `[${p.textContent}]`)).join(""), "Search [eng]ine"));
test("marked_text_with_markup_stays_text", () =>
  assert.equal(marked("<b>Search</b>", "search").map((p) => (typeof p === "string" ? p : `[${p.textContent}]`)).join(""), "<b>[Search]</b>"));
