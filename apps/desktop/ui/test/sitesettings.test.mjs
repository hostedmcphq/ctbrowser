// sitesettings.ts: what a changed site's line says, each permission's label, and which
// permissions desktop shows (Android SiteSettings.kt summary, label, defaultLabel).
import { test } from "node:test";
import assert from "node:assert/strict";

const { setStrings } = await import("../dist/i18n.js");
const { PERMISSIONS, summary, stateLabel, shown, agentChoice } = await import("../dist/sitesettings.js");

setStrings("en", {
  ads_allowed: "Ads allowed",
  x_allowed: "{1} allowed",
  x_blocked: "{1} blocked",
  javascript: "JavaScript",
  camera: "Camera",
  location: "Location",
});

const site = (over) => ({
  host: "news.example",
  adblock: true,
  user_agent: "",
  javascript: "Default",
  popups: "Default",
  third_party_cookies: "Default",
  sound: "Default",
  camera: "Default",
  microphone: "Default",
  location: "Default",
  protected_media: "Default",
  images: "Default",
  ...over,
});

test("a_site_s_summary_names_what_differs_from_the_defaults", () => {
  const changed = site({ adblock: false, javascript: "Block", camera: "Allow" });
  assert.equal(summary(changed, "linux"), "Ads allowed, JavaScript blocked, Camera allowed");
  assert.equal(summary(site({}), "linux"), "");
});

test("a_summary_leaves_out_what_desktop_does_not_show", () => {
  const changed = site({ third_party_cookies: "Block", protected_media: "Allow", location: "Block" });
  assert.equal(summary(changed, "macos"), "");
  assert.equal(summary(changed, "windows"), "Location blocked");
});

test("a_default_s_label_follows_the_setting_for_all_sites", () => {
  const settings = { javascript: true, popups: false, sound: true, images: "always" };
  assert.equal(stateLabel("Camera", "Default", settings), "ask_default");
  assert.equal(stateLabel("Javascript", "Default", settings), "allowed_default");
  assert.equal(stateLabel("Popups", "Default", settings), "blocked_default");
  assert.equal(stateLabel("Images", "Default", settings), "allowed_default");
  assert.equal(stateLabel("Images", "Default", { ...settings, images: "wifi" }), "only_on_wi_fi_default");
  assert.equal(stateLabel("Images", "Default", { ...settings, images: "never" }), "blocked_default");
  // The data saver goes before the images setting, as in the core (app/sites.rs `effective`).
  assert.equal(stateLabel("Images", "Default", { ...settings, data_saver: "off" }), "allowed_default");
  assert.equal(stateLabel("Images", "Default", { ...settings, data_saver: "mobile" }), "only_on_wi_fi_default");
  assert.equal(stateLabel("Images", "Default", { ...settings, data_saver: "always" }), "blocked_default");
  assert.equal(stateLabel("Images", "Default", { ...settings, images: "never", data_saver: "mobile" }), "blocked_default");
  assert.equal(stateLabel("Sound", "Allow", settings), "allowed");
  assert.equal(stateLabel("Sound", "Block", settings), "blocked");
});

test("desktop_shows_only_what_it_enforces", () => {
  for (const os of ["macos", "linux", "windows"]) {
    assert.equal(shown("ThirdPartyCookies", os), false);
    assert.equal(shown("ProtectedMedia", os), false);
    assert.equal(shown("Javascript", os), true);
  }
  assert.equal(shown("Location", "macos"), false);
  assert.equal(shown("Location", "linux"), true);
  assert.deepEqual(
    PERMISSIONS.map((p) => p.name),
    ["Javascript", "Popups", "Sound", "Camera", "Microphone", "Location", "Images"],
  );
});

test("a_stored_desktop_agent_shows_as_the_default", () => {
  assert.equal(agentChoice(""), "");
  assert.equal(agentChoice("desktop"), "");
  assert.equal(agentChoice("iphone"), "iphone");
  assert.equal(agentChoice("custom:Mozilla/5.0 (X)"), "custom");
});
