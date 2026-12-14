// ipc.core: the core's {"ok"} answers come back unwrapped and {"err"} ones become errors.
// ipc.listen: a chrome hears only events sent to its own webview (one chrome per window).
import { test } from "node:test";
import assert from "node:assert/strict";

const answers = { "adblock.engineStatus": '{"ok":3}', "bad.method": '{"err":{"kind":"x","message":"no"}}' };
const calls = [];
globalThis.window = {
  __TAURI_INTERNALS__: {
    metadata: { currentWindow: { label: "w2" }, currentWebview: { windowLabel: "w2", label: "chrome-w2" } },
    invoke: async (cmd, args) => {
      calls.push({ cmd, args });
      return cmd === "ct_call" ? answers[args.method] : 1;
    },
    transformCallback: () => 7,
  },
};
const { core, listen } = await import("../dist/ipc.js");

test("core_unwraps_ok_and_throws_err", async () => {
  assert.equal(await core("adblock.engineStatus"), 3);
  await assert.rejects(core("bad.method"), /no/);
});

test("listen_hears_only_its_own_webview", async () => {
  await listen("tabs-changed", () => {});
  const call = calls.find((c) => c.cmd === "plugin:event|listen");
  assert.deepEqual(call.args.target, { kind: "Webview", label: "chrome-w2" });
});
