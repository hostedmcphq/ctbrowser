// reading.ts: the Reading list shows unread pages first, then read ones, each in the core's order.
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
const { readingOrder } = await import("../dist/screens/reading.js");

test("unread_items_come_first", () => {
  const items = [{ id: 1, unread: false }, { id: 2, unread: true }, { id: 3, unread: false }, { id: 4, unread: true }];
  assert.deepEqual(readingOrder(items).map((i) => i.id), [2, 4, 1, 3]);
});
