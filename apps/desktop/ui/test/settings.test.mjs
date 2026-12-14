// settings.ts: a change re-reads the settings before it saves, so two windows do not undo each
// other; clear-on-exit kinds keep the core's order (Android ClearOnExit.with).
import { test } from "node:test";
import assert from "node:assert/strict";

let stored = { restore_tabs: true, download_ask: false, search_engine: "duckduckgo" };
globalThis.window = {
  __TAURI_INTERNALS__: {
    metadata: { currentWebview: { label: "chrome-w1" } },
    transformCallback: () => 1,
    invoke: async (cmd, args) => {
      if (cmd !== "ct_call") return null;
      if (args.method === "settings.getSettings") return JSON.stringify({ ok: { ...stored } });
      if (args.method === "settings.saveSettings") {
        stored = JSON.parse(args.args).settings;
        return '{"ok":null}';
      }
      return '{"ok":null}';
    },
  },
};
const { setSetting, getSettings, clearOnExitWith } = await import("../dist/settings.js");

test("set_setting_rereads_before_it_saves", async () => {
  const seen = await getSettings();
  stored = { ...stored, search_engine: "google" }; // another window changed it meanwhile
  await setSetting("download_ask", !seen.download_ask);
  assert.equal(stored.search_engine, "google");
  assert.equal(stored.download_ask, true);
});

test("clear_on_exit_kinds_keep_the_core_order", () => {
  assert.equal(clearOnExitWith("history,cookies", "tabs", true), "tabs,history,cookies");
  assert.equal(clearOnExitWith("tabs,history", "tabs", false), "history");
  assert.equal(clearOnExitWith("nope, cache", "history", true), "history,cache");
});

test("text_sizes_are_android_choices_in_percent", async () => {
  const { setStrings } = await import("../dist/i18n.js");
  const { textSizes } = await import("../dist/settings.js");
  setStrings("en", { x_percent: "{1}%" });
  const sizes = textSizes();
  assert.equal(sizes.length, 11);
  assert.deepEqual(sizes[3], ["100", "100%"]);
  assert.deepEqual(sizes[0], ["50", "50%"]);
  assert.deepEqual(sizes[10], ["300", "300%"]);
});

test("resolver_label_names_the_choice", async () => {
  const { setStrings } = await import("../dist/i18n.js");
  const { resolverLabel, resolverAddressOk } = await import("../dist/settings.js");
  setStrings("en", { off: "Off", custom_resolver: "Custom" });
  assert.equal(resolverLabel("off"), "Off");
  assert.equal(resolverLabel("quad9"), "Quad9");
  assert.equal(resolverLabel("cloudflare"), "Cloudflare");
  assert.equal(resolverLabel("https://dns.example/q"), "dns.example");
  assert.equal(resolverAddressOk("http://x"), false);
  assert.equal(resolverAddressOk("https://"), false);
  assert.equal(resolverAddressOk("https://x/q"), true);
  assert.equal(resolverAddressOk(" https://x/q "), true);
});

test("default_tile_shows_until_ctbrowser_is_the_default", async () => {
  const { showDefaultTile } = await import("../dist/settings.js");
  assert.equal(showDefaultTile({ supported: true, is_default: false }), true);
  assert.equal(showDefaultTile({ supported: true, is_default: true }), false);
  assert.equal(showDefaultTile({ supported: false, is_default: false }), false);
});

test("secure_dns_select_value", async () => {
  const { secureDnsChoice } = await import("../dist/settings.js");
  assert.equal(secureDnsChoice("off"), "off");
  assert.equal(secureDnsChoice("cloudflare"), "cloudflare");
  assert.equal(secureDnsChoice("https://dns.example/dns-query"), "custom");
});
