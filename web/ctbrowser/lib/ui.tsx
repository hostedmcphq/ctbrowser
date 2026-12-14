// App UI recreated in HTML from the app's screens and strings (lib/copy-topics.ts says where each
// string comes from): the site sheet, a settings list, the blocking level, My filters, the tab grid,
// the incognito notice. Illustrations of the app, so the switches in settings lists are drawn, not
// controls; the site sheet's switch and the level picker work.
import type { Row, Ui } from "./copy-topics";

export function Shield({ size = 22 }: { size?: number }) {
  return (
    <svg viewBox="0 0 24 24" width={size} height={size} aria-hidden="true">
      <path d="M12 2 4 5v6c0 5 3.4 9.4 8 11 4.6-1.6 8-6 8-11V5l-8-3Z" fill="currentColor" />
    </svg>
  );
}

const Chevron = () => (
  <svg viewBox="0 0 24 24" width="20" height="20" aria-hidden="true" className="chev">
    <path d="m9 6 6 6-6 6" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" />
  </svg>
);
const Tick = () => (
  <svg viewBox="0 0 24 24" width="20" height="20" aria-hidden="true" className="tick">
    <path d="m5 12.5 4.5 4.5L19 7.5" fill="none" stroke="currentColor" strokeWidth="2.4" strokeLinecap="round" strokeLinejoin="round" />
  </svg>
);

function SettingsRow({ r, on, off }: { r: Row; on: string; off: string }) {
  return (
    <div className="ui-row">
      <span>
        {r.label}
        {r.sub && <small>{r.sub}</small>}
      </span>
      {r.toggle && <span className={`toggle ${r.toggle}`} role="img" aria-label={r.toggle === "on" ? on : off} />}
      {(r.value || r.go) && (
        <span className="ui-value">
          {r.value}
          {r.go && <Chevron />}
        </span>
      )}
      {r.check && <Tick />}
    </div>
  );
}

/**
 * The site sheet on the demo page. With [live] it carries the ids the home page's director drives
 * (the count, the switch, the rows lighting up as the scene blocks).
 */
export function SheetCard({ ui, live = false, lang }: { ui: Extract<Ui, { type: "sheet" }>; live?: boolean; lang: string }) {
  return (
    <div className="ui ui-sheet" role="group" aria-label={ui.site}>
      <div className="ui-head">
        <Shield />
        <span className="url">
          <b>{ui.site}</b>
        </span>
        <span className="count" id={live ? "count" : undefined} data-n={ui.count}>
          {ui.count}
        </span>
      </div>
      <label className="ui-row switch-row">
        <span>
          {ui.switchLabel}
          <small>{ui.switchSub}</small>
        </span>
        <input type="checkbox" role="switch" defaultChecked id={live ? "blocking" : undefined} />
      </label>
      <p className="ui-sub">{ui.listTitle}</p>
      <ol className="log-rows" id={live ? "log-rows" : undefined} lang="en" translate="no">
        {ui.rows.map((r) => (
          <li key={r} className="on">
            {r}
          </li>
        ))}
      </ol>
    </div>
  );
}

export function UiCard({ ui, lang }: { ui: Ui; lang: "en" | "id" }) {
  const on = lang === "en" ? "On" : "Aktif";
  const off = lang === "en" ? "Off" : "Nonaktif";
  switch (ui.type) {
    case "sheet":
      return <SheetCard ui={ui} lang={lang} />;
    case "settings":
      return (
        <div className="ui" role="group" aria-label={ui.title}>
          <div className="ui-title">{ui.title}</div>
          {ui.rows.map((r) => (
            <SettingsRow key={r.label} r={r} on={on} off={off} />
          ))}
          {ui.note && <p className="ui-note">{ui.note}</p>}
        </div>
      );
    case "level":
      return (
        <div className="ui ui-level" role="group" aria-label={ui.title}>
          <div className="ui-title">{ui.title}</div>
          <div className="seg" role="radiogroup" aria-label={ui.title}>
            {ui.options.map((o, i) => (
              <label key={o}>
                <input type="radio" name="level" value={i} defaultChecked={i === ui.on} />
                <span>{o}</span>
              </label>
            ))}
          </div>
          {ui.notes.map((n, i) => (
            <p key={n} className={`ui-note level-note level-${i}`}>
              {n}
            </p>
          ))}
        </div>
      );
    case "rules":
      return (
        <div className="ui" role="group" aria-label={ui.title}>
          <div className="ui-title">{ui.title}</div>
          <div className="rules" lang="en" translate="no">
            {ui.lines.map((l) => (
              <span key={l} className={l.startsWith("!") ? "comment" : undefined}>
                {l}
              </span>
            ))}
          </div>
          <p className="ui-note">{ui.note}</p>
        </div>
      );
    case "tabs":
      return (
        <div className="ui ui-tabs" role="group" aria-label={ui.title}>
          <div className="ui-title">
            {ui.title}
            <span className="chip">{ui.group}</span>
          </div>
          <ul className="tab-grid">
            {ui.tabs.map((t) => (
              <li key={t.site + t.path} className={`${t.active ? "active" : ""} ${t.grouped ? "grouped" : ""}`.trim() || undefined}>
                <span className="url" translate="no">
                  <b>{t.site}</b>
                  <span>{t.path}</span>
                </span>
                <i aria-hidden="true" />
              </li>
            ))}
          </ul>
        </div>
      );
    case "notice":
      return (
        <div className="ui ui-notice" role="group" aria-label={ui.title}>
          <svg viewBox="0 0 48 24" width="56" height="28" aria-hidden="true">
            <circle cx="12" cy="14" r="7" fill="none" stroke="currentColor" strokeWidth="2.4" />
            <circle cx="36" cy="14" r="7" fill="none" stroke="currentColor" strokeWidth="2.4" />
            <path d="M19 13c3-2 7-2 10 0M2 9h44" fill="none" stroke="currentColor" strokeWidth="2.4" strokeLinecap="round" />
          </svg>
          <p className="notice-title">{ui.title}</p>
          {ui.lines.map((l) => (
            <p key={l}>{l}</p>
          ))}
        </div>
      );
  }
}
