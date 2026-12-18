// The omnibox's suggestions (docs/superpowers/plans/2026-12-09-desktop-p1-ui.md, Task 6; Android
// Suggestions.kt): the list under the field, drawn in the overlay (it opens over the page). Typing
// stays in the field: the list never takes focus, the arrow keys move its highlight from here.
import { call, core } from "./ipc.js";
import { lang, t } from "./i18n.js";
import { LocalSuggestion, Row, completion, listHeight, rowText, rows } from "./suggestrows.js";
import { TabInfo } from "./types.js";
import { notify, rowMenu } from "./screens/kit.js";

/**
 * A history suggestion's right-click: the system menu's one row removes it (Android and iOS swipe).
 * Not window.confirm: WKWebView has no panel for it, so it answers false at once on macOS.
 */
export function askRemoveHistory(url: string, done: () => void): void {
  rowMenu([{ id: "remove", label: t("remove_from_history") }], (id) => {
    if (id !== "remove") return;
    void core("history.deleteHistoryForUrl", { url })
      .then(done)
      .catch((error: unknown) =>
        notify(t("could_not_remove_history_x", error instanceof Error ? error.message : String(error))),
      );
  });
}

/** "Trending in Indonesia" for the country of `locale`. */
function trendingTitle(locale: string): string {
  const country = (locale.split(/[-_]/)[1] ?? "").toUpperCase();
  let name = country;
  try {
    name = country ? (new Intl.DisplayNames([lang()], { type: "region" }).of(country) ?? country) : "";
  } catch {
    // An unknown region keeps its code.
  }
  return name ? t("trending_in_x", name) : t("trending_searches");
}

export class Suggest {
  private list: Row[] = [];
  private highlight = -1;
  private untouched = true;
  private typed = "";
  private copied: string | null = null;
  private trending: string[] = [];
  private local: LocalSuggestion[] = [];
  private remote: string[] = [];
  private timer = 0;
  private seq = 0;
  private closing = 0;
  open = false;

  constructor(
    private readonly input: HTMLInputElement,
    private readonly field: HTMLElement,
    private readonly tab: () => TabInfo | null,
    private readonly go: (text: string) => void,
  ) {}

  /** The field got focus: "This page", a copied link and, with an empty field, trending searches. */
  async focus(): Promise<void> {
    window.clearTimeout(this.closing);
    this.untouched = true;
    this.typed = this.input.value;
    this.local = [];
    this.remote = [];
    const tab = this.tab();
    const [copied, trending] = await Promise.all([
      call<string | null>("clipboard_link").catch(() => null),
      call<string[]>("trending", { locale: navigator.language, incognito: tab?.incognito ?? false }).catch(() => []),
    ]);
    this.copied = copied;
    this.trending = trending;
    if (document.activeElement === this.input) this.render();
  }

  /** The person typed. */
  changed(): void {
    const before = this.typed;
    this.untouched = false;
    this.typed = this.input.value;
    this.highlight = -1;
    window.clearTimeout(this.timer);
    if (this.typed.trim() === "") {
      this.local = [];
      this.remote = [];
      this.render();
      return;
    }
    this.timer = window.setTimeout(() => void this.fetch(before), 150);
  }

  private async fetch(before: string): Promise<void> {
    const seq = ++this.seq;
    const text = this.typed;
    const found = await call<{ local: LocalSuggestion[]; remote: string[] }>("suggest", {
      text,
      incognito: this.tab()?.incognito ?? false,
    }).catch(() => ({ local: [], remote: [] }));
    if (seq !== this.seq || this.input.value !== text || document.activeElement !== this.input) return;
    this.local = found.local;
    this.remote = found.remote;
    const rest = completion(before, text, this.local);
    if (rest) {
      this.input.value = text + rest;
      this.input.setSelectionRange(text.length, this.input.value.length);
    }
    this.render();
  }

  /** Keys while the field has focus; true when the list used the key. */
  key(e: KeyboardEvent): boolean {
    const selectable = this.list.map((r, i) => (r.kind === "header" ? -1 : i)).filter((i) => i >= 0);
    if ((e.key === "ArrowDown" || e.key === "ArrowUp") && this.open && selectable.length) {
      e.preventDefault();
      const at = selectable.indexOf(this.highlight);
      const next = e.key === "ArrowDown" ? (at + 1) % (selectable.length + 1) : (at - 1 + selectable.length + 1) % (selectable.length + 1);
      this.highlight = next === selectable.length ? -1 : selectable[next];
      this.input.value = this.highlight < 0 ? this.typed : rowText(this.list[this.highlight]) || this.typed;
      this.render();
      return true;
    }
    if (e.key === "Enter" && this.open && this.highlight >= 0) {
      e.preventDefault();
      this.pick(this.highlight);
      return true;
    }
    if (e.key === "Escape" && this.open) {
      e.preventDefault();
      this.close();
      return true;
    }
    if (e.key === "Tab" && !e.shiftKey) {
      const end = this.input.value.length;
      if (this.input.selectionStart !== null && this.input.selectionStart < end && this.input.selectionEnd === end) {
        e.preventDefault();
        this.input.setSelectionRange(end, end);
        this.typed = this.input.value;
        return true;
      }
    }
    return false;
  }

  /** The field lost focus: the list goes, unless the person is picking a row in it. */
  blurred(): void {
    this.closing = window.setTimeout(() => this.close(), 250);
  }

  close(): void {
    window.clearTimeout(this.timer);
    this.seq++;
    this.highlight = -1;
    if (this.open) void call("overlay_hide");
    this.open = false;
  }

  /** What the overlay says: a row picked, the page's link copied or shared, or Edit address. */
  event(e: { action: string; index?: number; url?: string; title?: string }): void {
    window.clearTimeout(this.closing);
    if (e.action === "pick" && typeof e.index === "number") this.pick(e.index);
    else if (e.action === "remove-history" && e.url) {
      // The right-click moved focus to the overlay: typing goes back to the field after the removal.
      askRemoveHistory(e.url, () => {
        this.input.focus();
        this.changed();
      });
    }
    else if (e.action === "edit") {
      this.close();
      this.input.focus();
      this.input.setSelectionRange(this.input.value.length, this.input.value.length);
    } else if (e.action === "copied") this.close();
    else if (e.action === "share") {
      const tab = this.tab();
      this.close();
      if (tab) void call("page_share", { id: tab.id });
    }
  }

  private pick(index: number): void {
    const row = this.list[index];
    if (!row || row.kind === "header") return;
    this.close();
    if (row.kind === "page") return;
    this.go(rowText(row));
  }

  private render(): void {
    const tab = this.tab();
    const web = tab && /^https?:/.test(tab.url) ? { url: tab.url, title: tab.title } : null;
    this.list = rows({
      text: this.typed,
      untouched: this.untouched,
      page: web,
      copied: this.copied,
      local: this.local,
      remote: this.remote,
      trending: this.trending,
      trendingTitle: trendingTitle(navigator.language),
    });
    if (this.list.length === 0) {
      this.close();
      return;
    }
    const r = this.field.getBoundingClientRect();
    this.open = true;
    void call("overlay_show", {
      kind: "suggest",
      rect: { x: r.left, y: r.bottom + 4, w: r.width, h: listHeight(this.list) },
      data: { rows: this.list, highlight: this.highlight },
    });
  }
}
