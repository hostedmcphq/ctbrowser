// The parts every screen is built from (docs/superpowers/plans/2026-12-09-desktop-screens.md, Task 2),
// after the Android screens' SettingsTile, ListScreen and sheets: a page with its title, cards of
// rows, notes, and three modal dialogs (choose one, type something, confirm). Text goes in as text
// nodes (dom.ts h()), so titles and addresses from pages cannot add markup.
import { call, listen } from "../ipc.js";
import { h, icon } from "../dom.js";
import { t } from "../i18n.js";
import { adopt, optionList, question, sheetActions, sheetButton, sheetField, sheetForm, sheetTitle } from "../sheet.js";
import { fillSidebar, type Place, type ShellParts, type SidebarItem } from "./shell.js";

let activeTab = 0;
let notifier: (text: string, action?: { label: string; run: () => void }) => void = () => {};

/** The tab the screen is in (screen.ts sets it before drawing). */
export function setActiveTab(id: number): void {
  activeTab = id;
}

export function activeTabId(): number {
  return activeTab;
}

/** The system the app runs on, from the chrome's own User-Agent. */
export function os(): "macos" | "windows" | "linux" {
  const agent = navigator.userAgent;
  return /Mac/.test(agent) ? "macos" : /Windows/.test(agent) ? "windows" : "linux";
}

let leaving: (() => void)[] = [];

/** Runs `fn` once when the person leaves the current screen page (Android's onClosed). */
export function onLeave(fn: () => void): void {
  leaving.push(fn);
}

/** The current page goes (screen.ts): its onLeave hooks run. */
export function left(): void {
  const hooks = leaving;
  leaving = [];
  for (const fn of hooks) fn();
}

/** The profile on show, by id; what a screen kept of it goes when another one opens. */
let profile = "";
const kept: (() => void)[] = [];

export function shownProfile(): string {
  return profile;
}

/** `forget` runs when another profile opens: a search or a filter kept while the app runs is of the
 * profile it was typed in. */
export function onOtherProfile(forget: () => void): void {
  kept.push(forget);
}

/** Profile `id` is on show; true when that is another one than before. */
export function showProfile(id: string): boolean {
  const other = profile !== "" && profile !== id;
  profile = id;
  if (other) for (const forget of kept) forget();
  return other;
}

let redrawer: () => void = () => {};

/** How the current screen draws itself again (screen.ts). */
export function setRedraw(fn: () => void): void {
  redrawer = fn;
}

/** Draws the current screen again, keeping where it is scrolled (after a change). */
export function redraw(): void {
  redrawer();
}

/** How screens show a short message: the toolbar's note (main.ts). */
let omnibox: (text: string) => void = () => {};

/** The toolbar takes what the new tab page's search box got (main.ts). */
export function setOmnibox(fn: typeof omnibox): void {
  omnibox = fn;
}

/** Moves `text` to the omnibox, which carries on with it. */
export function typeInOmnibox(text: string): void {
  omnibox(text);
}

export function setNotifier(fn: typeof notifier): void {
  notifier = fn;
}

export function notify(text: string, action?: { label: string; run: () => void }): void {
  notifier(text, action);
}

/** Goes to `url` (a screen or a page) in the screen's tab. */
export function go(url: string): void {
  void call("tab_navigate", { id: activeTab, input: url });
}

/** The shell the screen is drawn in now (screen.ts sets it before the renderer runs). */
let shell: { parts: ShellParts | null; place: Place } = { parts: null, place: { shell: "none", item: null } };

export function setShell(parts: ShellParts | null, place: Place): void {
  shell = { parts, place };
}

/** Where the current screen is: its shell and sidebar item. */
export function currentPlace(): Place {
  return shell.place;
}

/**
 * The header's search box (a pill, DESIGN.md: search fields). `onInput` gets every change; the ×
 * and Escape empty it. Without a shell (tests) the box is made but not shown.
 */
export function headerSearch(o: { placeholder: string; value: string; onInput: (q: string) => void }): HTMLInputElement {
  const input = h("input", {
    class: "search-input",
    type: "text",
    role: "searchbox",
    spellcheck: "false",
    autocomplete: "off",
    "aria-label": o.placeholder,
    placeholder: o.placeholder,
  });
  input.value = o.value;
  const clear = h(
    "button",
    { class: "icon-button search-clear", type: "button", "aria-label": t("clear_search"), title: t("clear_search"), hidden: !o.value },
    icon("close"),
  );
  const changed = (): void => {
    clear.hidden = !input.value;
    o.onInput(input.value);
  };
  input.addEventListener("input", changed);
  input.addEventListener("keydown", (e) => {
    if (e.key === "Escape" && input.value) {
      e.stopPropagation();
      input.value = "";
      changed();
    }
  });
  clear.addEventListener("click", () => {
    input.value = "";
    changed();
    input.focus();
  });
  shell.parts?.search.replaceChildren(h("div", { class: "search-pill" }, icon("search"), input, clear));
  return input;
}

/**
 * A header search's `onInput`: `keep` gets every key at once, so a redraw that comes while the
 * filter waits draws the box with all of it; `apply` runs once typing pauses for `wait` ms.
 */
export function typedSearch(keep: (q: string) => void, apply: () => void, wait: number): (q: string) => void {
  let timer: ReturnType<typeof setTimeout> | undefined;
  return (q) => {
    keep(q);
    clearTimeout(timer);
    timer = setTimeout(apply, wait);
  };
}

/** Buttons at the header's end (Bookmarks' ⋮). */
export function setHeaderActions(...nodes: Node[]): void {
  shell.parts?.actions.replaceChildren(...nodes);
}

/** The sidebar's items, when the screen knows them only after it loads (Bookmarks' folders). */
export function setSidebarItems(items: SidebarItem[], current: string | null): void {
  if (shell.parts?.sidebar) fillSidebar(shell.parts.sidebar, items, current, go);
}

/** Marks no sidebar item, or `id`, as the current one (Settings while a search shows). */
export function setSidebarCurrent(id: string | null): void {
  for (const item of shell.parts?.sidebar?.querySelectorAll<HTMLElement>(".shell-item") ?? []) item.removeAttribute("aria-current");
  if (id === null) return;
  const items = sidebarIndex();
  items.get(id)?.setAttribute("aria-current", "page");
}

function sidebarIndex(): Map<string, HTMLElement> {
  const found = new Map<string, HTMLElement>();
  for (const item of shell.parts?.sidebar?.querySelectorAll<HTMLElement>(".shell-item[data-id]") ?? []) found.set(item.dataset.id as string, item);
  return found;
}

/** What sits at the sidebar's foot (Settings: the default browser box), or nothing. */
export function setSidebarFoot(node: Node | null): void {
  shell.parts?.foot?.replaceChildren(...(node ? [node] : []));
}

/** A page without its own heading, for a shell whose header name is the h1 (Downloads, Privacy report). */
export function plainPage(): HTMLElement {
  return h("section", { class: "screen-page" });
}

/** A screen page: its title as the heading and, on a sub-page, Back to `back`. */
export function page(title: string, back?: string): HTMLElement {
  const heading = h("h1", { tabindex: "-1" }, title);
  const top = h(
    "header",
    { class: "screen-top" },
    back
      ? h("button", { class: "icon-button", type: "button", "aria-label": t("back"), title: t("back"), onclick: () => go(back) }, icon("arrow-back"))
      : null,
    heading,
  );
  return h("section", { class: "screen-page" }, top);
}

export function card(...rows: (Node | null | false)[]): HTMLElement {
  return h("div", { class: "card" }, ...rows);
}

export function note(text: string): HTMLElement {
  return h("p", { class: "screen-note" }, text);
}

export interface RowOptions {
  icon?: string;
  /** In the icon's place: a profile's avatar. */
  lead?: Node;
  title: string;
  subtitle?: string;
  /** Shown at the end, muted: the current choice. */
  value?: string;
  /** A switch row: the whole row turns it. */
  checked?: boolean;
  onSwitch?: (on: boolean) => void;
  onClick?: () => void;
  /** Extra buttons at the end (e.g. Remove). */
  actions?: Node[];
  /** A row that stands out (DESIGN.md accent), like Android's accent tile. */
  accent?: boolean;
  /** Greyed and not pressable (Android's `enabled = false`). */
  disabled?: boolean;
}

/** One line of a card: icon, title and subtitle, then a value, a switch or a chevron. */
export function row(o: RowOptions): HTMLElement {
  const text = h("span", { class: "row-text" }, h("span", { class: "row-title" }, o.title), o.subtitle ? h("span", { class: "row-sub" }, o.subtitle) : null);
  const lead = o.lead ?? (o.icon ? h("span", { class: "row-icon" }, icon(o.icon)) : null);
  if (o.onSwitch) {
    let on = !!o.checked;
    const knob = h("span", { class: "switch", "aria-hidden": "true" });
    const el = h("button", { class: "row", type: "button", role: "switch", "aria-checked": String(on), disabled: !!o.disabled }, lead, text, knob);
    el.addEventListener("click", () => {
      on = !on;
      el.setAttribute("aria-checked", String(on));
      o.onSwitch?.(on);
    });
    return el;
  }
  const end = o.value !== undefined ? h("span", { class: "row-value" }, o.value) : o.onClick ? h("span", { class: "row-chevron" }, icon("chevron-right")) : null;
  const main = o.onClick
    ? h("button", { class: `row${o.accent ? " accent" : ""}`, type: "button", onclick: o.onClick, disabled: !!o.disabled }, lead, text, end)
    : h("div", { class: `row${o.accent ? " accent" : ""}` }, lead, text, end);
  if (!o.actions?.length) return main;
  return h("div", { class: "row-wrap" }, main, h("span", { class: "row-actions" }, ...o.actions));
}

export interface SelectRowOptions {
  title: string;
  subtitle?: string;
  value: string;
  /** [id, label] in the order shown. */
  options: [string, string][];
  /** Runs once the person picks another option (`change`, never on focus or on each key). */
  onChange: (value: string) => void | Promise<void>;
  disabled?: boolean;
  /** Drawn before the choice: the chosen search engine's mark. */
  mark?: Element;
}

/** A row with the system's own dropdown at its end. */
export function selectRow(o: SelectRowOptions): HTMLElement {
  const select = h("select", { class: "select", "aria-label": o.title, disabled: !!o.disabled });
  for (const [id, label] of o.options) select.append(h("option", { value: id }, label));
  select.value = o.value;
  select.addEventListener("change", () => void o.onChange(select.value));
  const text = h("span", { class: "row-text" }, h("span", { class: "row-title" }, o.title), o.subtitle ? h("span", { class: "row-sub" }, o.subtitle) : null);
  return h("div", { class: "row select-row" }, text, o.mark ? h("span", { class: "row-mark" }, o.mark) : null, h("span", { class: "select-wrap" }, select, icon("expand-more")));
}

/** The last row menu: only its answer runs (an older menu closed without a choice never acts). */
let menuKey = "";
let menuRun: ((id: string) => void) | null = null;
let menuHeard = false;

/** A row's menu, the system's own (src-tauri menu.rs `screen_menu`); `run` gets the picked id. */
export function rowMenu(items: { id: string; label: string }[], run: (id: string) => void): void {
  if (!menuHeard) {
    menuHeard = true;
    void listen<{ key: string; id: string }>("screen-menu", (p) => {
      if (p.key !== menuKey || !menuRun) return;
      const picked = menuRun;
      menuRun = null;
      picked(p.id);
    });
  }
  menuKey = crypto.randomUUID();
  menuRun = run;
  void call("screen_menu", { key: menuKey, items });
}

/** A small icon button for a row's actions. */
export function action(name: string, label: string, run: () => void): HTMLButtonElement {
  return h("button", { class: "icon-button", type: "button", "aria-label": label, title: label, onclick: run }, icon(name));
}

/** A modal dialog; `build` fills it and gets `done` to close it with an answer. Escape gives null. */
export function dialog<T>(build: (box: HTMLDialogElement, done: (answer: T | null) => void) => void): Promise<T | null> {
  return new Promise((resolve) => {
    const box = h("dialog", { class: "sheet" });
    let answered = false;
    const done = (answer: T | null): void => {
      if (answered) return;
      answered = true;
      box.close();
      box.remove();
      resolve(answer);
    };
    box.addEventListener("cancel", (e) => {
      e.preventDefault();
      done(null);
    });
    build(box, done);
    adopt(box, box.firstElementChild as HTMLElement);
    document.body.append(box);
    box.showModal();
  });
}

/** Closes the open dialogs unanswered: another profile opened, so what they ask about is gone. */
export function closeDialogs(): void {
  for (const box of document.querySelectorAll("dialog.sheet")) box.dispatchEvent(new Event("cancel", { cancelable: true }));
}

/** One of `options` ([id, label]); the current one is marked. Null when cancelled. */
export function choose(title: string, options: [string, string][], current: string): Promise<string | null> {
  return dialog<string>((box, done) => {
    const list = optionList(title, options, current, done);
    box.append(h("div", { class: "sheet", "aria-label": title }, sheetTitle(title), list, sheetActions([sheetButton({ label: t("cancel"), run: () => done(null) })])));
    queueMicrotask(() => (list.querySelector('[aria-checked="true"]') as HTMLElement | null ?? list.querySelector("button"))?.focus());
  });
}

/** Text the person types; `action` labels the button that accepts it. Null when cancelled. */
export function prompt(title: string, o: { initial?: string; placeholder?: string; action: string; multiline?: boolean; label?: string }): Promise<string | null> {
  return dialog<string>((box, done) => {
    const field = o.multiline
      ? h("textarea", { class: "sheet-field", rows: "8", spellcheck: "false", "aria-label": o.label ?? title, placeholder: o.placeholder ?? "" })
      : h("input", { class: "sheet-field", type: "text", spellcheck: "false", autocomplete: "off", "aria-label": o.label ?? title, placeholder: o.placeholder ?? "" });
    field.value = o.initial ?? "";
    box.append(sheetForm({ title, body: [field], cancel: { label: t("cancel"), run: () => done(null) }, action: o.action, submit: () => done(field.value) }));
    queueMicrotask(() => {
      field.focus();
      if (field instanceof HTMLInputElement) field.select();
    });
  });
}

/** Several fields in one dialog (Android's edit sheet): their values, or null when cancelled. */
export function fields(title: string, list: { label: string; value: string }[], actionLabel: string): Promise<string[] | null> {
  return dialog<string[]>((box, done) => {
    const inputs = list.map((f) => {
      const input = h("input", { class: "sheet-field", type: "text", spellcheck: "false", autocomplete: "off", "aria-label": f.label, placeholder: f.label });
      input.value = f.value;
      return input;
    });
    box.append(
      sheetForm({
        title,
        body: list.map((f, i) => sheetField(f.label, inputs[i])),
        cancel: { label: t("cancel"), run: () => done(null) },
        action: actionLabel,
        submit: () => done(inputs.map((i) => i.value)),
      }),
    );
    queueMicrotask(() => inputs[0]?.focus());
  });
}

/** A long text to read (a licence), with Close. */
export async function show(title: string, text: string): Promise<void> {
  await dialog<null>((box, done) => {
    const close = sheetButton({ label: t("close"), primary: true, run: () => done(null) });
    box.classList.add("reading");
    box.append(h("div", { class: "sheet", "aria-label": title }, sheetTitle(title), h("pre", { class: "reading-text" }, text), sheetActions([close])));
    queueMicrotask(() => close.focus());
  });
}

/** Asks before something that cannot be undone; `name` is its icon, the bin unless it resets. */
export async function confirm(title: string, body: string, actionLabel: string, name = "delete"): Promise<boolean> {
  const answer = await dialog<boolean>((box, done) => {
    box.append(
      question({
        icon: name,
        alert: true,
        title,
        lines: body ? [body] : [],
        buttons: [
          { label: actionLabel, primary: true, run: () => done(true) },
          { label: t("cancel"), run: () => done(false) },
        ],
      }),
    );
    queueMicrotask(() => (box.querySelector(".sheet-button.primary") as HTMLElement).focus());
  });
  return answer === true;
}
