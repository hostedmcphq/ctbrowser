// Ad blocking › My scripts (Android MyScriptsScreen, docs/superpowers/specs/2026-12-19-five-features-design.md §5):
// the person's own scripts, each on the sites its header names and never in incognito tabs.
import { core, CoreError } from "../ipc.js";
import { h } from "../dom.js";
import { t } from "../i18n.js";
import { card, note, notify, page, redraw, row } from "./kit.js";

interface UserScript {
  id: number;
  name: string;
  matches: string[];
  enabled: boolean;
  source: string;
}

/** The core's limit (`user_scripts::MAX_SOURCE`). */
export const SCRIPT_MAX = 1_048_576;

export const TEMPLATE =
  "// ==UserScript==\n// @name        New script\n// @match       https://example.com/*\n// @run-at      document-end\n// ==/UserScript==\n\n";

/** The string a refused save shows, from the core's InvalidInput message. */
export function refusal(message: string): "script_too_large" | "script_bad_match" | "script_needs_match" {
  if (message.includes("1 MB")) return "script_too_large";
  return message.includes("not a valid pattern") ? "script_bad_match" : "script_needs_match";
}

/** Undo after a delete: the stored text (not unsaved edits) with its switch as it was. */
export function undoArgs(script: UserScript): { source: string; enabled: boolean } {
  return { source: script.source, enabled: script.enabled };
}

/** A file small enough for the core. */
export function fits(bytes: number): boolean {
  return bytes <= SCRIPT_MAX;
}

/** A row's second line: the sites of its header. */
export function sites(script: Pick<UserScript, "matches">): string {
  return script.matches.join(", ");
}

export async function myScripts(host: HTMLElement, back: string): Promise<void> {
  const scripts = await core<UserScript[]>("scripts.list");
  let editing: UserScript | null = null;
  const heading = h("h2", { class: "section-title" }, t("add_script"));
  const field = h("textarea", { class: "field", rows: "16", spellcheck: "false", "aria-label": t("add_script") });
  field.value = TEMPLATE;
  const remove = h("button", { class: "button", type: "button", hidden: true, onclick: () => void drop() }, t("delete"));
  const edit = (script: UserScript | null, source = script?.source ?? TEMPLATE): void => {
    editing = script;
    field.value = source;
    heading.textContent = script ? t("edit_script") : t("add_script");
    field.setAttribute("aria-label", heading.textContent);
    remove.hidden = !script;
    field.focus();
  };
  const save = async (): Promise<void> => {
    try {
      await core("scripts.save", editing ? { id: editing.id, source: field.value } : { source: field.value });
      notify(t("saved"));
      redraw();
    } catch (error) {
      if (error instanceof CoreError && error.kind === "InvalidInput") {
        const why = refusal(error.message);
        notify(why === "script_too_large" ? t("script_too_large") : why === "script_bad_match" ? t("script_bad_match") : t("script_needs_match"));
      }
      else notify(String(error));
    }
  };
  const drop = async (): Promise<void> => {
    if (!editing) return;
    const restore = undoArgs(editing);
    await core("scripts.delete", { id: editing.id });
    redraw();
    notify(t("script_deleted"), { label: t("undo"), run: () => void core("scripts.save", restore).then(redraw) });
  };
  // A .user.js file opens in the editor; nothing is stored until Save.
  const file = h("input", { type: "file", accept: ".js,text/javascript", hidden: true });
  file.addEventListener("change", () => {
    const picked = file.files?.[0];
    file.value = "";
    if (!picked) return;
    if (!fits(picked.size)) return notify(t("script_too_large"));
    picked.text().then((text) => edit(null, text), () => notify(t("could_not_read_the_file")));
  });
  const list = scripts.length
    ? card(
        ...scripts.map((s) =>
          row({
            icon: "code",
            title: s.name,
            subtitle: sites(s),
            checked: s.enabled,
            onSwitch: (on) => void core("scripts.setEnabled", { id: s.id, enabled: on }),
            actions: [h("button", { class: "button", type: "button", onclick: () => edit(s) }, t("edit_script"))],
          }),
        ),
      )
    : note(t("no_scripts_yet"));
  const body = page(t("my_scripts"), back);
  body.append(
    note(t("scripts_note")),
    list,
    h(
      "div",
      { class: "screen-tools" },
      h("button", { class: "button", type: "button", onclick: () => edit(null) }, t("add_script")),
      h("button", { class: "button", type: "button", onclick: () => file.click() }, t("import_user_js")),
      file,
    ),
    heading,
    h("div", { class: "editor" }, field),
    h("div", { class: "screen-tools" }, remove, h("span", { class: "spacer" }), h("button", { class: "button primary", type: "button", onclick: () => void save() }, t("save"))),
  );
  host.append(body);
}
