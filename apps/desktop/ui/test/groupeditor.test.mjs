// groupeditor.ts: the group panel keeps a name trimmed and at most 60 characters; blank is an
// unnamed group.
import { test } from "node:test";
import assert from "node:assert/strict";

const { nameChange } = await import("../dist/groupeditor.js");

test("group_names_are_trimmed_and_capped", () => {
  assert.equal(nameChange("  Work  "), "Work");
  assert.equal(nameChange("x".repeat(80)).length, 60);
  assert.equal(nameChange("   "), "");
});
