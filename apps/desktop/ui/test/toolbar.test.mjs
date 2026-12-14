// toolbar.ts: the shield's badge, when the zoom icon shows, an offline copy's name.
import { test } from "node:test";
import assert from "node:assert/strict";

globalThis.HTMLElement = class {};
globalThis.customElements = { define() {} };
const { badgeText, zoomShown, offlineName, readerState, shortcutShown } = await import("../dist/toolbar.js");

test("badge_counts_up_to_99", () => {
  assert.equal(badgeText(0), "");
  assert.equal(badgeText(12), "12");
  assert.equal(badgeText(150), "99+");
});

test("zoom_icon_only_off_the_default", () => {
  assert.equal(zoomShown(0), false);
  assert.equal(zoomShown(115), true);
});

test("offline_copy_shows_its_file_name", () => {
  assert.equal(offlineName("file:///Users/a/Downloads/My%20page.webarchive"), "My page.webarchive");
  assert.equal(offlineName("file:///C:/Users/a/Downloads/Page%20(1).mhtml"), "Page (1).mhtml");
  assert.equal(offlineName("not a url"), "");
});

test("reader_icon_on_articles_and_in_the_view", () => {
  const tab = { url: "https://a.example/x", problem: null, reader: false, readerable: false };
  assert.equal(readerState(tab).shown, false);
  assert.deepEqual(readerState({ ...tab, readerable: true }), { shown: true, on: false });
  assert.deepEqual(readerState({ ...tab, reader: true }), { shown: true, on: true });
  assert.equal(readerState({ ...tab, readerable: true, problem: { kind: "offline" } }).shown, false);
  assert.equal(readerState(null).shown, false);
});

test("desktop_shows_share_or_voice_only", () => {
  assert.equal(shortcutShown("share", false), "share");
  assert.equal(shortcutShown("voice", true), "voice");
  assert.equal(shortcutShown("voice", false), null);
  assert.equal(shortcutShown("new_tab", true), null);
  assert.equal(shortcutShown("bookmark", true), null);
});
