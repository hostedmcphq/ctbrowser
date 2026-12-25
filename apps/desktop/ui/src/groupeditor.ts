// The group panel (P4 Task 5; Android's group sheet in TabGroups.kt): under a group's chip, its
// name field, the six colours, then New tab in group, Ungroup and Close group. Drawn in the
// overlay; the name saves as it is typed, Enter or Escape closes the panel.
import { call } from "./ipc.js";
import { h } from "./dom.js";
import { t } from "./i18n.js";
import { colorNames, colorRow } from "./colors.js";
import { fitOverlay, sheetRow } from "./sheet.js";
import type { TabGroup } from "./types.js";

/** The panel's size in the overlay. */
export const GROUP_PANEL_WIDTH = 280;
export const GROUP_PANEL_HEIGHT = 236;

/** What the overlay gets: the group, and whether the name field takes the typing (a new group). */
export interface GroupPanelData {
  group: TabGroup;
  focus: boolean;
}

/** The name a typed one saves as: trimmed, at most 60 characters; blank leaves the group unnamed. */
export function nameChange(typed: string): string {
  return Array.from(typed.trim()).slice(0, 60).join("");
}

export function renderGroupPanel(data: unknown, body: HTMLElement): void {
  const { group, focus } = data as GroupPanelData;
  const id = group.id;
  // A row's command answers late on a slow machine: by then this panel may have gone and another
  // opened, which stays.
  const close = () => {
    if (panel.isConnected) void call("overlay_hide");
  };

  const field = h("input", {
    class: "sheet-field ge-field",
    type: "text",
    value: group.title,
    placeholder: t("name_this_group"),
    "aria-label": t("group_name"),
    maxlength: "60",
    autocomplete: "off",
    spellcheck: "false",
  });
  field.addEventListener("input", () => void call("group_update", { id, title: nameChange(field.value) }));
  field.addEventListener("keydown", (e) => {
    if (e.key === "Enter") {
      e.preventDefault();
      close();
    }
  });

  const row = (name: string, glyph: string, cls: string, command: string): HTMLElement => {
    const button = sheetRow(glyph, name, () => void call(command, { id }).then(close));
    button.classList.add(cls);
    return button;
  };

  const panel = h(
    "div",
    { class: "sheet", role: "dialog", "aria-label": group.title || t("tab_group_x", colorNames()[group.color] ?? "") },
    field,
    colorRow(group.color, (color) => void call("group_update", { id, color })),
    h(
      "div",
      { class: "sheet-list" },
      row(t("new_tab_in_group"), "add", "ge-new-tab", "group_new_tab"),
      row(t("ungroup"), "tab", "ge-ungroup", "group_ungroup"),
      row(t("close_group"), "close", "ge-close", "group_close"),
    ),
  );
  body.append(panel);
  fitOverlay("group", panel);
  // At once, not on the next frame: a hidden window draws no frames.
  if (focus) field.focus();
}
