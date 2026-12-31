// A topic page: a 3D hero (the page's own set piece, lib/scene/page-scene.ts), then blocks of text
// beside app UI, a grid of details, and the way on to the next page.
import { LANGS, SHELL, type Lang, type PageId } from "./copy";
import { TOPICS, type Block } from "./copy-topics";
import { href } from "./shell";
import { Stage } from "./stage";
import { UiCard } from "./ui";

function BlockView({ b, lang }: { b: Block; lang: Lang }) {
  const t = `${b.id}-title`;
  if (b.kind === "split")
    return (
      <section className={`block${b.flip ? " flip" : ""}`} id={b.id} aria-labelledby={t}>
        <div className="block-text">
          <h2 id={t}>{b.title}</h2>
          {b.text.map((p) => (
            <p key={p}>{p}</p>
          ))}
          {b.on && <p className="on-platforms">{b.on}</p>}
        </div>
        <div className="block-ui">
          <UiCard ui={b.ui} lang={lang} />
        </div>
      </section>
    );
  if (b.kind === "grid")
    return (
      <section className="block-wide" id={b.id} aria-labelledby={t}>
        <h2 id={t}>{b.title}</h2>
        {b.intro && <p>{b.intro}</p>}
        <div className="grid-3">
          {b.items.map((i) => (
            <div key={i.title}>
              <h3>{i.title}</h3>
              <p>{i.text}</p>
              {i.on && <p className="on-platforms">{i.on}</p>}
            </div>
          ))}
        </div>
      </section>
    );
  return (
    <section className="block-wide" id={b.id} aria-labelledby={t}>
      <h2 id={t}>{b.title}</h2>
      <p>{b.intro}</p>
      <div className="platforms">
        {b.items.map((p) => (
          <article key={p.os} className={`platform${p.big ? " big" : ""}`} aria-labelledby={`os-${p.os}`}>
            <h3 id={`os-${p.os}`}>{p.os}</h3>
            <dl>
              <div>
                <dt>{b.labels.store}</dt>
                <dd>{p.store}</dd>
              </div>
              <div>
                <dt>{b.labels.needs}</dt>
                <dd>{p.needs}</dd>
              </div>
              <div>
                <dt>{b.labels.engine}</dt>
                <dd>{p.engine}</dd>
              </div>
            </dl>
            {p.note && <p className="small">{p.note}</p>}
            <p className="status">
              <span>{b.labels.status}</span>
              {/* A store link once the version is live; until then a status, not a button.
                  TODO(owner): add url for iOS, macOS and Linux as each store goes live. */}
              {p.url ? (
                <a className="btn small" href={p.url}>
                  {b.labels.live} {p.store}
                </a>
              ) : (
                <b>{b.labels.soon}</b>
              )}
            </p>
          </article>
        ))}
      </div>
    </section>
  );
}

export function Topic({ lang, id }: { lang: Lang; id: PageId }) {
  const c = TOPICS[lang][id];
  const prefix = LANGS[lang].prefix;
  return (
    <main>
      <Stage kind={id} lang={lang} />
      <section className="page-hero" aria-labelledby="page-title">
        <div className="panel">
          <p className="path" translate="no">
            <b>ctbrowser.com</b>
            <span>
              {prefix}/{id}
            </span>
          </p>
          <h1 id="page-title">
            {c.hero.before}
            <em>{c.hero.accent}</em>
            {c.hero.after}
          </h1>
          <p className="lead">{c.hero.lead}</p>
          <ul className="facts">
            {c.hero.facts.map((f) => (
              <li key={f}>{f}</li>
            ))}
          </ul>
        </div>
      </section>
      {c.blocks.map((b) => (
        <BlockView key={b.id} b={b} lang={lang} />
      ))}
      <nav className="next" aria-label={lang === "en" ? "Next" : "Berikutnya"}>
        {c.link ? (
          <a className="more small-more" href={href(lang, c.link.href)}>
            {c.link.text}
          </a>
        ) : (
          <p>{SHELL[lang].footer.tagline}</p>
        )}
        <a className="more" href={href(lang, c.next.page ? `/${c.next.page}` : "")}>
          {c.next.label}
        </a>
      </nav>
    </main>
  );
}
