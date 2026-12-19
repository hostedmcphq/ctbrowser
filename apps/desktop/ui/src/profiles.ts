// Profiles in the chrome (docs/superpowers/specs/2026-12-19-profiles-design.md): the avatar, the
// panel under the toolbar's avatar (every profile, Add, Manage), and the form with a name and a
// colour, which Settings › Profiles uses too. The app keeps and switches them (src-tauri
// profiles.rs); this file only draws and asks.
import { call } from "./ipc.js";
import { h, icon } from "./dom.js";
import { plural, t } from "./i18n.js";
import { colorRow } from "./colors.js";
import { groupColor } from "./groups.js";
import { fitOverlay, pickList, question, sheetButton, sheetField, sheetForm, sheetRow, sheetTitle, tick } from "./sheet.js";

/** The first profile: it can be renamed and recoloured, never deleted. */
export const MAIN = "main";
/** Characters in a name, as the core allows. */
export const MAX_NAME = 30;
/** The panel's width in the overlay. */
export const PROFILES_WIDTH = 300;

export interface ProfileInfo {
  id: string;
  /** Empty for Main until it is renamed. */
  name: string;
  color: number;
  tabs: number;
}

/** What `profiles_list` answers. */
export interface ProfileList {
  supported: boolean;
  active: string;
  max: number;
  profiles: ProfileInfo[];
}

export interface ProfileRow extends ProfileInfo {
  active: boolean;
  /** "4 tabs". */
  count: string;
  canDelete: boolean;
}

/** The name a profile shows. */
export function profileName(p: Pick<ProfileInfo, "name">): string {
  return p.name || t("profile_main");
}

/** The first character of `name` as a person sees it (a flag or a family stays whole), in upper
 * case. An older web engine without Intl.Segmenter gives the first code point. */
export function avatarLetter(name: string): string {
  const text = name.trim();
  const whole = typeof Intl.Segmenter === "function" ? [...new Intl.Segmenter().segment(text)][0]?.segment : undefined;
  return (whole ?? Array.from(text)[0] ?? "").toLocaleUpperCase();
}

/** The first colour no profile has, else the first of all. */
export function freeColor(profiles: Pick<ProfileInfo, "color">[]): number {
  return [0, 1, 2, 3, 4, 5].find((c) => !profiles.some((p) => p.color === c)) ?? 0;
}

/** Whether `name` can be saved: 1 to 30 characters; Main may go back to its own name. */
export function nameOk(name: string, isMain: boolean): boolean {
  const length = Array.from(name.trim()).length;
  return length <= MAX_NAME && (length > 0 || isMain);
}

/** What the panel and Settings show. */
export function profileMenu(list: ProfileList): { rows: ProfileRow[]; canAdd: boolean } {
  return {
    rows: list.profiles.map((p) => ({
      ...p,
      name: profileName(p),
      active: p.id === list.active,
      count: plural("tabs_count", p.tabs),
      canDelete: p.id !== MAIN,
    })),
    canAdd: list.profiles.length < list.max,
  };
}

/** The panel's height before it is drawn (then it fits itself): title, rows, Add, Manage. */
export function profilesHeight(menu: { rows: unknown[]; canAdd: boolean }): number {
  return 132 + 50 * menu.rows.length + (menu.canAdd ? 46 : 0);
}

/** A profile's avatar: its letter in white on its colour, the same in light and dark. */
export function avatar(p: Pick<ProfileInfo, "name" | "color">): HTMLElement {
  const disc = h("span", { class: "avatar", "aria-hidden": "true" }, avatarLetter(profileName(p)));
  // Through the style object: the chrome's CSP (style-src 'self') drops style attributes.
  disc.style.setProperty("--avatar", groupColor(p.color, false));
  return disc;
}

/**
 * Name and colour of `profile`, or of a new one (null, with `color` to start from). `save` gets a
 * name that can be saved; `remove` puts Delete profile under the colours.
 */
export function profileForm(o: {
  profile: ProfileInfo | null;
  color: number;
  cancel: () => void;
  save: (name: string, color: number) => void;
  remove?: () => void;
}): HTMLFormElement {
  const isMain = o.profile?.id === MAIN;
  let color = o.color;
  const field = h("input", {
    class: "sheet-field profile-name",
    type: "text",
    value: o.profile?.name ?? "",
    placeholder: isMain ? t("profile_main") : "",
    autocomplete: "off",
    spellcheck: "false",
    autofocus: true,
  });
  field.addEventListener("input", (e) => {
    field.classList.remove("wrong");
    field.removeAttribute("aria-invalid");
    // `maxlength` counts an emoji as two or more; the core counts characters.
    const typed = Array.from(field.value);
    if (typed.length > MAX_NAME && !(e as InputEvent).isComposing) field.value = typed.slice(0, MAX_NAME).join("");
  });
  // Return pressed twice saves once.
  let sent = false;
  return sheetForm({
    title: o.profile ? profileName(o.profile) : t("add_profile"),
    body: [
      sheetField(t("profile_name"), field),
      colorRow(color, (picked) => (color = picked), true),
      o.remove ? h("div", { class: "sheet-list" }, sheetRow("delete", t("delete_profile"), o.remove, true)) : null,
    ],
    cancel: { label: t("cancel"), run: o.cancel },
    action: o.profile ? t("save") : t("add"),
    submit: () => {
      const name = field.value.trim();
      if (sent) return;
      if (nameOk(name, isMain)) {
        sent = true;
        return o.save(name, color);
      }
      field.classList.add("wrong");
      field.setAttribute("aria-invalid", "true");
      field.focus();
    },
  });
}

/** The question before a switch that closes incognito tabs. */
export function incognitoQuestion(go: () => void, cancel: () => void): HTMLElement {
  return question({
    icon: "visibility-off",
    title: t("switch_profile"),
    lines: [t("switching_closes_incognito")],
    buttons: [
      { label: t("switch_profile"), primary: true, run: go },
      { label: t("cancel"), run: cancel },
    ],
  });
}

/** The panel in the overlay, under the avatar. */
export function renderProfiles(data: unknown, body: HTMLElement): void {
  const list = data as ProfileList;
  const menu = profileMenu(list);
  // Closed from inside: the keyboard goes back to the avatar (toolbar.ts `focusProfile`).
  const hide = (): void => void call("overlay_hide", { back: true });
  const show = (sheet: HTMLElement): void => {
    body.replaceChildren(sheet);
    fitOverlay("profiles", sheet);
    (sheet.querySelector<HTMLElement>(".sheet-field, .sheet-button.primary") ?? sheet.querySelector<HTMLElement>('[aria-checked="true"]'))?.focus();
  };
  // The chrome says it: this page goes with the panel.
  const failed = (): void => void call("overlay_send", { event: { kind: "profiles", action: "failed" } }).then(hide);
  const open = async (id: string, force: boolean): Promise<void> => {
    try {
      if (await call<boolean>("profile_switch", { id, force })) return;
    } catch {
      return failed();
    }
    show(incognitoQuestion(() => void open(id, true), hide));
  };
  const add = (): void =>
    show(
      profileForm({
        profile: null,
        color: freeColor(list.profiles),
        cancel: hide,
        save: async (name, color) => {
          try {
            await open((await call<ProfileInfo>("profile_create", { name, color })).id, false);
          } catch {
            failed();
          }
        },
      }),
    );
  const manage = sheetButton({ label: t("manage_profiles"), run: () => void call("chrome_action", { id: "profiles" }).then(hide) });
  show(
    h(
      "div",
      { class: "sheet", role: "dialog", "aria-label": t("profiles") },
      sheetTitle(t("profiles")),
      h(
        "div",
        { class: "sheet-list" },
        pickList(
          "sheet-list-group",
          t("profiles"),
          menu.rows.map((p) =>
            h(
              "button",
              { class: "sheet-row", type: "button", role: "radio", "data-profile": p.id, "aria-checked": String(p.active), onclick: () => (p.active ? hide() : void open(p.id, false)) },
              avatar(p),
              h("span", { class: "sheet-row-text" }, p.name, h("span", { class: "sheet-row-sub" }, p.count)),
              p.active ? tick() : null,
            ),
          ),
        ),
        menu.canAdd
          ? h("button", { class: "sheet-row profile-add", type: "button", onclick: add }, h("span", { class: "sheet-add" }, icon("add")), h("span", { class: "sheet-row-text" }, t("add_profile")))
          : null,
      ),
      manage,
    ),
  );
}
