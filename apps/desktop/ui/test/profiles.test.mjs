// profiles.ts: the profile menu says which profile is active, how many tabs each has, whether one
// more fits, and which may be deleted (docs/superpowers/specs/2026-12-19-profiles-design.md).
import { test } from "node:test";
import assert from "node:assert/strict";

globalThis.HTMLElement = class {};
globalThis.customElements = { define() {} };
const { setStrings } = await import("../dist/i18n.js");
const { avatarLetter, freeColor, nameOk, profileMenu, profilesHeight } = await import("../dist/profiles.js");

setStrings("en", { profile_main: "Main", tabs_count: "{1} tabs", "tabs_count.one": "{1} tab" });

const WORK = "00112233-4455-6677-8899-aabbccddeeff";
const list = (active, extra = []) => ({
  supported: true,
  active,
  max: 5,
  profiles: [{ id: "main", name: "", color: 0, tabs: 1 }, { id: WORK, name: "Work", color: 3, tabs: 4 }, ...extra],
});

test("the_active_profile_carries_the_mark", () => {
  const m = profileMenu(list(WORK));
  assert.deepEqual(m.rows.map((r) => [r.name, r.active]), [["Main", false], ["Work", true]]);
  assert.deepEqual(m.rows.map((r) => r.count), ["1 tab", "4 tabs"]);
});

test("main_has_its_translated_name_until_it_is_renamed_and_never_goes", () => {
  const m = profileMenu(list("main"));
  assert.deepEqual(m.rows.map((r) => r.canDelete), [false, true]);
  const renamed = list("main");
  renamed.profiles[0].name = "Home";
  assert.equal(profileMenu(renamed).rows[0].name, "Home");
});

test("add_goes_away_at_the_limit", () => {
  assert.equal(profileMenu(list("main")).canAdd, true);
  const more = [1, 2, 3].map((n) => ({ id: `0000000${n}-0000-4000-8000-000000000000`, name: `P${n}`, color: n, tabs: 0 }));
  assert.equal(profileMenu(list("main", more)).canAdd, false);
});

test("an_avatar_is_the_first_letter_whole", () => {
  assert.equal(avatarLetter("work"), "W");
  assert.equal(avatarLetter(" é"), "É");
  assert.equal(avatarLetter("😀 fun"), "😀");
});

test("a_new_profile_gets_the_first_colour_not_taken", () => {
  assert.equal(freeColor(list("main").profiles), 1);
  assert.equal(freeColor([0, 1, 2, 3, 4, 5].map((color) => ({ id: String(color), name: "", color, tabs: 0 }))), 0);
});

test("a_name_has_1_to_30_characters_and_only_main_may_have_none", () => {
  assert.equal(nameOk("Work", false), true);
  assert.equal(nameOk("   ", false), false);
  assert.equal(nameOk("", true), true);
  assert.equal(nameOk("😀".repeat(30), false), true);
  assert.equal(nameOk("x".repeat(31), false), false);
});

test("the_panel_grows_a_row_per_profile", () => {
  const two = profilesHeight(profileMenu(list("main")));
  const three = profilesHeight(profileMenu(list("main", [{ id: "x", name: "X", color: 2, tabs: 0 }])));
  assert.ok(three > two);
});

test("an_avatar_keeps_a_flag_or_a_family_whole", () => {
  assert.equal(avatarLetter("🇮🇩 Home"), "🇮🇩");
  assert.equal(avatarLetter("👨‍👩‍👧 Family"), "👨‍👩‍👧");
  const { Segmenter } = Intl;
  try {
    Intl.Segmenter = undefined;
    assert.equal(avatarLetter("work"), "W");
  } finally {
    Intl.Segmenter = Segmenter;
  }
});

test("return_pressed_twice_makes_one_profile", async () => {
  const { El } = await import("./dom.mjs");
  globalThis.document = { createElement: (t) => new El(t), createElementNS: (_, t) => new El(t) };
  globalThis.matchMedia = () => ({ matches: false });
  const { profileForm } = await import("../dist/profiles.js");
  const saved = [];
  const form = profileForm({ profile: null, color: 2, cancel() {}, save: (name, color) => saved.push([name, color]) });
  const field = form.all("profile-name")[0];
  const enter = () => form.on.submit({ preventDefault() {} });
  field.value = "  ";
  enter();
  assert.deepEqual(saved, []);
  assert.equal(field.attrs["aria-invalid"], "true");
  field.value = "W";
  field.on.input({});
  assert.equal(field.attrs["aria-invalid"], undefined);
  field.value = " Work ";
  enter();
  enter();
  assert.deepEqual(saved, [["Work", 2]]);
});

test("the_dots_in_the_dark_have_the_avatars_colours", async () => {
  const { El } = await import("./dom.mjs");
  globalThis.document = { createElement: (t) => new El(t), createElementNS: (_, t) => new El(t) };
  globalThis.matchMedia = () => ({ matches: true });
  const { avatar, profileForm } = await import("../dist/profiles.js");
  const { colorRow } = await import("../dist/colors.js");
  const { groupColor } = await import("../dist/groups.js");
  const form = profileForm({ profile: null, color: 2, cancel() {}, save() {} });
  const dots = form.all("ge-color");
  assert.deepEqual(dots.map((d) => d.attrs["--swatch"]), dots.map((_, color) => avatar({ name: "W", color }).attrs["--avatar"]));
  assert.deepEqual(dots.map((d) => d.attrs["--ring"]), dots.map((_, color) => groupColor(color, true)));
  // A tab group's chip is in the theme's colours, so its dots are too.
  assert.deepEqual(colorRow(0, () => {}).all("ge-color").map((d) => d.attrs["--swatch"]), dots.map((_, color) => groupColor(color, true)));
});
