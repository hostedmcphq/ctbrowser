// The sheet for a page that opens another app by itself (docs/superpowers/plans/
// 2026-12-09-desktop-p2-page.md, Task 8; Android: this page wants to open another app). Drawn in
// the overlay under the omnibox; Open answers the waiting request (`prompt_answer`), Cancel or
// anything that closes the overlay opens nothing (src-tauri/src/apps.rs).
import { call } from "./ipc.js";
import { t } from "./i18n.js";
import { fitOverlay, question } from "./sheet.js";

/** src-tauri `apps::open` data for kind `app`, with the request's id. */
export interface AppData {
  id: number;
  scheme: string;
  host: string;
}

export interface AppSpec {
  title: string;
  line: string;
  cancel: string;
  open: string;
}

/** What the sheet says: the request, and the address's scheme and host. */
export function appSpec(d: AppData): AppSpec {
  return {
    title: t("this_page_wants_to_open_an_app"),
    line: d.host ? `${d.scheme}: ${d.host}` : `${d.scheme}:`,
    cancel: t("cancel"),
    open: t("open"),
  };
}

/** The sheet's height in the overlay before it is drawn. */
export const APP_HEIGHT = 236;

export function renderAppSheet(data: unknown, body: HTMLElement): void {
  const d = data as AppData;
  const s = appSpec(d);
  const answer = (open: boolean) => async () => {
    await call("prompt_answer", { id: d.id, value: open }).catch(() => {});
    void call("overlay_hide");
  };
  const sheet = question({
    icon: "open-in-new",
    title: s.title,
    lines: [s.line],
    buttons: [
      { label: s.open, primary: true, run: answer(true) },
      { label: s.cancel, run: answer(false) },
    ],
  });
  body.append(sheet);
  fitOverlay("app", sheet);
  // Cancel holds the focus: Enter never opens an app by accident.
  (sheet.querySelector(".sheet-button:not(.primary)") as HTMLElement).focus();
}
