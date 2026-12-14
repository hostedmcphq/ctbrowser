// The Settings search (docs/superpowers/specs/2026-12-12-desktop-screens-redesign-design.md): a
// setting matches when every word typed is in its title or subtitle, ignoring case and accents;
// the matched words are marked as text, never as HTML.

/** Lower case without accents (NFD, combining marks dropped). */
function fold(text: string): string {
  return text.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();
}

function words(query: string): string[] {
  return fold(query).split(/\s+/).filter((w) => w !== "");
}

/** Whether every word of `query` is in `text`. A blank query matches nothing. */
export function matches(text: string, query: string): boolean {
  const wanted = words(query);
  if (wanted.length === 0) return false;
  const folded = fold(text);
  return wanted.every((w) => folded.includes(w));
}

/** `text` with each place a word of `query` matches wrapped in a `mark`. */
export function marked(text: string, query: string): (string | HTMLElement)[] {
  // The folded text, and for each of its characters where it starts in `text`.
  let folded = "";
  const from: number[] = [];
  let at = 0;
  for (const ch of text) {
    const f = fold(ch);
    for (let i = 0; i < f.length; i++) from.push(at);
    folded += f;
    at += ch.length;
  }
  from.push(text.length);
  const spans: [number, number][] = [];
  for (const w of words(query)) {
    for (let i = folded.indexOf(w); i >= 0; i = folded.indexOf(w, i + w.length)) {
      const start = from[i];
      const end = Math.max(from[i + w.length], start + 1);
      spans.push([start, end]);
    }
  }
  spans.sort((a, b) => a[0] - b[0]);
  const parts: (string | HTMLElement)[] = [];
  let done = 0;
  for (const [start, end] of spans) {
    if (end <= done) continue;
    const s = Math.max(start, done);
    if (s > done) parts.push(text.slice(done, s));
    const mark = document.createElement("mark");
    mark.append(text.slice(s, end));
    parts.push(mark);
    done = end;
  }
  if (done < text.length) parts.push(text.slice(done));
  return parts;
}
