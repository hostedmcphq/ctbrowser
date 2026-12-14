// downloads.ts: the kinds of Android's DownloadKind (mime first, then the extension) and sizes.
import { test } from "node:test";
import assert from "node:assert/strict";

globalThis.HTMLElement = class {};
globalThis.customElements = { define() {} };
const { setStrings } = await import("../dist/i18n.js");
const { kindOf, size } = await import("../dist/screens/downloads.js");

test("kind_follows_android_download_kind", () => {
  assert.equal(kindOf("a.pdf", null), "documents");
  assert.equal(kindOf("a.mp4", "video/mp4"), "videos");
  assert.equal(kindOf("a.zip", null), "archives");
  assert.equal(kindOf("a.bin", "application/octet-stream"), "other");
  assert.equal(kindOf("song", "audio/mpeg; charset=x"), "audio");
  assert.equal(kindOf("x.JPG", "application/octet-stream"), "images");
  assert.equal(kindOf("page.mhtml", null), "pages");
  assert.equal(kindOf("a.html", "text/html"), "other");
  assert.equal(kindOf("app.apk", null), "apk");
});

test("size_is_short_and_in_the_locale", () => {
  setStrings("en", {});
  assert.equal(size(512), "512 B");
  assert.equal(size(1_200_000), "1.2 MB");
  assert.equal(size(3_400), "3.4 kB");
});

test("progress_text_is_bytes_of_total", async () => {
  const { setStrings } = await import("../dist/i18n.js");
  const { progressText } = await import("../dist/screens/downloads.js");
  setStrings("en", { x_of_x: "{1} of {2}" });
  assert.equal(progressText(1_200_000, 3_400_000), "1.2 MB of 3.4 MB");
  assert.equal(progressText(1_200_000, null), "1.2 MB");
});
