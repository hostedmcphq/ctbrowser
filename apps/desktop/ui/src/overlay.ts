// The overlay page (docs/superpowers/plans/2026-12-09-desktop-p1-ui.md, Task 1): one per window,
// above the pages. The app sizes and shows it, then says what to draw (`overlay-open`); each kind
// registers its own renderer. Escape and losing focus close it (the app hides the webview).
import { call, core, listen } from "./ipc.js";
import { h, icon } from "./dom.js";
import { setStrings, t } from "./i18n.js";
import type { Row } from "./suggestrows.js";
import { renderSitePanel, type SiteInfo } from "./sitepanel.js";
import { renderDownloadsPanel } from "./downloadspanel.js";
import { renderSignin } from "./signin.js";
import { renderPermission } from "./permission.js";
import { renderAppSheet } from "./appsheet.js";
import { pickerEvent, renderPicker, type PickerData } from "./picker.js";
import { renderTabSearch } from "./tabsearch.js";
import { renderGroupPanel } from "./groupeditor.js";
import { renderProfiles } from "./profiles.js";
import { fitOverlay, sheetField, sheetForm } from "./sheet.js";
import { hostOf } from "./types.js";

type Render = (data: unknown, body: HTMLElement) => void;

const kinds: Record<string, Render> = {
  // e2e: a plain block to find above the page.
  test: (_data, body) => body.append(h("div", { class: "overlay-test", id: "overlay-test" })),
  // The omnibox's suggestions; a row click goes back to the chrome, which navigates.
  suggest: (data, body) => {
    const d = data as { rows: Row[]; highlight: number };
    const send = (event: Record<string, unknown>) => void call("overlay_send", { event: { kind: "suggest", ...event } });
    const list = h("div", { class: "suggest", role: "listbox" });
    d.rows.forEach((row, index) => {
      if (row.kind === "header") {
        list.append(h("div", { class: "suggest-header" }, row.title));
        return;
      }
      const active = index === d.highlight ? " active" : "";
      if (row.kind === "page") {
        const copy = h("button", { class: "icon-button", type: "button", "aria-label": t("copy_link"), title: t("copy_link") }, icon("content-copy"));
        copy.addEventListener("click", async (e) => {
          e.stopPropagation();
          await navigator.clipboard.writeText(row.url).catch(() => {});
          send({ action: "copied" });
        });
        const share = h("button", { class: "icon-button", type: "button", "aria-label": t("share"), title: t("share") }, icon("share"));
        share.addEventListener("click", (e) => {
          e.stopPropagation();
          send({ action: "share" });
        });
        const edit = h("button", { class: "icon-button", type: "button", "aria-label": t("edit_address"), title: t("edit_address") }, icon("edit"));
        edit.addEventListener("click", (e) => {
          e.stopPropagation();
          send({ action: "edit" });
        });
        list.append(
          h("div", { class: `suggest-row page${active}`, role: "option" },
            h("span", { class: "suggest-icon" }, icon("public")),
            h("span", { class: "suggest-text" }, h("span", { class: "suggest-title" }, t("this_page")), h("span", { class: "suggest-sub" }, row.url)),
            copy,
            share,
            edit,
          ),
        );
        return;
      }
      const [glyph, title, sub] =
        row.kind === "copied"
          ? ["link", t("link_you_copied"), row.url]
          : row.kind === "local"
            ? [row.source === "Bookmark" ? "star" : "history", row.title || row.url, row.url]
            : ["search", row.query, ""];
      const item = h(
        "button",
        { class: `suggest-row${active}`, type: "button", role: "option", "aria-selected": String(!!active), onclick: () => send({ action: "pick", index }) },
        h("span", { class: "suggest-icon" }, icon(glyph)),
        h("span", { class: "suggest-text" }, h("span", { class: "suggest-title" }, title), sub ? h("span", { class: "suggest-sub" }, sub) : null),
      );
      if (row.kind === "local" && row.source !== "Bookmark") {
        item.addEventListener("contextmenu", (event) => {
          event.preventDefault();
          send({ action: "remove-history", url: row.url, title: row.title });
        });
      }
      list.append(item);
    });
    body.append(list);
  },
  // The bookmark's edit sheet (Android Screens.bookmarkStar): name, folder, Delete, Save.
  bookmark: (data, body) => {
    // `folder`: a folder from the bookmarks bar, only renamed here (deleting one asks first, on the Bookmarks screen).
    const d = data as { id: number; title: string; parent_id: number | null; folders: { id: number; title: string }[]; folder?: boolean };
    const send = (action: string) => void call("overlay_send", { event: { kind: "bookmark", action } });
    const name = h("input", { class: "sheet-field", type: "text", value: d.title, "aria-label": t("name") });
    const folder = h("select", { class: "sheet-field", "aria-label": t("folder") });
    for (const f of d.folders) folder.append(h("option", { value: String(f.id), selected: f.id === d.parent_id }, f.title));
    const remove = async (): Promise<void> => {
      await core("bookmarks.deleteBookmark", { id: d.id }).catch(() => {});
      send("removed");
      void call("overlay_hide");
    };
    const form = sheetForm({
      title: d.folder ? t("edit_folder") : t("edit_bookmark"),
      body: [sheetField(t("name"), name), d.folder ? null : sheetField(t("folder"), folder)],
      cancel: d.folder ? { label: t("cancel"), run: () => void call("overlay_hide") } : { label: t("delete"), alert: true, run: () => void remove() },
      action: t("save"),
      submit: async () => {
        const title = name.value.trim() || d.title;
        await core("bookmarks.updateBookmark", { id: d.id, title, url: null }).catch(() => {});
        const to = Number(folder.value);
        if (d.folders.length && to !== d.parent_id) await core("bookmarks.moveBookmark", { id: d.id, new_parent: to, new_index: 0 }).catch(() => {});
        send("saved");
        void call("overlay_hide");
      },
    });
    body.append(form);
    fitOverlay("bookmark", form);
    name.focus();
    name.select();
  },
  // The site panel (connection, certificate, ad blocking, cookies).
  site: (data, body) => renderSitePanel(data as SiteInfo, body),
  // The downloads panel.
  downloads: (_data, body) => renderDownloadsPanel(body),
  // A site's HTTP sign-in (Task 6 of the P2 plan).
  signin: (data, body) => renderSignin(data, body),
  // Camera, microphone or location for a site (Task 7 of the P2 plan).
  permission: (data, body) => renderPermission(data, body),
  // A page opens another app by itself (Task 8 of the P2 plan).
  app: (data, body) => renderAppSheet(data, body),
  // Block element's panel under the page (Task 7 of the P3 plan).
  picker: (data, body) => renderPicker(data, body),
  // Search your tabs, under the strip's search button (P4 Task 2).
  tabsearch: (_data, body) => renderTabSearch(body),
  // A tab group's panel, under its chip (P4 Task 5).
  group: (data, body) => renderGroupPanel(data, body),
  // Every profile, under the toolbar's avatar.
  profiles: (data, body) => renderProfiles(data, body),
  // A tab's hover card: its title and site.
  hover: (data, body) => {
    const d = data as { title: string; url: string };
    body.append(h("div", { class: "hover-card" }, h("div", { class: "hover-title" }, d.title), h("div", { class: "hover-site" }, hostOf(d.url) || d.url)));
  },
};

/** Kinds add themselves here (suggestions, panels, hover card). */
export function registerKind(kind: string, render: Render): void {
  kinds[kind] = render;
}

let kind = "";

async function start(): Promise<void> {
  const text = await call<{ locale: string; rtl: boolean; strings: Record<string, string> }>("strings");
  setStrings(text.locale, text.strings);
  document.documentElement.lang = text.locale;
  document.documentElement.dir = text.rtl ? "rtl" : "ltr";
  const open = (e: { kind: string; data: unknown }) => {
    kind = e.kind;
    document.body.replaceChildren();
    kinds[e.kind]?.(e.data, document.body);
  };
  await listen<{ kind: string; data: unknown }>("overlay-open", open);
  // Block element: the pick the page sent (src-tauri picker.rs checked its token).
  await listen<PickerData>("picker", (e) => pickerEvent(e));
  await listen<null>("overlay-close", () => {
    kind = "";
    document.body.replaceChildren();
  });
  // Something may have opened before this page listened.
  const now = await call<{ kind: string; data: unknown } | null>("overlay_current");
  if (now) open(now);
  document.addEventListener("keydown", (e) => {
    if (e.key === "Escape" && kind) void call("overlay_hide", { back: kind === "profiles" });
  });
  // A click elsewhere: the overlay loses focus and closes (suggestions never take focus). A sheet
  // a page waits on stays until it is answered or dismissed; Block element's panel stays while the
  // person clicks in the page.
  window.addEventListener("blur", () => {
    if (kind && !["suggest", "hover", "signin", "permission", "app", "picker"].includes(kind)) void call("overlay_hide");
  });
}

void start();
