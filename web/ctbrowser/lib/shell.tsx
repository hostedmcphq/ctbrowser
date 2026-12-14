import type { Metadata } from "next";
import type { ReactNode } from "react";
import { Mark, Wordmark } from "./brand";
import { LANGS, PAGES, SHELL, SITE, SUPPORT, type Lang } from "./copy";
import { atkinson, grotesk } from "./fonts";
import { BarBehaviour } from "./menu";
import { Smooth } from "./smooth";
import "./site.css";

/** The other language of [lang], for the switch in the bar and the footer. */
export const other = (lang: Lang): Lang => (lang === "en" ? "id" : "en");

/** The address of [page] (a path without the language prefix, "" for home) in [lang]. */
export const href = (lang: Lang, page: string) => `${LANGS[lang].prefix}${page}` || "/";

/** Title, description, and the address of this page in both languages (hreflang). */
export function pageMetadata(lang: Lang, page: string, title: string, description: string): Metadata {
  return {
    metadataBase: new URL(SITE),
    title,
    description,
    alternates: { canonical: href(lang, page), languages: { en: href("en", page), id: href("id", page), "x-default": href("en", page) } },
    openGraph: { title, description, url: href(lang, page), siteName: "CTBrowser", locale: lang === "en" ? "en_US" : "id_ID", type: "website" },
  };
}

/** The document for one language: html lang and the two fonts. Each root layout uses it. */
export function Root({ lang, children }: { lang: Lang; children: ReactNode }) {
  return (
    <html lang={LANGS[lang].htmlLang} className={`${atkinson.variable} ${grotesk.variable}`}>
      <body>{children}</body>
    </html>
  );
}

function Links({ lang, page }: { lang: Lang; page: string }) {
  const s = SHELL[lang];
  return (
    <ul>
      {PAGES.map((p) => (
        <li key={p}>
          <a href={href(lang, `/${p}`)} aria-current={page === `/${p}` ? "page" : undefined}>
            {s.pages[p]}
          </a>
        </li>
      ))}
    </ul>
  );
}

/** EN · ID, the current one plain and the other a link to this same page. */
function LangSwitch({ lang, page }: { lang: Lang; page: string }) {
  const o = other(lang);
  const code = (l: Lang) => l.toUpperCase();
  return (
    <span className="lang" role="group" aria-label={SHELL[lang].language}>
      {(["en", "id"] as const).map((l, i) => (
        <span key={l}>
          {i > 0 && <span aria-hidden="true"> · </span>}
          {l === lang ? (
            <b aria-current="true">{code(l)}</b>
          ) : (
            <a href={href(o, page)} hrefLang={o} lang={o} aria-label={LANGS[o].name}>
              {code(l)}
            </a>
          )}
        </span>
      ))}
    </span>
  );
}

/** The bar, the page, the footer; [page] is this page's path without the language prefix. */
export function Frame({ lang, page, children }: { lang: Lang; page: string; children: ReactNode }) {
  const s = SHELL[lang];
  const f = s.footer;
  const o = other(lang);
  return (
    <>
      <Smooth />
      <a className="skip" href="#main">
        {s.skip}
      </a>
      <header className="bar">
        <a className="brand" href={href(lang, "")} aria-label={s.home}>
          <Mark size={30} />
          <Wordmark />
        </a>
        <nav className="menu" aria-label={s.mainNav}>
          <Links lang={lang} page={page} />
        </nav>
        <div className="bar-end">
          <LangSwitch lang={lang} page={page} />
          <a className="btn small" href={href(lang, "/download")}>
            {s.download}
          </a>
          <BarBehaviour label={s.menu}>
            <nav aria-label={s.mainNav}>
              <Links lang={lang} page={page} />
            </nav>
            <p className="sheet-lang">
              <a href={href(o, page)} hrefLang={o} lang={o}>
                {LANGS[o].name}
              </a>
            </p>
          </BarBehaviour>
        </div>
      </header>
      <div id="main">{children}</div>
      <footer className="foot">
        <div className="foot-grid">
          <div className="foot-brand">
            <a className="brand" href={href(lang, "")} aria-label={s.home}>
              <Mark size={30} />
              <Wordmark />
            </a>
            <p>{f.tagline}</p>
            <p>{f.owner}</p>
          </div>
          <nav aria-label={f.product}>
            <h2>{f.product}</h2>
            <Links lang={lang} page={page} />
          </nav>
          <nav aria-label={f.legal}>
            <h2>{f.legal}</h2>
            <ul>
              <li>
                <a href={href(lang, "/privacy")} aria-current={page === "/privacy" ? "page" : undefined}>{f.privacy}</a>
              </li>
              <li>
                <a href={href(lang, "/terms")} aria-current={page === "/terms" ? "page" : undefined}>{f.terms}</a>
              </li>
              <li>
                <a href={href(o, page)} hrefLang={o} lang={o}>
                  {LANGS[o].name}
                </a>
              </li>
            </ul>
          </nav>
          <div>
            <h2>{f.help}</h2>
            <ul>
              <li>
                <a href={`mailto:${SUPPORT}`}>{SUPPORT}</a>
              </li>
              <li>{f.broken}</li>
            </ul>
          </div>
        </div>
        <p className="foot-note">
          {f.lists}{" "}
          <a href="https://easylist.to/" rel="noopener">
            {f.listsLink}
          </a>
        </p>
      </footer>
    </>
  );
}
