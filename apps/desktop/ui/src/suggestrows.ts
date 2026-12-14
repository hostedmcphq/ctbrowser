// The omnibox's suggestion rows (docs/superpowers/plans/2026-12-09-desktop-p1-ui.md, Task 6;
// Android Suggestions.kt), worked out apart from the DOM: which rows, in which order, and the
// inline completion.

/** A suggestion from the core (`omnibox.localSuggestions`). */
export interface LocalSuggestion {
  title: string;
  url: string;
  source: string;
  inline_completion: string | null;
}

export type Row =
  | { kind: "page"; url: string; title: string }
  | { kind: "copied"; url: string }
  | { kind: "local"; url: string; title: string; source: string }
  | { kind: "remote"; query: string }
  | { kind: "trending"; query: string }
  | { kind: "header"; title: string };

export interface RowInput {
  /** The field's text (what was typed, without the completion). */
  text: string;
  /** Focused on a page and nothing typed yet. */
  untouched: boolean;
  page: { url: string; title: string } | null;
  copied: string | null;
  local: LocalSuggestion[];
  remote: string[];
  trending: string[];
  trendingTitle: string;
}

/** At most this many rows show. */
export const MAX_ROWS = 10;

export function rows(i: RowInput): Row[] {
  const out: Row[] = [];
  const copied = i.copied && i.copied !== i.page?.url ? i.copied : null;
  if (i.untouched && i.page) {
    out.push({ kind: "page", url: i.page.url, title: i.page.title });
    if (copied) out.push({ kind: "copied", url: copied });
  } else if (i.text.trim() === "") {
    if (copied) out.push({ kind: "copied", url: copied });
    if (i.trending.length > 0) {
      out.push({ kind: "header", title: i.trendingTitle });
      for (const query of i.trending) out.push({ kind: "trending", query });
    }
  } else {
    for (const s of i.local) out.push({ kind: "local", url: s.url, title: s.title, source: s.source });
    for (const query of i.remote) out.push({ kind: "remote", query });
  }
  return out.slice(0, MAX_ROWS);
}

/** The text to add, selected, after what was typed: the best local match's rest, only while typing forward. */
export function completion(before: string, typed: string, local: LocalSuggestion[]): string | null {
  if (typed.length <= before.length || !typed.startsWith(before)) return null;
  return local[0]?.inline_completion || null;
}

/** What picking `row` types in the omnibox (an address or a search). */
export function rowText(row: Row): string {
  switch (row.kind) {
    case "page":
    case "copied":
    case "local":
      return row.url;
    case "remote":
    case "trending":
      return row.query;
    default:
      return "";
  }
}

/** The list's height in px for `list` (rows 40, the page row 56, headers 28, 8 px padding). */
export function listHeight(list: Row[]): number {
  return 8 + list.reduce((h, r) => h + (r.kind === "page" ? 56 : r.kind === "header" ? 28 : 40), 0);
}
