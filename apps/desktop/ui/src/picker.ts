// Block element (docs/superpowers/plans/2026-12-09-desktop-p3-privacy.md, Task 7; Android
// ElementPicker): the panel under the page while the person picks a part of it. The picker runs
// in the page; src-tauri/src/picker.rs checks its token and sends the pick here as `picker`.
import { call } from "./ipc.js";
import { h } from "./dom.js";
import { t } from "./i18n.js";
import { digits } from "./format.js";

/** src-tauri `picker` overlay data: the tab, and the pick so far (empty before one). */
export interface PickerData {
  id: number;
  selector: string;
  count: number;
}

export interface PickerSpec {
  /** The selector once picked, else the hint. */
  line: string;
  /** The line is a selector (monospace), not the hint. */
  code: boolean;
  matches: string;
  smaller: string;
  larger: string;
  cancel: string;
  block: string;
  /** Smaller, Larger and Block work only once something is picked. */
  picked: boolean;
}

type Translate = (key: string, ...args: (string | number)[]) => string;

/** What the panel says for `selector` (empty before a pick) with `count` matches. */
export function spec(selector: string, count: number, t: Translate): PickerSpec {
  const picked = selector !== "";
  return {
    line: picked ? selector : t("tap_the_part_to_block"),
    code: picked,
    matches: picked ? t("matches_x", digits(count)) : "",
    smaller: t("smaller"),
    larger: t("larger"),
    cancel: t("cancel"),
    block: t("block"),
    picked,
  };
}

/** The panel draws a pick again (`picker` event); null while no panel shows. */
let redraw: ((selector: string, count: number) => void) | null = null;
/** The tab the panel is for. */
let current = -1;

/** The app's `picker` event: the pick the page sent, for tab `id`. */
export function pickerEvent(p: PickerData): void {
  if (redraw && current === p.id) redraw(p.selector, p.count);
}

/** The panel under the page: the pick, Smaller, Larger, Cancel and Block. */
export function renderPicker(data: unknown, body: HTMLElement): void {
  const d = data as PickerData;
  const step = (how: string) => () => void call("picker_step", { id: d.id, how }).catch(() => {});
  const line = h("p", { class: "picker-line" });
  const matches = h("p", { class: "picker-matches" });
  const smaller = h("button", { class: "sheet-button", type: "button", onclick: step("smaller") });
  const larger = h("button", { class: "sheet-button", type: "button", onclick: step("larger") });
  const cancel = h("button", { class: "sheet-button", type: "button", onclick: () => void call("picker_stop", { id: d.id }).catch(() => {}) });
  const block = h("button", { class: "sheet-button primary", type: "button", onclick: () => void call("picker_block", { id: d.id }).catch(() => {}) });
  const draw = (selector: string, count: number) => {
    const s = spec(selector, count, t);
    line.textContent = s.line;
    line.title = s.code ? s.line : "";
    line.classList.toggle("code", s.code);
    matches.textContent = s.matches;
    matches.hidden = !s.picked;
    smaller.textContent = s.smaller;
    larger.textContent = s.larger;
    cancel.textContent = s.cancel;
    block.textContent = s.block;
    for (const b of [smaller, larger, block]) b.disabled = !s.picked;
  };
  draw(d.selector, d.count);
  current = d.id;
  redraw = draw;
  body.append(
    h("div", { class: "picker", role: "region", "aria-label": t("block_element") },
      line,
      matches,
      h("div", { class: "picker-actions" }, smaller, larger, h("span", { class: "picker-gap" }), cancel, block),
    ),
  );
}
