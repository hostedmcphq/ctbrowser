import { readFileSync } from "node:fs";
import path from "node:path";
import type { ReactNode } from "react";
import type { Lang } from "./copy";

/**
 * The privacy policy and the terms, from docs/marketing/privacy-policy.md and terms.md: each
 * language is the first code block under its `## English` / `## Bahasa Indonesia` heading, so a
 * page never says something its document does not (the rules tool/make_site.py had).
 */
export type Doc = "privacy" | "terms";

const FILES: Record<Doc, string> = { privacy: "privacy-policy.md", terms: "terms.md" };
const HEADINGS: Record<Lang, string> = { en: "English", id: "Bahasa Indonesia" };

export function legalText(doc: Doc, lang: Lang): string {
  const file = path.join(process.cwd(), "..", "..", "docs", "marketing", FILES[doc]);
  const text = readFileSync(file, "utf8");
  const heading = HEADINGS[lang].replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  const m = new RegExp(`^## ${heading}\\n+\`\`\`\\n([\\s\\S]*?)\\n\`\`\``, "m").exec(text);
  if (!m) throw new Error(`${FILES[doc]}: no text under '## ${HEADINGS[lang]}'`);
  if (m[1].includes("[")) throw new Error(`${FILES[doc]}: '${HEADINGS[lang]}' still has a placeholder in brackets`);
  return m[1];
}

/** E-mail addresses and https addresses become links; the rest stays text. */
function inline(text: string): ReactNode[] {
  const out: ReactNode[] = [];
  const pattern = /https:\/\/[^\s<]+[^\s<.,;:)]|(?<![/\w])[\w.+-]+@[\w-]+\.[\w.]+/g;
  let last = 0;
  for (const m of text.matchAll(pattern)) {
    out.push(text.slice(last, m.index));
    const href = m[0].startsWith("https://") ? m[0] : `mailto:${m[0]}`;
    out.push(<a key={m.index} href={href}>{m[0]}</a>);
    last = m.index! + m[0].length;
  }
  out.push(text.slice(last));
  return out;
}

/** The document's title, its byline and date, and the body. */
export function legalTitle(text: string): string {
  return text.split("\n")[0];
}

/** The first plain paragraph, for the page's description. */
export function legalSummary(text: string): string {
  const first = text.split("\n\n")[2] ?? "";
  return first.length > 155 ? `${first.slice(0, 155).replace(/\s+\S*$/, "")}...` : first;
}

/**
 * Paragraphs as the docs write them: a chunk whose first line has no closing punctuation starts a
 * section; "1. Name. Rest" chunks make one numbered list.
 */
export function LegalBody({ text }: { text: string }) {
  const chunks = text.trim().split("\n\n").map((c) => c.split("\n"));
  const out: ReactNode[] = [
    <h1 key="h1">{inline(chunks[0][0])}</h1>,
    <p key="meta" className="meta">
      {chunks[1].map((l, i) => (
        <span key={i}>
          {i > 0 && <br />}
          {inline(l)}
        </span>
      ))}
    </p>,
  ];
  let items: ReactNode[] = [];
  const closeList = () => {
    if (items.length) {
      out.push(<ol key={`ol${out.length}`}>{items}</ol>);
      items = [];
    }
  };
  chunks.slice(2).forEach((lines, n) => {
    const m = /^\d+\. (.+?\.) (.*)$/s.exec(lines.join(" "));
    if (m) {
      items.push(
        <li key={n}>
          <strong>{inline(m[1])}</strong> {inline(m[2])}
        </li>,
      );
      return;
    }
    closeList();
    let rest = lines;
    if (lines.length > 1 && !/[.:?]$/.test(lines[0])) {
      out.push(<h2 key={`h${n}`}>{inline(lines[0])}</h2>);
      rest = lines.slice(1);
    }
    rest.forEach((l, i) => out.push(<p key={`p${n}.${i}`}>{inline(l)}</p>));
  });
  closeList();
  return <>{out}</>;
}
