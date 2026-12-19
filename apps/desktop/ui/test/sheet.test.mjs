// sheet.ts: the one look of every dialog and small overlay sheet (DESIGN.md, "Lembar bawah"): a
// question has its icon on a disc and full-width buttons with the action on top, a form has Cancel
// and the action side by side, a list fills the picked row and ticks it.
import { test } from "node:test";
import assert from "node:assert/strict";
import { El } from "./dom.mjs";

globalThis.document = { createElement: (t) => new El(t), createElementNS: (_, t) => new El(t) };
const { adopt, optionList, question, sheetForm, sheetLine } = await import("../dist/sheet.js");

test("a_question_puts_the_action_over_cancel", () => {
  let said = "";
  const q = question({
    icon: "delete", alert: true, title: "Delete?", lines: ["For good."],
    buttons: [{ label: "Delete", primary: true, run: () => (said = "yes") }, { label: "Cancel", run: () => (said = "no") }],
  });
  assert.equal(q.attrs.role, "dialog");
  assert.equal(q.attrs["aria-label"], "Delete?");
  assert.equal(q.all("sheet-disc")[0].className, "sheet-disc alert");
  assert.deepEqual(q.all("sheet-actions")[0].children.map((b) => b.text), ["Delete", "Cancel"]);
  assert.ok(q.all("sheet-actions")[0].className.includes("stacked"));
  assert.equal(q.all("sheet-button")[0].className, "sheet-button primary alert");
  q.all("sheet-button")[1].on.click();
  assert.equal(said, "no");
});

test("a_form_puts_cancel_beside_its_action_which_submits", () => {
  const f = sheetForm({ title: "Name", body: [], cancel: { label: "Cancel", run() {} }, action: "Save", submit() {} });
  assert.equal(f.tag, "form");
  const actions = f.all("sheet-actions")[0];
  assert.ok(!actions.className.includes("stacked"));
  assert.deepEqual(actions.children.map((b) => [b.text, b.attrs.type]), [["Cancel", "button"], ["Save", "submit"]]);
});

test("a_list_ticks_the_picked_row_only", () => {
  const l = optionList("Move to", [["1", "One"], ["2", "Two"]], "2", () => {});
  const rows = l.all("sheet-row");
  assert.deepEqual(rows.map((r) => r.attrs["aria-checked"]), ["false", "true"]);
  assert.deepEqual(rows.map((r) => r.all("sheet-tick").length), [0, 1]);
});

test("a_question_is_described_by_its_lines", () => {
  const q = question({ icon: "delete", title: "Delete?", lines: ["For good.", "Files stay."], buttons: [] });
  const ids = q.all("sheet-line").map((l) => l.attrs.id);
  assert.equal(new Set(ids).size, 2);
  assert.equal(q.attrs["aria-describedby"], ids.join(" "));
  const f = sheetForm({ title: "Sign in", body: [sheetLine("example.com")], cancel: null, action: "Sign in", submit() {} });
  assert.equal(f.attrs["aria-describedby"], f.all("sheet-line")[0].attrs.id);
});

test("a_native_dialog_is_the_only_dialog_and_has_the_name", () => {
  const box = new El("dialog");
  const q = question({ icon: "delete", title: "Delete?", lines: ["For good."], buttons: [] });
  adopt(box, q);
  assert.equal(q.attrs.role, undefined);
  assert.equal(q.attrs["aria-label"], undefined);
  assert.equal(box.attrs["aria-label"], "Delete?");
  assert.equal(box.attrs["aria-describedby"], q.all("sheet-line")[0].attrs.id);
});

test("tab_reaches_the_picked_row_and_arrows_walk", () => {
  const l = optionList("Move to", [["1", "One"], ["2", "Two"], ["3", "Three"]], "2", () => {});
  const rows = l.all("sheet-row");
  const tabs = () => rows.map((r) => r.attrs.tabindex);
  assert.deepEqual(tabs(), ["-1", "0", "-1"]);
  const key = (name) => l.on.keydown({ key: name, target: El.focused, preventDefault() {} });
  rows[1].focus();
  key("ArrowDown");
  assert.equal(El.focused, rows[2]);
  assert.deepEqual(tabs(), ["-1", "-1", "0"]);
  key("ArrowDown");
  assert.equal(El.focused, rows[0], "round");
  key("ArrowUp");
  assert.equal(El.focused, rows[2]);
  key("a");
  assert.equal(El.focused, rows[2]);
});
