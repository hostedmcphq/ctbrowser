// The chrome never asks with window.confirm/alert/prompt: WKWebView (macOS) has no panel for them,
// so confirm() answers false at once and the action never runs. A history suggestion is removed
// from the system menu instead (suggest.ts askRemoveHistory).
import { test } from "node:test";
import assert from "node:assert/strict";
import { readdirSync, readFileSync, statSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const calls = [];
const handlers = [];
globalThis.HTMLElement = class {};
globalThis.customElements = { define() {} };
globalThis.window = {
  __TAURI_INTERNALS__: {
    metadata: { currentWebview: { label: "chrome-w1" } },
    transformCallback: (fn) => handlers.push(fn),
    invoke: async (cmd, args) => {
      calls.push({ cmd, args });
      if (cmd === "plugin:event|listen") return 1;
      if (cmd === "ct_call") return '{"ok":null}';
      return null;
    },
  },
  confirm: () => {
    throw new Error("window.confirm used");
  },
};
const { askRemoveHistory } = await import("../dist/suggest.js");

function sources(dir) {
  return readdirSync(dir).flatMap((name) => {
    const path = join(dir, name);
    return statSync(path).isDirectory() ? sources(path) : path.endsWith(".ts") ? [path] : [];
  });
}

test("the_chrome_never_uses_window_dialogs", () => {
  // A path, not the URL's pathname: on Windows that is "/C:/...".
  const src = fileURLToPath(new URL("../src", import.meta.url));
  const found = sources(src).filter((path) => /window\.(confirm|alert|prompt)\(/.test(readFileSync(path, "utf8")));
  assert.deepEqual(found, []);
});

test("a_history_suggestion_is_removed_from_the_system_menu", async () => {
  let done = 0;
  askRemoveHistory("https://a.example/page", () => done++);
  await new Promise((resolve) => setTimeout(resolve, 0));
  const menu = calls.find((c) => c.cmd === "screen_menu");
  assert.ok(menu, "the system menu opens");
  assert.deepEqual(menu.args.items.map((i) => i.id), ["remove"]);
  assert.equal(calls.some((c) => c.cmd === "ct_call"), false, "nothing is removed before the pick");

  for (const fn of handlers) fn({ payload: { key: menu.args.key, id: "remove" } });
  await new Promise((resolve) => setTimeout(resolve, 0));
  const removed = calls.find((c) => c.cmd === "ct_call");
  assert.equal(removed.args.method, "history.deleteHistoryForUrl");
  assert.deepEqual(JSON.parse(removed.args.args), { url: "https://a.example/page" });
  assert.equal(done, 1);
});
