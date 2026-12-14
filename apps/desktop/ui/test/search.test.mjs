// kit.ts typedSearch: a header search keeps every key at once, so a redraw that comes while the
// filter waits (Downloads redraws each second while a file runs) draws the box with all of it.
import { test, mock } from "node:test";
import assert from "node:assert/strict";

globalThis.HTMLElement = class {};
globalThis.customElements = { define() {} };
const { typedSearch } = await import("../dist/screens/kit.js");

test("typed_search_keeps_every_key_and_waits_to_filter", () => {
  mock.timers.enable({ apis: ["setTimeout"] });
  try {
    let query = "";
    let fills = 0;
    const onInput = typedSearch(
      (q) => {
        query = q;
      },
      () => {
        fills += 1;
      },
      150,
    );
    onInput("r");
    onInput("re");
    assert.equal(query, "re");
    assert.equal(fills, 0);
    mock.timers.tick(149);
    assert.equal(fills, 0);
    mock.timers.tick(1);
    assert.equal(fills, 1);
  } finally {
    mock.timers.reset();
  }
});
