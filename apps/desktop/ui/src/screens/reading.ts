// Reading list (ctbrowser://bookmarks/reading, P4 Task 11; Android ReadingListScreen): pages saved
// for later, unread first with a dot. Opening one marks it read; ⋮ marks it read or unread, or
// deletes it (with Undo). The core keeps the list in a folder of its own that the tree never shows.
import { call, core } from "../ipc.js";
import { fillIcons, h, siteLetter } from "../dom.js";
import { t } from "../i18n.js";
import { hostOf } from "../types.js";
import { action, card, go, notify, page, redraw, row, rowMenu } from "./kit.js";

interface Item {
  id: number;
  url: string | null;
  title: string;
  unread: boolean;
}

/** Unread first, then read, each in the core's order. */
export function readingOrder<T extends { unread: boolean }>(items: T[]): T[] {
  return [...items.filter((i) => i.unread), ...items.filter((i) => !i.unread)];
}

function domain(url: string): string {
  return hostOf(url).replace(/^www\./, "") || url;
}

/** Draws the list into `host` (the Bookmarks screen routes `reading` here and fills the sidebar). */
export async function renderReading(host: HTMLElement): Promise<void> {
  const items = await core<Item[]>("bookmarks.listReadingList");
  const body = page(t("reading_list"));
  if (items.length === 0) {
    body.append(h("p", { class: "screen-empty" }, t("pages_you_save_for_later_show_up_here")));
  } else {
    body.append(card(...readingOrder(items).map(itemRow)));
  }
  host.append(body);
  void fillIcons(body, (hosts) => call("favicons", { hosts }));
}

function itemRow(n: Item): HTMLElement {
  const url = n.url ?? "";
  const site = domain(url);
  const name = n.title.trim() || site;
  const more = action("more-vert", t("more_for_x", name), () => menu(n));
  more.classList.add("row-more");
  const el = row({ title: name, subtitle: site, onClick: () => void open(n), actions: [more] });
  el.classList.add("reading-row");
  el.addEventListener("contextmenu", (e) => {
    e.preventDefault();
    menu(n);
  });
  const button = el.querySelector("button.row");
  button?.prepend(siteLetter("site-letter", site, hostOf(url)));
  if (n.unread) button?.append(h("span", { class: "unread-dot", role: "img", "aria-label": t("unread") }));
  return el;
}

/** Opens the page in this tab; it is read from now on. */
async function open(n: Item): Promise<void> {
  if (!n.url) return;
  if (n.unread) await core("bookmarks.setRead", { id: n.id, read: true }).catch(() => undefined);
  go(n.url);
}

function menu(n: Item): void {
  rowMenu(
    [
      { id: "read", label: n.unread ? t("mark_as_read") : t("mark_as_unread") },
      { id: "delete", label: t("delete") },
    ],
    (picked) => void act(n, picked),
  );
}

async function act(n: Item, picked: string): Promise<void> {
  if (picked === "read") {
    await core("bookmarks.setRead", { id: n.id, read: n.unread });
    redraw();
  } else if (picked === "delete") {
    await core("bookmarks.deleteBookmark", { id: n.id });
    redraw();
    notify(t("deleted_x", n.title.trim() || domain(n.url ?? "")), {
      label: t("undo"),
      // Back at the top, with its read mark (Android ReadingListStore.restore).
      run: async () => {
        const back = await core<Item>("bookmarks.addToReadingList", { url: n.url, title: n.title });
        if (!n.unread) await core("bookmarks.setRead", { id: back.id, read: true });
        redraw();
      },
    });
  }
}
