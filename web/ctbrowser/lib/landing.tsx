// The home page: one journey through the 3D world (lib/scene/home-scene.ts), chapter by chapter.
// Each chapter's eyebrow is the domain-first address of the page that tells the whole story.
import { COPY, LANGS, type Lang } from "./copy";
import { href } from "./shell";
import { Stage } from "./stage";
import { SheetCard } from "./ui";

const DEMO = "riverside-daily.pages.dev";
const ROWS = ["/img/ads728x90.svg", "/js/gtag.js", "/img/promo-300x250-win.svg", "/js/beacon.js", "/js/ads.bundle.js", "/img/adsbanner-loans.svg", "/img/pixel.gif?v=1", "/img/stats.gif?p=index"];

function Path({ lang, page }: { lang: Lang; page: string }) {
  return (
    <a className="path" href={href(lang, page)} translate="no">
      <b>ctbrowser.com</b>
      <span>
        {LANGS[lang].prefix}
        {page}
      </span>
    </a>
  );
}

function Demo({ kind }: { kind: "https" | "dns" | "ip" | "lock" | "gpc" }) {
  switch (kind) {
    case "https":
      return (
        <span className="demo demo-https" aria-hidden="true" translate="no">
          <span className="scheme">
            http<i>s</i>://
          </span>
          <b>{DEMO}</b>
        </span>
      );
    case "dns":
      return (
        <span className="demo demo-seal" aria-hidden="true" translate="no">
          <span className="plain">
            <b>{DEMO}</b>
          </span>
          <span className="sealed">••••••••••••••••</span>
        </span>
      );
    case "ip":
      // 203.0.113.0/24 is set aside for documentation (RFC 5737): nobody's address.
      return (
        <span className="demo demo-seal" aria-hidden="true" translate="no">
          <span className="plain">IP 203.0.113.42</span>
          <span className="sealed">IP •••.•••.•••.••</span>
        </span>
      );
    case "lock":
      return (
        <span className="demo demo-lock" aria-hidden="true">
          <svg viewBox="0 0 24 24" width="26" height="26">
            <path className="shackle" d="M7 11V8a5 5 0 0 1 10 0v3" fill="none" stroke="currentColor" strokeWidth="2" />
            <rect x="5" y="11" width="14" height="10" rx="2" fill="currentColor" />
          </svg>
        </span>
      );
    case "gpc":
      return (
        <span className="demo demo-hdr" aria-hidden="true" translate="no">
          <span className="hdr">Sec-GPC: 1</span>
        </span>
      );
  }
}

export function Landing({ lang }: { lang: Lang }) {
  const c = COPY[lang];
  const shots = `/shots/${lang}`;
  return (
    <main>
      <Stage kind="home" lang={lang} />

      <section className="chapter hero" id="top" data-chapter="0" aria-labelledby="hero-title">
        <div className="panel">
          <p className="kicker">{c.hero.kicker}</p>
          <h1 id="hero-title">
            {c.hero.before}
            <em>{c.hero.accent}</em>
            {c.hero.after}
          </h1>
          <p className="lead">{c.hero.lead}</p>
          <div className="actions">
            <a className="btn" href={href(lang, "/download")}>
              {c.hero.cta}
            </a>
            <a className="btn ghost" href="#ads">
              {c.hero.how}
            </a>
          </div>
          <ul className="facts">
            {c.hero.facts.map((f) => (
              <li key={f}>{f}</li>
            ))}
          </ul>
        </div>
        <p className="scroll-hint" aria-hidden="true">
          {c.hero.scroll}
        </p>
      </section>

      <section className="chapter ch-ads" id="ads" data-chapter="1" aria-labelledby="ads-title">
        <div className="panel">
          <Path lang={lang} page="/ad-blocker" />
          <h2 id="ads-title">{c.ads.title}</h2>
          <p>{c.ads.text}</p>
          <SheetCard live lang={lang} ui={{ type: "sheet", site: DEMO, count: 10, switchLabel: c.ads.switchLabel, switchSub: c.ads.switchSub, listTitle: c.ads.listTitle, rows: ROWS }} />
          <p className="muted small cap">{c.ads.cap}</p>
          <a className="more" href={href(lang, "/ad-blocker")}>
            {c.ads.more}
          </a>
        </div>
      </section>

      <section className="chapter ch-proof" id="proof" data-chapter="2" aria-labelledby="proof-title">
        <div className="panel">
          <p className="path" translate="no">
            <b>{DEMO}</b>
          </p>
          <h2 id="proof-title">{c.proof.title}</h2>
          <p>{c.proof.text}</p>
          <label className="slider">
            <span>{c.proof.off}</span>
            <input type="range" id="wipe" min="0" max="100" defaultValue="100" aria-label={c.proof.label} />
            <span>{c.proof.on}</span>
          </label>
          <p className="muted" id="wipe-cap" data-off={c.proof.offCap} data-on={c.proof.onCap} aria-live="polite">
            {c.proof.onCap}
          </p>
        </div>
        <div className="phone poster-only" aria-hidden="true">
          <img src={`${shots}/ads.webp`} alt="" width={720} height={1492} loading="lazy" decoding="async" />
          <img className="clean" src={`${shots}/clean.webp`} alt="" width={720} height={1492} loading="lazy" decoding="async" />
        </div>
      </section>

      <section className="chapter ch-trackers" id="trackers" data-chapter="3" aria-labelledby="trackers-title">
        <div className="panel right">
          <Path lang={lang} page="/private-browsing" />
          <h2 id="trackers-title">{c.trackers.title}</h2>
          <dl className="defs">
            <div>
              <dt>{c.trackers.trackers.term}</dt>
              <dd>{c.trackers.trackers.text}</dd>
            </div>
            <div>
              <dt>{c.trackers.param.term}</dt>
              <dd>
                <span className="url strip" id="strip" translate="no">
                  <b>{DEMO}</b>
                  <span>/city/cycling-path</span>
                  <s>?fbclid=IwAR0x7Kq</s>
                </span>
                {c.trackers.param.text}
              </dd>
            </div>
            <div>
              <dt>{c.trackers.broken.term}</dt>
              <dd>{c.trackers.broken.text}</dd>
            </div>
          </dl>
          <a className="more" href={href(lang, "/private-browsing")}>
            {c.trackers.more}
          </a>
        </div>
      </section>

      <section className="chapter ch-security" id="security" data-chapter="4" aria-labelledby="security-title">
        <div className="panel">
          <Path lang={lang} page="/security" />
          <h2 id="security-title">{c.security.title}</h2>
          <p>{c.security.text}</p>
          <ul className="sec">
            {c.security.rows.map((r) => (
              <li key={r.kind} className="js-demo">
                <Demo kind={r.kind} />
                <h3>{r.title}</h3>
                <p>{r.text}</p>
              </li>
            ))}
          </ul>
          <a className="more" href={href(lang, "/security")}>
            {c.security.more}
          </a>
        </div>
      </section>

      <section className="chapter ch-size" id="size" data-chapter="5" aria-labelledby="size-title">
        <div className="panel">
          <Path lang={lang} page="/download" />
          <p className="number" aria-hidden="true">
            <span id="kb" data-n={c.size.number.replace(",", ".")}>
              {c.size.number}
            </span>
            <span className="unit">{c.size.unit}</span>
          </p>
          <h2 id="size-title">{c.size.title}</h2>
          <p>{c.size.text}</p>
          <p className="muted small">
            {c.size.number} {c.size.unit}. {c.size.source}
          </p>
          <a className="more" href={href(lang, "/download")}>
            {c.size.more}
          </a>
        </div>
      </section>

      <section className="chapter ch-private" id="private" data-chapter="6" aria-labelledby="private-title">
        <div className="panel right">
          <Path lang={lang} page="/private-browsing" />
          <h2 id="private-title">{c.privacy.title}</h2>
          <ul className="ticks">
            {c.privacy.items.map((i) => (
              <li key={i}>{i}</li>
            ))}
          </ul>
          <a className="more" href={href(lang, "/private-browsing")}>
            {c.privacy.more}
          </a>
        </div>
      </section>

      <section className="chapter ch-rest" id="rest" data-chapter="7" aria-labelledby="rest-title">
        <h2 id="rest-title">{c.rest.title}</h2>
        <ul className="feature-list">
          {c.rest.items.map((i) => (
            <li key={i.title}>
              <a href={href(lang, i.href)}>
                <b>{i.title}</b>
                <span>{i.text}</span>
              </a>
            </li>
          ))}
        </ul>
        <div className="closing">
          <svg className="mark" width="64" height="64" viewBox="27 27 54 54" aria-hidden="true">
            <path fill="currentColor" d="M76.384,38.902 A27,27 0 1 0 76.384,69.098 L66.436,62.388 A15,15 0 1 1 66.436,45.612 Z" />
            <path className="keyhole" d="M54,43.8 a6.2,6.2 0 1 1 0,12.4 a6.2,6.2 0 1 1 0,-12.4 z" />
            <path className="keyhole" d="M50.8,52 L57.2,52 L59,65 L49,65 Z" />
          </svg>
          <div>
            <p className="closing-line">{c.rest.closing}</p>
            <p className="muted">{c.rest.closingSub}</p>
          </div>
          <a className="btn" href={href(lang, "/download")}>
            {c.rest.cta}
          </a>
        </div>
      </section>
    </main>
  );
}
