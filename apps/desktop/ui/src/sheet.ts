// The sheet (DESIGN.md, "Lembar bawah"): the one look of the screens' dialogs (kit.ts) and of the
// small sheets in the overlay (sign-in, permissions, another app, a bookmark, profiles), in the
// desktop's proportions (styles/sheet.css). A question is centred under its icon with full-width
// buttons, the action on top; a form has Cancel and its action side by side; a list fills and ticks
// the picked row.
import { call } from "./ipc.js";
import { h, icon } from "./dom.js";

export interface SheetButton {
  label: string;
  run: () => void;
  /** The action: filled. With `alert` it deletes or resets something. */
  primary?: boolean;
  alert?: boolean;
}

export function sheetButton(b: SheetButton): HTMLButtonElement {
  const look = `sheet-button${b.primary ? " primary" : ""}${b.alert ? " alert" : ""}`;
  return h("button", { class: look, type: "button", onclick: b.run }, b.label);
}

export function sheetTitle(text: string): HTMLElement {
  return h("h2", { class: "sheet-title" }, text);
}

let lines = 0;

export function sheetLine(text: string, alert = false): HTMLElement {
  return h("p", { class: alert ? "sheet-line alert" : "sheet-line", id: `sheet-line-${++lines}` }, text);
}

/** The ids of the lines among `nodes`, for `aria-describedby`: read out after the title. */
function described(nodes: (Node | null)[]): string | undefined {
  const own = nodes.filter((n): n is HTMLElement => !!n && "className" in n && (n as HTMLElement).className.startsWith("sheet-line"));
  return own.map((n) => n.getAttribute("id")).join(" ") || undefined;
}

/** `box`, a native dialog, shows `sheet`: it is the dialog and takes the name and the lines over. */
export function adopt(box: HTMLElement, sheet: HTMLElement): void {
  for (const name of ["aria-label", "aria-describedby"]) {
    const value = sheet.getAttribute(name);
    if (value) box.setAttribute(name, value);
    sheet.removeAttribute(name);
  }
  sheet.removeAttribute("role");
}

/** Buttons side by side in equal widths, or `stacked` over each other. */
export function sheetActions(buttons: HTMLElement[], stacked = false): HTMLElement {
  return h("div", { class: stacked ? "sheet-actions stacked" : "sheet-actions" }, ...buttons);
}

/** A question: its icon on a disc, the title and what it means, then the answers. */
export function question(q: { icon: string; alert?: boolean; title: string; lines: string[]; buttons: SheetButton[] }): HTMLElement {
  const buttons = q.buttons.map((b) => sheetButton({ ...b, alert: q.alert && b.primary }));
  const lines = q.lines.map((line) => sheetLine(line));
  return h(
    "div",
    { class: "sheet question", role: "dialog", "aria-label": q.title, "aria-describedby": described(lines) },
    h("span", { class: q.alert ? "sheet-disc alert" : "sheet-disc", "aria-hidden": "true" }, icon(q.icon)),
    sheetTitle(q.title),
    ...lines,
    sheetActions(buttons, true),
  );
}

/** A form: `body` between the title and Cancel (when it has one) beside the action, which Enter submits too. */
export function sheetForm(f: { title: string; body: (Node | null)[]; cancel: SheetButton | null; action: string; submit: () => void }): HTMLFormElement {
  return h(
    "form",
    {
      class: "sheet",
      "aria-label": f.title,
      "aria-describedby": described(f.body),
      onsubmit: (e: Event) => {
        e.preventDefault();
        f.submit();
      },
    },
    sheetTitle(f.title),
    ...f.body,
    sheetActions([...(f.cancel ? [sheetButton(f.cancel)] : []), h("button", { class: "sheet-button primary", type: "submit" }, f.action)]),
  );
}

/** A labelled field of a form. */
export function sheetField(label: string, input: HTMLElement): HTMLElement {
  return h("label", { class: "sheet-label" }, label, input);
}

/** A row that does something (Delete profile), in `alert` when it deletes. */
export function sheetRow(name: string, label: string, run: () => void, alert = false): HTMLButtonElement {
  return h("button", { class: alert ? "sheet-row alert" : "sheet-row", type: "button", onclick: run }, icon(name), h("span", { class: "sheet-row-text" }, label));
}

/** The tick of a picked row: a check on the accent disc. */
export function tick(): HTMLElement {
  return h("span", { class: "sheet-tick", "aria-hidden": "true" }, icon("check"));
}

const STEPS: Record<string, number> = { ArrowDown: 1, ArrowRight: 1, ArrowUp: -1, ArrowLeft: -1 };

/** A list to pick one row from, named `label`: Tab reaches the picked row, the arrow keys walk the
 * others, and only Return, Space or a click picks (picking closes the sheet). */
export function pickList(cls: string, label: string, rows: HTMLElement[]): HTMLElement {
  const reach = (row: HTMLElement): void => {
    for (const r of rows) r.setAttribute("tabindex", r === row ? "0" : "-1");
  };
  reach(rows.find((r) => r.getAttribute("aria-checked") === "true") ?? rows[0]);
  return h(
    "div",
    {
      class: cls,
      role: "radiogroup",
      "aria-label": label,
      onkeydown: (e: KeyboardEvent) => {
        const at = rows.indexOf(e.target as HTMLElement);
        const step = STEPS[e.key];
        if (at < 0 || !step) return;
        e.preventDefault();
        const next = rows[(at + step + rows.length) % rows.length];
        reach(next);
        next.focus();
      },
    },
    ...rows,
  );
}

/** One of `options` ([id, label]), the `current` one filled and ticked. */
export function optionList(label: string, options: [string, string][], current: string, pick: (id: string) => void): HTMLElement {
  const rows = options.map(([id, name]) => {
    const picked = id === current;
    return h(
      "button",
      { class: "sheet-row", type: "button", role: "radio", "aria-checked": String(picked), onclick: () => pick(id) },
      h("span", { class: "sheet-row-text" }, name),
      picked ? tick() : null,
    );
  });
  return pickList("sheet-list", label, rows);
}

/** The overlay takes the height of `sheet`, drawn for `kind` (now, and once the font is in). */
export function fitOverlay(kind: string, sheet: HTMLElement): void {
  let last = 0;
  const fit = (): void => {
    if (!sheet.isConnected) return;
    // The body's line around it: 1 px above and below.
    const height = Math.ceil(sheet.getBoundingClientRect().height) + 2;
    if (height === last) return;
    last = height;
    void call("overlay_fit", { kind, height }).catch(() => {});
  };
  fit();
  void Promise.all([document.fonts.load("13px Atkinson"), document.fonts.load("600 13px Atkinson")]).then(fit, () => {});
}
