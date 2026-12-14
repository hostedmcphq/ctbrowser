// bookmarks.ts: the folder sidebar lists the folders depth-first, the top folder first.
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
const { folderTree } = await import("../dist/screens/bookmarks.js");

test("folder_tree_depth_first", () => {
  const f = [
    { id: 1, parent_id: null, title: "", position: 0 },
    { id: 5, parent_id: 1, title: "B", position: 1 },
    { id: 4, parent_id: 1, title: "A", position: 0 },
    { id: 6, parent_id: 4, title: "A1", position: 0 },
    { id: 9, parent_id: 77, title: "lost", position: 0 },
  ];
  assert.deepEqual(folderTree(f).map((x) => `${x.id}:${x.depth}`), ["1:0", "4:1", "6:2", "5:1"]);
});

test("folder_tree_top_has_no_title", () => {
  assert.equal(folderTree([{ id: 1, parent_id: null, title: "Bookmarks bar", position: 0 }])[0].title, "");
});
