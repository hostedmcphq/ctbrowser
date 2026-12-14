// i18n: the chrome's text from ui/i18n/<locale>.json (tool/make_desktop_strings.py).
import { test } from "node:test";
import assert from "node:assert/strict";

const { setStrings, t, plural, lang } = await import("../dist/i18n.js");

test("t_fills_numbered_places", () => {
  setStrings("en", { x_of_y: "{1} of {2}" });
  assert.equal(t("x_of_y", "a", 3), "a of 3");
  assert.equal(lang(), "en");
});

test("t_of_an_unknown_key_is_the_key", () => {
  setStrings("en", {});
  assert.equal(t("missing_key"), "missing_key");
});

test("plural_picks_the_category_and_puts_n_first", () => {
  setStrings("en", { ads: "{1} ads", "ads.one": "{1} ad" });
  assert.equal(plural("ads", 1), "1 ad");
  assert.equal(plural("ads", 4), "4 ads");
});

test("plural_falls_back_to_other_when_the_category_is_missing", () => {
  setStrings("ru", { ads: "{1} x" });
  assert.equal(plural("ads", 3), "3 x");
});

test("plural_args_replace_n", () => {
  setStrings("en", { ads: "{1} ads here", "ads.one": "{1} ad here" });
  assert.equal(plural("ads", 1, "1.0"), "1.0 ad here");
});
