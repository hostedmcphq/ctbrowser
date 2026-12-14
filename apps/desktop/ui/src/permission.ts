// The camera, microphone and location sheet (docs/superpowers/plans/2026-12-09-desktop-p2-page.md,
// Task 7; Android PermissionBroker): Block or Allow for the site, drawn in the overlay under the
// omnibox. The answer goes to the waiting request (`prompt_answer`); anything that closes the
// overlay answers it as dismissed, which refuses this once without saving (src-tauri/src/prompts.rs).
import { call } from "./ipc.js";
import { h } from "./dom.js";
import { t } from "./i18n.js";

/** src-tauri `prompts::ask_permission` data for kind `permission`, with the request's id. */
export interface PermissionData {
  id: number;
  site: string;
  wanted: "camera_and_microphone" | "camera" | "microphone" | "location";
  incognito: boolean;
}

export interface PermissionSpec {
  title: string;
  note: string;
  block: string;
  allow: string;
}

function wantedText(w: PermissionData["wanted"]): string {
  switch (w) {
    case "camera_and_microphone":
      return t("your_camera_and_microphone");
    case "camera":
      return t("your_camera");
    case "microphone":
      return t("your_microphone");
    default:
      return t("your_location");
  }
}

/** What the sheet says (Android: the site and what it wants; whether the answer is kept). */
export function permissionSpec(d: PermissionData): PermissionSpec {
  return {
    title: t("x_wants_to_use_y", d.site, wantedText(d.wanted)),
    note: d.incognito ? t("incognito_answer_not_saved") : t("you_can_change_this_in_site_settings"),
    block: t("block"),
    allow: t("allow"),
  };
}

/** The sheet's height in the overlay (a long site name takes the title to two lines). */
export const PERMISSION_HEIGHT = 190;

export function renderPermission(data: unknown, body: HTMLElement): void {
  const d = data as PermissionData;
  const s = permissionSpec(d);
  const answer = (allow: boolean) => async () => {
    await call("prompt_answer", { id: d.id, value: allow }).catch(() => {});
    void call("overlay_hide");
  };
  // Block holds the focus: Enter never turns a camera on by accident.
  const block = h("button", { class: "sheet-button", type: "button", onclick: answer(false) }, s.block);
  body.append(
    h("div", { class: "sheet", role: "dialog", "aria-label": s.title },
      h("h2", { class: "sheet-title" }, s.title),
      h("p", { class: "sheet-line" }, s.note),
      h("div", { class: "sheet-actions" },
        block,
        h("button", { class: "sheet-button primary", type: "button", onclick: answer(true) }, s.allow),
      ),
    ),
  );
  block.focus();
}
