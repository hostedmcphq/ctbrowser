// myscripts.ts: My scripts (docs/superpowers/specs/2026-12-19-five-features-design.md §5): what a
// refused save says, a file over the core's 1 MB is refused before it is read, and a row's line.
import { test } from "node:test";
import assert from "node:assert/strict";

globalThis.HTMLElement = class {};
globalThis.customElements = { define() {} };
globalThis.window = {
  __TAURI_INTERNALS__: {
    metadata: { currentWebview: { label: "chrome-w1" } },
    transformCallback: () => 1,
    invoke: async () => '{"ok":null}',
  },
};
const { refusal, fits, sites, undoArgs, SCRIPT_MAX, TEMPLATE } = await import("../dist/screens/myscripts.js");

test("a_refused_save_names_the_reason", () => {
  assert.equal(refusal("script over 1 MB"), "script_too_large");
  assert.equal(refusal("no @match or @include in the ==UserScript== header"), "script_needs_match");
});

test("a_file_over_the_core_limit_is_refused", () => {
  assert.equal(SCRIPT_MAX, 1_048_576);
  assert.equal(fits(1_048_576), true);
  assert.equal(fits(1_048_577), false);
});

test("a_row_lists_the_sites_of_its_header", () => {
  assert.equal(sites({ matches: ["https://a.example/*", "https://b.example/*"] }), "https://a.example/*, https://b.example/*");
});

test("the_template_names_a_site", () => {
  assert.match(TEMPLATE, /\/\/ @match +https:\/\/example\.com\/\*/);
  assert.match(TEMPLATE, /==\/UserScript==/);
});

test("an_invalid_match_gets_its_own_message", () => {
  assert.equal(refusal("@match is not a valid pattern: example.com"), "script_bad_match");
});

test("undo_puts_back_the_stored_script_with_its_switch", () => {
  const off = { id: 3, name: "x", matches: ["https://a.test/*"], enabled: false, source: "// stored" };
  assert.deepEqual(undoArgs(off), { source: "// stored", enabled: false });
  assert.deepEqual(undoArgs({ ...off, enabled: true }), { source: "// stored", enabled: true });
});
