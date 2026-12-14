// voice.ts: what voice search puts in the omnibox.
import { test } from "node:test";
import assert from "node:assert/strict";

const { voiceText } = await import("../dist/voice.js");

test("heard_text_replaces_the_typed_text", () => {
  assert.equal(voiceText("abc", "hello world"), "hello world");
  assert.equal(voiceText("abc", ""), "abc");
});
