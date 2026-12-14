// The site panel (docs/superpowers/plans/2026-12-09-desktop-p1-ui.md, Task 8; Android
// showSiteSheet): the connection and its certificate, ad blocking on this page with the per-site
// switch, the page's Privacy report (P3 Task 6), the site's cookies and data, Site settings for
// this site (P3 Task 3) and Ad blocking settings. Drawn in the overlay.
import { call } from "./ipc.js";
import { h, icon } from "./dom.js";
import { lang, t } from "./i18n.js";
import { digits } from "./format.js";
import { hostOf } from "./types.js";

export interface Certificate {
  issued_to: string;
  issued_by: string;
  valid_until_ms: number | null;
}

export interface SiteInfo {
  id: number;
  url: string;
  secure: boolean;
  certificate: Certificate | null;
  blocked: number;
  trackers: number;
  site_enabled: boolean;
  cookies: number;
  /** The person continued past this host's failed certificate (Task 5 of the P2 plan). */
  bypassed: boolean;
}

/** The connection's line: secure for https, else not secure with Android's warning; https whose
 * certificate failed and was continued past is not secure either (Android `bypassed`). */
export function connectionLine(url: string, bypassed = false): { secure: boolean; title: string; detail: string } {
  const https = url.startsWith("https://");
  if (https && bypassed) return { secure: false, title: t("certificate_not_valid"), detail: t("you_chose_to_continue_although_the") };
  return https
    ? { secure: true, title: t("connection_is_secure"), detail: "" }
    : { secure: false, title: t("connection_is_not_secure"), detail: t("this_site_does_not_use_encryption") };
}

/** The certificate as label and value rows, or the not-available line. */
export function certificateRows(cert: Certificate | null): [string, string][] {
  if (!cert) return [["", t("certificate_details_are_not_available_for")]];
  const rows: [string, string][] = [];
  if (cert.issued_to) rows.push([t("issued_to"), cert.issued_to]);
  if (cert.issued_by) rows.push([t("issued_by"), cert.issued_by]);
  if (cert.valid_until_ms !== null) {
    rows.push([t("valid_until"), new Intl.DateTimeFormat(lang(), { dateStyle: "medium" }).format(new Date(cert.valid_until_ms))]);
  }
  return rows;
}

/** The panel's height for `info` (the overlay's rectangle). */
export function panelHeight(info: SiteInfo): number {
  const cert = info.secure ? 24 * certificateRows(info.certificate).length + 8 : 0;
  return 56 + (connectionLine(info.url, info.bypassed).secure ? 40 : 84) + cert + 184 + 52 + 52 + 56;
}

function line(label: string, value: string): HTMLElement {
  return h("div", { class: "site-line" }, label ? h("span", { class: "site-label" }, label) : null, h("span", { class: "site-value" }, value));
}

/** Draws the panel into `body`; the switch and the actions call the app directly. */
export function renderSitePanel(info: SiteInfo, body: HTMLElement): void {
  const conn = connectionLine(info.url, info.bypassed);
  const reload = h("button", { class: "sheet-button", type: "button", hidden: true, onclick: () => void call("tab_reload", { id: info.id }).then(() => call("overlay_hide")) }, t("reload_page"));
  let on = info.site_enabled;
  const knob = h("button", { class: "site-switch", type: "button", role: "switch", "aria-checked": String(on), "aria-label": t("block_ads_on_this_site") }, h("span", { class: "switch", "aria-hidden": "true" }));
  knob.addEventListener("click", async () => {
    on = !on;
    knob.setAttribute("aria-checked", String(on));
    await call("site_set", { id: info.id, enabled: on }).catch(() => {});
    reload.hidden = false;
  });
  const cookies = h("span", { class: "site-value" }, digits(info.cookies));
  const confirm = h("div", { class: "site-confirm", hidden: true },
    h("p", {}, t("delete_site_data_explained_desktop")),
    h("div", { class: "sheet-actions" },
      h("button", { class: "sheet-button", type: "button", onclick: () => (confirm.hidden = true) }, t("cancel")),
      h("button", { class: "sheet-button primary", type: "button", onclick: async () => {
        await call("site_cookies_delete", { id: info.id }).catch(() => 0);
        cookies.textContent = digits(0);
        confirm.hidden = true;
      } }, t("delete")),
    ),
  );
  body.append(
    h("div", { class: "site-panel" },
      h("h2", { class: "site-head" }, hostOf(info.url).replace(/^www\./, "") || info.url),
      h("div", { class: `site-conn${conn.secure ? "" : " insecure"}` },
        h("span", { class: "site-icon" }, icon(conn.secure ? "lock" : info.bypassed ? "gpp-bad" : "gpp-maybe")),
        h("div", {}, h("div", { class: "site-title" }, conn.title), conn.detail ? h("p", { class: "site-detail" }, conn.detail) : null),
      ),
      info.secure ? h("div", { class: "site-cert" }, ...certificateRows(info.certificate).map(([l, v]) => line(l, v))) : null,
      h("div", { class: "site-block" },
        h("div", { class: "site-row" }, h("span", { class: "site-icon" }, icon("shield")), h("span", { class: "site-title" }, t("block_ads_on_this_site")), knob),
        h("div", { class: "site-count" }, t("ads_and_trackers_blocked_on_this")),
        h("div", { class: "site-stats" }, line(t("blocked"), digits(info.blocked)), line(t("trackers"), digits(info.trackers))),
      ),
      h("button", { class: "site-row site-link", type: "button", onclick: () => void call("privacy_open", { id: info.id }).catch(() => {}).then(() => call("overlay_hide")) },
        h("span", { class: "site-icon" }, icon("fingerprint")),
        h("span", { class: "site-title" }, t("privacy_report")),
        h("span", { class: "site-icon" }, icon("chevron-right")),
      ),
      h("div", { class: "site-row" },
        h("span", { class: "site-icon" }, icon("cookie")),
        h("span", { class: "site-title" }, t("cookies_and_site_data")),
        cookies,
        h("button", { class: "icon-button", type: "button", "aria-label": t("delete"), title: t("delete"), onclick: () => (confirm.hidden = false) }, icon("delete")),
      ),
      confirm,
      h("button", { class: "site-row site-link", type: "button", onclick: () => void call("site_settings_open", { id: info.id }).then(() => call("overlay_hide")) },
        h("span", { class: "site-icon" }, icon("tune")),
        h("span", { class: "site-title" }, t("site_settings")),
        h("span", { class: "site-icon" }, icon("chevron-right")),
      ),
      h("div", { class: "sheet-actions" },
        reload,
        h("button", { class: "sheet-button", type: "button", onclick: () => void call("chrome_action", { id: "adblock" }).then(() => call("overlay_hide")) }, t("ad_blocking_settings")),
      ),
    ),
  );
}
