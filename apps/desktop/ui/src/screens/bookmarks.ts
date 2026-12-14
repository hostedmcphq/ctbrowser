// Bookmarks (docs/09 §11.4; Android Bookmarks.kt): folders and pages, opened in this tab; each row's
// menu opens in a new or incognito tab, edits, moves or deletes (a page with Undo). New folder,
// Import and Export (an HTML file in the downloads folder, as browsers exchange them) sit in the
// header's ⋮. The sidebar lists the folders (docs/superpowers/specs/2026-12-12-desktop-screens-redesign-design.md).
import { call, core } from "../ipc.js";
import { fillIcons, h, icon, siteLetter } from "../dom.js";
import { plural, t } from "../i18n.js";
import { hostOf } from "../types.js";
import { action, card, choose, confirm, fields, go, notify, page, prompt, redraw, row, rowMenu, setHeaderActions, setSidebarItems } from "./kit.js";
import { renderReading } from "./reading.js";
import { registerScreen } from "./screen.js";

interface Node {
  id: number;
  parent_id: number | null;
  is_folder: boolean;
  url: string | null;
  title: string;
  position: number;
}

const HOME = "ctbrowser://bookmarks";

function domain(url: string): string {
  return hostOf(url).replace(/^www\./, "") || url;
}

function address(folder: number | null): string {
  return folder === null ? HOME : `${HOME}/${folder}`;
}

export interface Folder {
  id: number;
  parent_id: number | null;
  title: string;
  position: number;
}

/** The folders for the sidebar: the top folder first (depth 0, no title; the screen names it),
 * then depth-first with siblings by position. A folder whose parent is missing is left out. */
export function folderTree(folders: Folder[]): { id: number; title: string; depth: number }[] {
  const top = folders.find((f) => f.parent_id === null);
  if (!top) return [];
  const out = [{ id: top.id, title: "", depth: 0 }];
  const seen = new Set<number>([top.id]);
  const walk = (parent: number, depth: number): void => {
    for (const f of folders.filter((x) => x.parent_id === parent).sort((a, b) => a.position - b.position)) {
      if (seen.has(f.id)) continue;
      seen.add(f.id);
      out.push({ id: f.id, title: f.title, depth });
      walk(f.id, depth + 1);
    }
  };
  walk(top.id, 1);
  return out;
}

/** The sidebar: the folder tree, then Reading list. */
function sidebar(folders: Node[], current: string): void {
  setSidebarItems(
    [
      ...folderTree(folders).map((f) => ({
        id: f.depth === 0 ? "root" : String(f.id),
        label: f.depth === 0 ? t("bookmarks") : f.title.trim() || t("folder"),
        icon: "folder",
        url: f.depth === 0 ? HOME : address(f.id),
        depth: f.depth,
      })),
      { id: "reading", label: t("reading_list"), icon: "article", url: "ctbrowser://bookmarks/reading" },
    ],
    current,
  );
}

registerScreen("bookmarks", async (sub, host) => {
  if (sub === "reading") {
    sidebar(await core<Node[]>("bookmarks.listFolders"), "reading");
    await renderReading(host);
    return;
  }
  const folder = /^\d+$/.test(sub) ? Number(sub) : null;
  const [items, folders] = await Promise.all([
    core<Node[]>("bookmarks.listChildren", { parent_id: folder }),
    core<Node[]>("bookmarks.listFolders"),
  ]);
  const here = folders.find((f) => f.id === folder);
  const atTop = !here || here.parent_id === null;
  // The sidebar is the way up, so a sub-folder has no Back.
  const body = page(atTop ? t("bookmarks") : here.title);
  sidebar(folders, atTop ? "root" : String(folder));
  const file = h("input", { type: "file", accept: ".html,.htm,text/html", hidden: true });
  file.addEventListener("change", async () => {
    const chosen = file.files?.[0];
    file.value = "";
    if (!chosen) return;
    try {
      const added = await core<number>("bookmarks.importHtml", { html: await chosen.text() });
      notify(added === 0 ? t("no_new_bookmarks_in_this_file") : plural("imported_bookmarks", added));
      redraw();
    } catch {
      notify(t("this_file_could_not_be_read"));
    }
  });
  const newFolder = async (): Promise<void> => {
    const name = await prompt(t("new_folder"), { placeholder: t("name"), action: t("create"), label: t("name") });
    if (name?.trim()) {
      await core("bookmarks.addFolder", { parent_id: folder, title: name.trim() });
      redraw();
    }
  };
  const exportAll = async (): Promise<void> => {
    try {
      await call<string>("bookmarks_export");
      notify(t("bookmarks_exported"), { label: t("show"), run: () => void call("bookmarks_export_show") });
    } catch {
      notify(t("bookmarks_could_not_be_exported"));
    }
  };
  const more = action("more-vert", t("more_options"), () =>
    rowMenu(
      [
        { id: "folder", label: t("new_folder") },
        { id: "import", label: t("import_bookmarks") },
        { id: "export", label: t("export_bookmarks") },
      ],
      (picked) => {
        if (picked === "folder") void newFolder();
        else if (picked === "import") file.click();
        else if (picked === "export") void exportAll();
      },
    ),
  );
  setHeaderActions(more);
  body.append(file);
  if (items.length === 0) {
    body.append(h("p", { class: "screen-empty" }, atTop ? t("pages_you_bookmark_show_up_here") : t("this_folder_is_empty")));
  } else {
    // Folders first, then pages, each in the order kept.
    const sorted = [...items].sort((a, b) => Number(b.is_folder) - Number(a.is_folder) || a.position - b.position);
    body.append(card(...sorted.map((n) => nodeRow(n))));
  }
  host.append(body);
  void fillIcons(body, (hosts) => call("favicons", { hosts }));
});

function nodeRow(n: Node): HTMLElement {
  const site = n.url ? domain(n.url) : "";
  const name = n.title.trim() || site || t("folder");
  const more = action("more-vert", t("more_for_x", name), () => menu(n));
  more.classList.add("row-more");
  const el = row({
    title: name,
    subtitle: n.is_folder ? undefined : site,
    onClick: () => go(n.is_folder ? address(n.id) : (n.url ?? HOME)),
    actions: [more],
  });
  el.addEventListener("contextmenu", (e) => {
    e.preventDefault();
    menu(n);
  });
  const lead = n.is_folder ? h("span", { class: "folder-icon", "aria-hidden": "true" }, icon("folder")) : siteLetter("site-letter", site, hostOf(n.url ?? ""));
  el.querySelector("button.row")?.prepend(lead);
  if (n.is_folder) el.querySelector(".row-title")?.classList.add("strong");
  return el;
}

/** A row's menu, as Android's popup: open in a new or incognito tab, edit, move, delete. */
function menu(n: Node): void {
  const items = [
    ...(n.is_folder
      ? []
      : [
          { id: "new", label: t("open_in_new_tab") },
          { id: "incognito", label: t("open_in_incognito_tab") },
        ]),
    { id: "edit", label: t("edit") },
    { id: "move", label: t("move_to") },
    { id: "delete", label: t("delete") },
  ];
  rowMenu(items, (picked) => void act(n, picked));
}

async function act(n: Node, picked: string): Promise<void> {
  if (picked === "new" || picked === "incognito") {
    await call("tab_open", { url: n.url, incognito: picked === "incognito" });
  } else if (picked === "edit") {
    await edit(n);
  } else if (picked === "move") {
    await move(n);
  } else if (picked === "delete") {
    await remove(n);
  }
}

/** Edit: the name and, for a page, its address (Android's edit sheet; Move to is its own item). */
async function edit(n: Node): Promise<void> {
  const list = [{ label: t("name"), value: n.title }, ...(n.is_folder ? [] : [{ label: t("address"), value: n.url ?? "" }])];
  const values = await fields(n.is_folder ? t("edit_folder") : t("edit_bookmark"), list, t("save"));
  if (values === null) return;
  const url = n.is_folder ? null : values[1].trim() || n.url;
  await core("bookmarks.updateBookmark", { id: n.id, title: values[0].trim() || n.title, url });
  redraw();
}

/** Move to: the folders as a tree, a folder never into itself or below it. The folders are read
 * now, not when the page was drawn (one may have been made since). */
async function move(n: Node): Promise<void> {
  const folders = await core<Node[]>("bookmarks.listFolders");
  const below = new Set<number>([n.id]);
  let grew = true;
  while (grew) {
    grew = false;
    for (const f of folders) {
      if (f.parent_id !== null && below.has(f.parent_id) && !below.has(f.id)) {
        below.add(f.id);
        grew = true;
      }
    }
  }
  const options: [string, string][] = [];
  const walk = (parent: number | null, depth: number): void => {
    for (const f of folders.filter((x) => x.parent_id === parent).sort((a, b) => a.position - b.position)) {
      if (n.is_folder && below.has(f.id)) continue;
      options.push([String(f.id), `${" ".repeat(depth)}${f.parent_id === null ? t("bookmarks") : f.title}`]);
      walk(f.id, depth + 1);
    }
  };
  walk(null, 0);
  const picked = await choose(t("move_to"), options, String(n.parent_id ?? ""));
  if (picked === null || Number(picked) === n.parent_id) return;
  await core("bookmarks.moveBookmark", { id: n.id, new_parent: Number(picked), new_index: 1 << 30 });
  redraw();
}

/** Delete: a folder asks first (what is inside goes too); a page goes at once, with Undo. */
async function remove(n: Node): Promise<void> {
  if (n.is_folder) {
    if (!(await confirm(t("delete_x", n.title), t("bookmarks_and_folders_inside_it_are"), t("delete")))) return;
    await core("bookmarks.deleteBookmark", { id: n.id });
    redraw();
    return;
  }
  await core("bookmarks.deleteBookmark", { id: n.id });
  redraw();
  notify(t("deleted_x", n.title), {
    label: t("undo"),
    run: async () => {
      const back = await core<Node>("bookmarks.addBookmark", { parent_id: n.parent_id, url: n.url, title: n.title });
      await core("bookmarks.moveBookmark", { id: back.id, new_parent: n.parent_id, new_index: n.position });
      redraw();
    },
  });
}
