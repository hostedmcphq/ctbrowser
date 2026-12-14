// View page source (P2 Task 11; Android ViewSourceScreen in ViewSource.kt): the page fetched again
// with its tab's cookies (src-tauri/src/source.rs), as numbered monospace lines in the highlighter's
// colours, wrapped by default, with a search that counts and steps, and Copy all. Every piece of
// the source goes in as a text node: nothing the site sent is parsed as HTML.
import { call } from "../ipc.js";
import { h, icon } from "../dom.js";
import { t } from "../i18n.js";
import { countText } from "../findbar.js";
import { highlight, splitLines, type Span } from "../highlight.js";
import { hostOf } from "../types.js";
import { action, activeTabId, notify, onLeave } from "./kit.js";
import { registerScreen } from "./screen.js";

interface Fetched {
  text: string;
  truncated: boolean;
}

/** Android's MAX_MATCHES: a search stops counting there. */
const MAX_MATCHES = 10_000;
/** Lines per block; a block off screen is not laid out (content-visibility). */
const BLOCK = 200;

/** Where each line of `text` starts. */
export function lineStarts(text: string): number[] {
  const starts = [0];
  for (let at = text.indexOf("\n"); at >= 0; at = text.indexOf("\n", at + 1)) starts.push(at + 1);
  return starts;
}

/** The line holding offset `at`. */
export function lineOf(starts: number[], at: number): number {
  let lo = 0;
  let hi = starts.length - 1;
  while (lo < hi) {
    const mid = (lo + hi + 1) >> 1;
    if (starts[mid] <= at) lo = mid;
    else hi = mid - 1;
  }
  return lo;
}

/** Where `query` shows in `text`, case ignored, at most MAX_MATCHES of them. */
export function findAll(text: string, query: string): number[] {
  if (!query) return [];
  const found: number[] = [];
  const lower = text.toLowerCase();
  if (lower.length === text.length) {
    const needle = query.toLowerCase();
    for (let at = lower.indexOf(needle); at >= 0 && found.length < MAX_MATCHES; at = lower.indexOf(needle, at + 1)) found.push(at);
    return found;
  }
  // Lower case changed the length (a few scripts): a case-blind expression keeps the offsets.
  const re = new RegExp(query.replace(/[.*+?^${}()|[\]\\]/g, "\\$&"), "giu");
  for (let m = re.exec(text); m && found.length < MAX_MATCHES; m = re.exec(text)) {
    found.push(m.index);
    re.lastIndex = m.index + 1;
  }
  return found;
}

/** One view of a source: its lines, the search and its marks. */
class SourceView {
  private lines: Span[][] = [];
  private starts: number[] = [0];
  private texts: HTMLElement[] = [];
  private matches: number[] = [];
  private current = -1;
  private query = "";
  private source = "";
  private readonly code = h("div", { class: "source-code wrap" });
  private readonly field = h("input", {
    class: "find-field",
    type: "text",
    spellcheck: "false",
    autocomplete: "off",
    placeholder: t("find_in_page"),
    "aria-label": t("find_in_page"),
  });
  private readonly count = h("span", { class: "find-count", role: "status", "aria-live": "polite" });
  private readonly findRow = h("div", { class: "source-find", hidden: true });
  private readonly copyButton = action("content-copy", t("copy_all"), () => void this.copy());
  private readonly wrapButton = h(
    "button",
    { class: "icon-button", type: "button", "aria-label": t("wrap_lines"), title: t("wrap_lines"), "aria-pressed": "true" },
    icon("article"),
  );
  private readonly cut = h("p", { class: "screen-note source-cut", hidden: true }, t("showing_the_first_2_mb"));
  private readonly body = h("div", { class: "source-body" });

  constructor(
    private readonly tab: number,
    private readonly url: string,
  ) {}

  build(): HTMLElement {
    this.copyButton.disabled = true;
    this.wrapButton.addEventListener("click", () => {
      this.wrapButton.setAttribute("aria-pressed", String(this.code.classList.toggle("wrap")));
    });
    this.field.addEventListener("input", () => this.search(this.field.value));
    this.field.addEventListener("keydown", (e) => {
      if (e.key === "Enter") {
        e.preventDefault();
        this.step(e.shiftKey ? -1 : 1);
      } else if (e.key === "Escape") {
        e.preventDefault();
        this.closeFind();
      }
    });
    this.findRow.append(
      h("div", { class: "find-capsule" }, this.field, this.count),
      action("keyboard-arrow-up", t("previous_match"), () => this.step(-1)),
      action("keyboard-arrow-down", t("next_match"), () => this.step(1)),
      action("close", t("close_find_in_page"), () => this.closeFind()),
    );
    const site = hostOf(this.url).replace(/^www\./, "") || this.url;
    const top = h(
      "header",
      { class: "screen-top source-top" },
      h("h1", { tabindex: "-1", title: this.url }, site),
      action("search", t("find_in_page"), () => this.openFind()),
      this.wrapButton,
      this.copyButton,
    );
    void this.load();
    return h("section", { class: "screen-page source-page" }, top, this.findRow, h("p", { class: "screen-note" }, t("this_is_what_the_site_sends")), this.cut, this.body);
  }

  private async load(): Promise<void> {
    this.body.replaceChildren();
    let fetched: Fetched;
    try {
      fetched = await call<Fetched>("page_source", { id: this.tab });
    } catch {
      const retry = h("button", { class: "button", type: "button", onclick: () => void this.load() }, t("try_again"));
      this.body.replaceChildren(h("div", { class: "screen-empty", role: "alert" }, h("p", {}, t("source_isn_t_available")), retry));
      return;
    }
    this.show(fetched);
  }

  private show(fetched: Fetched): void {
    this.source = fetched.text;
    this.starts = lineStarts(fetched.text);
    this.lines = splitLines(highlight(fetched.text));
    this.cut.hidden = !fetched.truncated;
    this.copyButton.disabled = fetched.text.length === 0;
    this.code.style.setProperty("--gutter", `${String(this.lines.length).length}ch`);
    this.texts = [];
    const blocks: HTMLElement[] = [];
    for (let from = 0; from < this.lines.length; from += BLOCK) {
      const block = h("div", { class: "source-block" });
      const to = Math.min(this.lines.length, from + BLOCK);
      block.style.setProperty("--lines", String(to - from));
      for (let n = from; n < to; n++) {
        const text = h("span", { class: "source-text" });
        this.texts.push(text);
        this.paint(n, []);
        block.append(h("div", { class: "source-line" }, h("span", { class: "source-n", "aria-hidden": "true" }, String(n + 1)), text));
      }
      blocks.push(block);
    }
    this.code.replaceChildren(...blocks);
    this.body.replaceChildren(this.code);
    if (this.query) this.search(this.query);
  }

  /** Line `n` again, with the search's marks (`marks`: indexes into `matches`, in order). */
  private paint(n: number, marks: number[]): void {
    const start = this.starts[n];
    // The marks as ranges of the line that do not overlap ("aa" in "aaa" is found twice).
    const ranges: { from: number; to: number; current: boolean }[] = [];
    let reached = 0;
    for (const m of marks) {
      const from = Math.max(this.matches[m] - start, reached);
      const to = this.matches[m] - start + this.query.length;
      if (to > from) {
        ranges.push({ from, to, current: m === this.current });
        reached = to;
      }
    }
    const out: Node[] = [];
    let pos = 0;
    let r = 0;
    for (const span of this.lines[n]) {
      const end = pos + span.text.length;
      for (let at = pos; at < end; ) {
        while (r < ranges.length && ranges[r].to <= at) r++;
        const range = ranges[r];
        const inside = range !== undefined && range.from <= at;
        const stop = Math.min(end, inside ? range.to : (range?.from ?? end));
        const piece = span.text.slice(at - pos, stop - pos);
        const classes = [span.kind === "text" ? "" : `k-${span.kind}`, inside ? (range.current ? "hit current" : "hit") : ""].filter(Boolean).join(" ");
        out.push(classes ? h("span", { class: classes }, piece) : document.createTextNode(piece));
        at = stop;
      }
      pos = end;
    }
    this.texts[n].replaceChildren(...out);
  }

  /** The search's marks by line. */
  private marksByLine(): Map<number, number[]> {
    const by = new Map<number, number[]>();
    this.matches.forEach((at, i) => {
      const n = lineOf(this.starts, at);
      const list = by.get(n);
      if (list) list.push(i);
      else by.set(n, [i]);
    });
    return by;
  }

  private search(query: string): void {
    const before = this.marksByLine();
    this.query = query;
    this.matches = findAll(this.source, query);
    this.current = this.matches.length ? 0 : -1;
    const after = this.marksByLine();
    for (const n of new Set([...before.keys(), ...after.keys()])) if (this.texts[n]) this.paint(n, after.get(n) ?? []);
    this.reveal();
  }

  private step(by: number): void {
    if (!this.matches.length) return;
    const old = this.current;
    this.current = (this.current + by + this.matches.length) % this.matches.length;
    const byLine = this.marksByLine();
    for (const m of [old, this.current]) {
      const n = lineOf(this.starts, this.matches[m]);
      this.paint(n, byLine.get(n) ?? []);
    }
    this.reveal();
  }

  /** The count, and the current match in view. */
  private reveal(): void {
    const total = this.matches.length;
    this.count.textContent = this.query ? countText(total, this.current) : "";
    this.count.classList.toggle("none", this.query !== "" && total === 0);
    if (this.query) this.count.setAttribute("aria-label", t("match_x_of_y", String(total === 0 ? 0 : this.current + 1), String(total)));
    else this.count.removeAttribute("aria-label");
    if (this.current < 0) return;
    const n = lineOf(this.starts, this.matches[this.current]);
    this.texts[n]?.querySelector(".current")?.scrollIntoView({ block: "center" });
  }

  openFind(): void {
    this.findRow.hidden = false;
    this.field.focus();
    this.field.select();
  }

  private closeFind(): void {
    this.field.value = "";
    this.search("");
    this.findRow.hidden = true;
  }

  find(how: "open" | "next" | "previous"): void {
    if (how === "open" || this.findRow.hidden) this.openFind();
    else this.step(how === "next" ? 1 : -1);
  }

  private async copy(): Promise<void> {
    if (!this.source) return;
    await call("copy_text", { text: this.source });
    notify(t("copied"));
  }
}

let shown: SourceView | null = null;

/** The menus' Find in page, Next match and Previous match while a source shows; false otherwise. */
export function sourceFind(how: "open" | "next" | "previous"): boolean {
  if (!shown) return false;
  shown.find(how);
  return true;
}

registerScreen("source", (sub, host) => {
  const view = new SourceView(activeTabId(), sub);
  shown = view;
  onLeave(() => {
    if (shown === view) shown = null;
  });
  host.classList.add("source-screen");
  host.append(view.build());
});
