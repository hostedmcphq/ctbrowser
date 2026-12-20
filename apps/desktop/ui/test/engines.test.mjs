// engines.ts: the search engines' marks, written by tool/make_engine_icons.py.
import { test } from "node:test";
import assert from "node:assert/strict";

globalThis.window = { __TAURI_INTERNALS__: { metadata: { currentWebview: { label: "chrome-w1" } } } };
const { ENGINE_MARKS } = await import("../dist/engines.js");
const { ENGINES, ownEngineHost } = await import("../dist/settings.js");

test("every_search_engine_has_its_mark", () => {
  assert.deepEqual(Object.keys(ENGINE_MARKS).sort(), ENGINES.map(([id]) => id).sort());
  for (const [engine, layers] of Object.entries(ENGINE_MARKS)) {
    assert.ok(layers.length > 0, engine);
    for (const [fill, d] of layers) {
      assert.match(fill, /^#[0-9a-f]{6}$/);
      assert.match(d, /^m[-0-9 mlcz]+z$/);
    }
  }
});

test("an_own_engine_is_shown_by_its_host", () => {
  assert.equal(ownEngineHost("https://www.example.com/search?q=%s"), "example.com");
  assert.equal(ownEngineHost("http://192.168.1.5:8080/%s"), "192.168.1.5");
  for (const [id] of ENGINES) assert.equal(ownEngineHost(id), "");
});
