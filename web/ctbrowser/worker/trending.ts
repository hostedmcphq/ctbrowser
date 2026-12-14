// Trending searches per country (docs/decisions/2026-12-07-trending.md): the parts that need no
// Cloudflare, so `node --test worker/` checks them.

/** The app's two-letter country, else the IP's (Cloudflare), else US. */
export function geoFrom(param: string | null, cfCountry: string | undefined): string {
  const wanted = (param ?? "").trim().toUpperCase();
  if (/^[A-Z]{2}$/.test(wanted)) return wanted;
  const fromIp = (cfCountry ?? "").toUpperCase();
  return /^[A-Z]{2}$/.test(fromIp) ? fromIp : "US";
}

const NAMED: Record<string, string> = { amp: "&", lt: "<", gt: ">", quot: '"', apos: "'" };

function decode(text: string): string {
  const cdata = /^\s*<!\[CDATA\[([\s\S]*?)\]\]>\s*$/.exec(text);
  if (cdata) return cdata[1];
  return text.replace(/&(#x[0-9a-fA-F]+|#[0-9]+|[a-z]+);/g, (whole, name: string) => {
    if (name.startsWith("#x")) return String.fromCodePoint(parseInt(name.slice(2), 16));
    if (name.startsWith("#")) return String.fromCodePoint(parseInt(name.slice(1), 10));
    return NAMED[name] ?? whole;
  });
}

/** The titles of the feed's items, in order: decoded, trimmed, no repeats, no empty or very long ones. */
export function termsFrom(rss: string, max = 10): string[] {
  const out: string[] = [];
  for (const item of rss.matchAll(/<item\b[^>]*>([\s\S]*?)<\/item>/g)) {
    const title = /<title>([\s\S]*?)<\/title>/.exec(item[1]);
    if (!title) continue;
    const term = decode(title[1]).replace(/\s+/g, " ").trim();
    if (!term || term.length > 100 || out.includes(term)) continue;
    out.push(term);
    if (out.length >= max) break;
  }
  return out;
}
