// The downloads panel (docs/superpowers/plans/2026-12-09-desktop-p1-ui.md, Task 9): the newest
// five downloads under the toolbar's Downloads button, a running one's progress as its file
// grows, Open and Show for finished ones, and Show all for the Downloads screen. Drawn in the overlay.
import { call } from "./ipc.js";
import { h, icon } from "./dom.js";
import { t } from "./i18n.js";
import { downloadStatus, kindIcon, type Download } from "./screens/downloads.js";

type Recent = Download & { bytes: number };

/** The panel's height for `count` rows (the overlay's rectangle). */
export function downloadsPanelHeight(count: number): number {
  return 16 + Math.max(1, count) * 56 + 56;
}

export function renderDownloadsPanel(body: HTMLElement): void {
  const list = h("div", { class: "dl-list" });
  const draw = (all: Recent[]) => {
    list.replaceChildren();
    if (all.length === 0) list.append(h("p", { class: "dl-empty" }, t("files_you_downloaded")));
    for (const d of all) {
      const done = d.status === "Done";
      list.append(
        h("div", { class: "dl-row" },
          h("span", { class: "dl-icon" }, icon(kindIcon(d.file_name, d.mime_type))),
          h("span", { class: "dl-text" }, h("span", { class: "dl-name" }, d.file_name), h("span", { class: "dl-status" }, downloadStatus(d, d.bytes))),
          done ? h("button", { class: "icon-button", type: "button", "aria-label": t("open"), title: t("open"), onclick: () => void call("download_open", { id: d.id }) }, icon("open-in-new")) : null,
          done ? h("button", { class: "icon-button", type: "button", "aria-label": t("show"), title: t("show"), onclick: () => void call("download_show", { id: d.id }) }, icon("folder")) : null,
        ),
      );
    }
  };
  const refresh = async () => {
    if (!body.isConnected) return;
    const all = await call<Recent[]>("downloads_recent").catch(() => []);
    if (!body.contains(list)) return;
    draw(all);
    // Running ones grow: look again each second while the panel is open.
    if (all.some((d) => d.status === "Running" || d.status === "Pending")) window.setTimeout(() => void refresh(), 1000);
  };
  body.append(
    h("div", { class: "dl-panel" },
      list,
      h("div", { class: "sheet-actions" },
        h("button", { class: "sheet-button", type: "button", onclick: () => void call("chrome_action", { id: "downloads" }).then(() => call("overlay_hide")) }, t("show_all")),
      ),
    ),
  );
  void refresh();
}
