// The sheet for a page that opens another app by itself (docs/superpowers/plans/
// 2026-12-09-desktop-p2-page.md, Task 8; Android: this page wants to open another app). Drawn in
// the overlay under the omnibox; Open answers the waiting request (`prompt_answer`), Cancel or
// anything that closes the overlay opens nothing (src-tauri/src/apps.rs).
import { call } from "./ipc.js";
import { h } from "./dom.js";
import { t } from "./i18n.js";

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

/** The sheet's height in the overlay. */
export const APP_HEIGHT = 170;

export function renderAppSheet(data: unknown, body: HTMLElement): void {
  const d = data as AppData;
  const s = appSpec(d);
  const answer = (open: boolean) => async () => {
    await call("prompt_answer", { id: d.id, value: open }).catch(() => {});
    void call("overlay_hide");
  };
  // Cancel holds the focus: Enter never opens an app by accident.
  const cancel = h("button", { class: "sheet-button", type: "button", onclick: answer(false) }, s.cancel);
  body.append(
    h("div", { class: "sheet", role: "dialog", "aria-label": s.title },
      h("h2", { class: "sheet-title" }, s.title),
      h("p", { class: "sheet-line" }, s.line),
      h("div", { class: "sheet-actions" },
        cancel,
        h("button", { class: "sheet-button primary", type: "button", onclick: answer(true) }, s.open),
      ),
    ),
  );
  cancel.focus();
}
