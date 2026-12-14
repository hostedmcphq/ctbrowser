// permission.ts: the camera, microphone and location sheet says what Android's does.
import { test } from "node:test";
import assert from "node:assert/strict";

globalThis.HTMLElement = class {};
globalThis.customElements = { define() {} };
const { setStrings } = await import("../dist/i18n.js");
const { permissionSpec } = await import("../dist/permission.js");

setStrings("en", {
  x_wants_to_use_y: "{1} wants to use {2}",
  your_camera: "your camera",
  your_microphone: "your microphone",
  your_camera_and_microphone: "your camera and microphone",
  your_location: "your location",
  you_can_change_this_in_site_settings: "You can change this later in Site settings.",
  incognito_answer_not_saved: "In incognito your answer is not saved.",
  block: "Block",
  allow: "Allow",
});

test("permission_sheet_names_the_site_and_what_it_wants", () => {
  const s = permissionSpec({ id: 1, site: "meet.example", wanted: "camera_and_microphone", incognito: false });
  assert.equal(s.title, "meet.example wants to use your camera and microphone");
  assert.equal(s.note, "You can change this later in Site settings.");
  assert.deepEqual([s.block, s.allow], ["Block", "Allow"]);
  assert.equal(permissionSpec({ id: 1, site: "a", wanted: "camera", incognito: false }).title, "a wants to use your camera");
  assert.equal(permissionSpec({ id: 1, site: "a", wanted: "microphone", incognito: false }).title, "a wants to use your microphone");
  assert.equal(permissionSpec({ id: 1, site: "a", wanted: "location", incognito: false }).title, "a wants to use your location");
});

test("permission_sheet_in_incognito_says_the_answer_is_not_saved", () => {
  const s = permissionSpec({ id: 1, site: "a", wanted: "camera", incognito: true });
  assert.equal(s.note, "In incognito your answer is not saved.");
});
