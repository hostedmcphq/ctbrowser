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

export function sheetLine(text: string, alert = false): HTMLElement {
  return h("p", { class: alert ? "sheet-line alert" : "sheet-line" }, text);
}

/** Buttons side by side in equal widths, or `stacked` over each other. */
export function sheetActions(buttons: HTMLElement[], stacked = false): HTMLElement {
  return h("div", { class: stacked ? "sheet-actions stacked" : "sheet-actions" }, ...buttons);
}

/** A question: its icon on a disc, the title and what it means, then the answers. */
export function question(q: { icon: string; alert?: boolean; title: string; lines: string[]; buttons: SheetButton[] }): HTMLElement {
  const buttons = q.buttons.map((b) => sheetButton({ ...b, alert: q.alert && b.primary }));
  return h(
    "div",
    { class: "sheet question", role: "dialog", "aria-label": q.title },
    h("span", { class: q.alert ? "sheet-disc alert" : "sheet-disc", "aria-hidden": "true" }, icon(q.icon)),
    sheetTitle(q.title),
    ...q.lines.map((line) => sheetLine(line)),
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

/** One of `options` ([id, label]), the `current` one filled and ticked. */
export function optionList(label: string, options: [string, string][], current: string, pick: (id: string) => void): HTMLElement {
  return h(
    "div",
    { class: "sheet-list", role: "radiogroup", "aria-label": label },
    ...options.map(([id, name]) => {
      const picked = id === current;
      return h(
        "button",
        { class: "sheet-row", type: "button", role: "radio", "aria-checked": String(picked), onclick: () => pick(id) },
        h("span", { class: "sheet-row-text" }, name),
        picked ? tick() : null,
      );
    }),
  );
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
