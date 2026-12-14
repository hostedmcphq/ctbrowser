// View page source's colours (P2 Task 11): a port of Android's SourceHighlighter (ViewSource.kt),
// whose cases iOS's SourceHighlighterTests also hold. One pass over the whole source, since a
// comment, a tag or a quoted value can run over lines; `<script>` and `<style>` bodies stay plain.
// The spans are text: the screen puts each in a text node, so nothing here is ever parsed as HTML.

export type Kind = "tag" | "attr" | "value" | "comment" | "text";

export interface Span {
  text: string;
  kind: Kind;
}

/** By index: 0 (plain text) is what a character is until a rule colours it. */
const KINDS: Kind[] = ["text", "tag", "attr", "value", "comment"];
const TAG = 1;
const ATTR = 2;
const VALUE = 3;
const COMMENT = 4;

const letter = (c: string): boolean => /\p{L}/u.test(c);
const space = (c: string): boolean => /\s/.test(c);

/** The kind of every character of `s`, as an index into KINDS. */
function kinds(s: string): Uint8Array {
  const n = s.length;
  const k = new Uint8Array(n);
  const fill = (from: number, to: number, kind: number): void => {
    k.fill(kind, from, Math.min(to, n));
  };
  const through = (c: string, from: number): number => {
    const at = s.indexOf(c, from);
    return at < 0 ? n : at + 1;
  };
  let i = 0;
  while (i < n) {
    if (s[i] !== "<") {
      i++;
      continue;
    }
    if (s.startsWith("<!--", i)) {
      const end = s.indexOf("-->", i + 4);
      const e = end < 0 ? n : end + 3;
      fill(i, e, COMMENT);
      i = e;
      continue;
    }
    const next = i + 1 < n ? s[i + 1] : " ";
    if (next === "!" || next === "?" || (next === "/" && i + 2 < n && letter(s[i + 2]))) {
      const e = through(">", i);
      fill(i, e, TAG);
      i = e;
      continue;
    }
    if (!letter(next)) {
      i++;
      continue;
    }
    // An opening tag: its name, then attributes up to '>' or '/>'.
    let j = i + 1;
    while (j < n && !space(s[j]) && s[j] !== ">" && s[j] !== "/") j++;
    const name = s.slice(i + 1, j).toLowerCase();
    fill(i, j, TAG);
    let selfClosing = false;
    let value = false;
    while (j < n) {
      const c = s[j];
      if (c === ">") {
        fill(j, j + 1, TAG);
        j++;
        break;
      } else if (c === "/" && j + 1 < n && s[j + 1] === ">") {
        fill(j, j + 2, TAG);
        j += 2;
        selfClosing = true;
        break;
      } else if (space(c)) {
        j++;
      } else if (c === "=") {
        value = true;
        j++;
      } else if (c === '"' || c === "'") {
        const e = through(c, j + 1);
        fill(j, e, VALUE);
        j = e;
        value = false;
      } else if (value) {
        let e = j;
        while (e < n && !space(s[e]) && s[e] !== ">") e++;
        fill(j, e, VALUE);
        j = e;
        value = false;
      } else {
        let e = j + 1;
        while (e < n && !space(s[e]) && s[e] !== "=" && s[e] !== ">" && !(s[e] === "/" && e + 1 < n && s[e + 1] === ">")) e++;
        fill(j, e, ATTR);
        j = e;
      }
    }
    i = j;
    if (!selfClosing && (name === "script" || name === "style")) {
      const close = new RegExp(`</${name}`, "ig");
      close.lastIndex = i;
      const found = close.exec(s);
      i = found ? found.index : n;
    }
  }
  return k;
}

/** `source` as runs of one kind each; their texts joined give `source` back. */
export function highlight(source: string): Span[] {
  const k = kinds(source);
  const spans: Span[] = [];
  let i = 0;
  while (i < source.length) {
    let j = i + 1;
    while (j < source.length && k[j] === k[i]) j++;
    spans.push({ text: source.slice(i, j), kind: KINDS[k[i]] });
    i = j;
  }
  return spans;
}

/** The spans per line (split at `\n`, which no span keeps); an empty line has no spans. */
export function splitLines(spans: Span[]): Span[][] {
  const lines: Span[][] = [[]];
  for (const span of spans) {
    const parts = span.text.split("\n");
    parts.forEach((part, n) => {
      if (n > 0) lines.push([]);
      if (part) lines[lines.length - 1].push({ text: part, kind: span.kind });
    });
  }
  return lines;
}
