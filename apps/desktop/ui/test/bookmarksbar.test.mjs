// bookmarksbar.ts: bookmarks before folders, what fits before the » button, and where the bar shows
// (P1 Task 10).
import { test } from "node:test";
import assert from "node:assert/strict";

globalThis.HTMLElement = class {};
globalThis.customElements = { define() {} };
const { barOrder, fitCount, barShown, dropIndex, dropZone } = await import("../dist/bookmarksbar.js");

test("the_bar_keeps_the_saved_order", () => {
  const n = (id, is_folder, position) => ({ id, is_folder, position, url: is_folder ? null : `https://${id}.example/`, title: String(id), parent_id: null });
  assert.deepEqual(barOrder([n(3, true, 2), n(1, true, 0), n(4, false, 3), n(2, false, 1)]).map((x) => x.id), [1, 2, 3, 4]);
});

test("a_drop_gives_the_place_among_the_others", () => {
  assert.equal(dropIndex([1, 2, 3], 3, 1, false), 0, "3 before 1");
  assert.equal(dropIndex([1, 2, 3], 1, 3, true), 2, "1 after 3");
  assert.equal(dropIndex([1, 2, 3], 1, 2, false), 0, "1 before 2: where it was");
  assert.equal(dropIndex([1, 2, 3], 1, 2, true), 1, "1 after 2");
});

test("a_folder_takes_a_drop_in_its_middle", () => {
  assert.equal(dropZone(10, 0, 100, false, false), "before");
  assert.equal(dropZone(60, 0, 100, false, false), "after");
  assert.equal(dropZone(10, 0, 100, true, false), "before");
  assert.equal(dropZone(50, 0, 100, true, false), "into");
  assert.equal(dropZone(90, 0, 100, true, false), "after");
  assert.equal(dropZone(10, 0, 100, false, true), "after", "right to left: the left side is after");
});

test("items_that_do_not_fit_go_to_the_more_menu", () => {
  assert.equal(fitCount([100, 100, 100], 400, 30), 3, "all fit: no » needed");
  assert.equal(fitCount([100, 100, 100], 250, 30), 2, "two fit beside »");
  assert.equal(fitCount([100, 100, 100], 290, 30), 2);
  assert.equal(fitCount([100, 100, 100], 120, 30), 0);
  assert.equal(fitCount([], 100, 30), 0);
});

test("the_bar_shows_on_the_new_tab_page_or_when_on", () => {
  const tab = (url, incognito = false) => ({ url, incognito, problem: null });
  assert.equal(barShown(false, tab("about:blank")), true);
  assert.equal(barShown(false, tab("https://a.example/")), false);
  assert.equal(barShown(true, tab("https://a.example/")), true);
  assert.equal(barShown(false, tab("about:blank", true)), false);
  assert.equal(barShown(false, null), false);
});
