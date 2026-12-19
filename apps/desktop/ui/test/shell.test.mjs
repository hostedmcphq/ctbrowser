// shell.ts: which shell and sidebar item every screen address is drawn in
// (docs/superpowers/specs/2026-12-12-desktop-screens-redesign-design.md, the address table).
import { test } from "node:test";
import assert from "node:assert/strict";

globalThis.HTMLElement = class {};
globalThis.customElements = { define() {} };
const { placeOf, setProfilesShown, sidebarItems } = await import("../dist/screens/shell.js");

const cases = [
  ["settings", "", "settings", "adblock"], ["settings", "search", "settings", "search"],
  ["settings", "privacy", "settings", "privacy"], ["settings", "tabs", "settings", "tabs"],
  ["settings", "downloads", "settings", "downloads"], ["settings", "accessibility", "settings", "accessibility"],
  ["settings", "nope", "settings", "adblock"], ["adblock", "", "settings", "adblock"],
  ["adblock", "lists", "settings", "adblock"], ["adblock", "my-filters", "settings", "adblock"],
  ["site-settings", "", "settings", "privacy"], ["site-settings", "news.example", "settings", "privacy"],
  ["about", "licences", "settings", "about"], ["history", "", "history", "history"],
  ["history", "clear", "history", "clear"], ["history", "x", "history", "history"],
  ["recent", "", "history", "recent"], ["bookmarks", "", "bookmarks", "root"],
  ["bookmarks", "12", "bookmarks", "12"], ["bookmarks", "x", "bookmarks", "root"],
  ["downloads", "", "downloads", null], ["privacy", "https://a.example/", "privacy", null],
  ["source", "https://a.example/", "none", null], ["newtab", "", "none", null],
];

test("place_of_every_address", () => {
  for (const [root, sub, shell, item] of cases) assert.deepEqual(placeOf(root, sub), { shell, item }, `${root}/${sub}`);
});

test("appearance_sits_between_privacy_and_tabs", () => {
  assert.deepEqual(
    sidebarItems("settings").map((i) => i.id),
    ["adblock", "search", "privacy", "appearance", "tabs", "downloads", "accessibility", "about"],
  );
  assert.equal(placeOf("settings", "appearance").item, "appearance");
});

test("history_sidebar", () => {
  assert.deepEqual(
    sidebarItems("history").map((i) => i.url),
    ["ctbrowser://history", "ctbrowser://recent", "ctbrowser://history/clear"],
  );
});

test("reading_list_is_a_bookmarks_item", () => {
  assert.deepEqual(placeOf("bookmarks", "reading"), { shell: "bookmarks", item: "reading" });
});

test("profiles_follow_ad_blocking_where_they_work", () => {
  assert.equal(placeOf("settings", "profiles").item, "adblock");
  setProfilesShown(true);
  assert.deepEqual(sidebarItems("settings").slice(0, 3).map((i) => i.id), ["adblock", "profiles", "search"]);
  assert.equal(placeOf("settings", "profiles").item, "profiles");
  setProfilesShown(false);
});
