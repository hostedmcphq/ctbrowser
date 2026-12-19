// The camera, microphone and location sheet (docs/superpowers/plans/2026-12-09-desktop-p2-page.md,
// Task 7; Android PermissionBroker): Block or Allow for the site, drawn in the overlay under the
// omnibox. The answer goes to the waiting request (`prompt_answer`); anything that closes the
// overlay answers it as dismissed, which refuses this once without saving (src-tauri/src/prompts.rs).
import { call } from "./ipc.js";
import { t } from "./i18n.js";
import { fitOverlay, question } from "./sheet.js";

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

/** What is asked for, as the sheet's icon. */
const ICON: Record<PermissionData["wanted"], string> = {
  camera_and_microphone: "photo-camera",
  camera: "photo-camera",
  microphone: "mic",
  location: "location-on",
};

/** The sheet's height in the overlay before it is drawn. */
export const PERMISSION_HEIGHT = 236;

export function renderPermission(data: unknown, body: HTMLElement): void {
  const d = data as PermissionData;
  const s = permissionSpec(d);
  const answer = (allow: boolean) => async () => {
    await call("prompt_answer", { id: d.id, value: allow }).catch(() => {});
    void call("overlay_hide");
  };
  const sheet = question({
    icon: ICON[d.wanted] ?? "location-on",
    title: s.title,
    lines: [s.note],
    buttons: [
      { label: s.allow, primary: true, run: answer(true) },
      { label: s.block, run: answer(false) },
    ],
  });
  body.append(sheet);
  fitOverlay("permission", sheet);
  // Block holds the focus: Enter never turns a camera on by accident.
  (sheet.querySelector(".sheet-button:not(.primary)") as HTMLElement).focus();
}
