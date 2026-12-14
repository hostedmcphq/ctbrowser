// appsheet.ts: the sheet for a page that opens another app says what Android's does.
import { test } from "node:test";
import assert from "node:assert/strict";

globalThis.HTMLElement = class {};
globalThis.customElements = { define() {} };
const { setStrings } = await import("../dist/i18n.js");
const { appSpec } = await import("../dist/appsheet.js");

setStrings("en", {
  this_page_wants_to_open_an_app: "This page wants to open another app",
  cancel: "Cancel",
  open: "Open",
});

test("app_sheet_names_the_scheme_and_host", () => {
  const s = appSpec({ id: 1, scheme: "zoommtg", host: "zoom.us" });
  assert.equal(s.title, "This page wants to open another app");
  assert.equal(s.line, "zoommtg: zoom.us");
  assert.deepEqual([s.cancel, s.open], ["Cancel", "Open"]);
  assert.equal(appSpec({ id: 1, scheme: "mailto", host: "" }).line, "mailto:");
});
