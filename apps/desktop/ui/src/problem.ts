// The status page (docs/superpowers/plans/2026-12-09-desktop-p2-page.md, Task 4): a page that did not
// load, a certificate that failed, a page the filters block. It says and offers what Android's
// ProblemPage does. The chrome draws it and takes the whole window while it shows (src-tauri/src/
// tabs.rs, sync_view); the omnibox keeps the address that failed.
import { call } from "./ipc.js";
import { h, icon } from "./dom.js";
import { t } from "./i18n.js";
import { getSettings } from "./settings.js";
import { TabInfo } from "./types.js";

export type Kind =
  | "offline" | "notFound" | "timedOut" | "refused" | "redirects" | "secureDns" | "other"
  | "httpNotFound" | "httpServer" | "httpOther" | "crashed" | "certificate" | "blocked" | "noHttps";

/** src-tauri/src/problem.rs `Problem`. */
export interface Problem {
  kind: Kind;
  url: string;
  code: string | null;
  reason: string | null;
}

/** A button: its words and the action `tab_problem_action` runs; `alert` draws it in the alert
 * colour (Android's Continue past a certificate). */
export interface ProblemAction {
  label: string;
  action: "retry" | "back" | "home" | "clear_cookies_retry" | "secure_dns" | "open_anyway" | "proceed";
  alert?: true;
}

export interface ProblemSpec {
  icon: string;
  /** The icon's colour: the page's ink, the alert colour, or the accent (the filters' shield). */
  tone: "ink" | "alert" | "accent";
  title: string;
  body: string;
  code: string | null;
  primary: ProblemAction;
  secondary?: ProblemAction;
}

/** The host as people know it: no `www.`; the address itself when it has none (Android `host`). */
export function siteHost(url: string): string {
  try {
    const host = new URL(url).hostname;
    return host ? host.replace(/^www\./, "") : url;
  } catch {
    return url;
  }
}

/** The site's home page, or null when `url` is already there (Android `ProblemPage.home`). */
export function home(url: string): string | null {
  let u: URL;
  try {
    u = new URL(url);
  } catch {
    return null;
  }
  if ((u.protocol !== "http:" && u.protocol !== "https:") || !u.host) return null;
  if (u.pathname.replace(/\/+$/, "") === "" && u.search === "") return null;
  return `${u.protocol}//${u.host}/`;
}

/** The kinds that a computer without a network causes as well: through Secure DNS the engines do not
 * say that there is none (iOS `PageProblem.offline`). */
const UNREACHED: Kind[] = ["notFound", "timedOut", "refused", "secureDns", "other"];

/** What the page says and offers for `p`. With Secure DNS off, a failure a DNS block could cause
 * offers to turn it on. `offline`: the computer has no network. */
export function problemSpec(p: Problem, opts: { secureDnsOff: boolean; offline?: boolean }): ProblemSpec {
  const host = siteHost(p.url);
  const retry: ProblemAction = { label: t("try_again"), action: "retry" };
  const back: ProblemAction = { label: t("go_back"), action: "back" };
  const dns: ProblemAction | undefined = opts.secureDnsOff ? { label: t("turn_on_secure_dns"), action: "secure_dns" } : undefined;
  const spec = (icon: string, title: string, body: string, primary: ProblemAction, secondary?: ProblemAction): ProblemSpec => ({
    icon,
    tone: "ink",
    title,
    body,
    code: p.code,
    primary,
    ...(secondary ? { secondary } : {}),
  });
  switch (opts.offline && UNREACHED.includes(p.kind) ? "offline" : p.kind) {
    case "offline":
      return spec("wifi-off", t("you_re_offline"), t("connect_to_wi_fi_or_mobile_data"), retry);
    case "notFound":
      return spec("travel-explore", t("can_t_find_x", host), t("check_the_address_for_a_typo"), retry, dns);
    case "timedOut":
      return spec("schedule", t("x_took_too_long_to_respond", host), t("the_site_may_be_busy"), retry, dns);
    case "refused":
      return spec("dns", t("x_refused_to_connect", host), t("the_site_may_be_down_or_blocked"), retry, dns);
    case "redirects":
      // Trying again alone meets the same loop; the site's cookies are the usual cause.
      return spec("restart-alt", t("x_redirected_you_too_many_times", host), t("clearing_the_site_s_cookies_can_fix_this"),
        { label: t("clear_cookies_and_try_again"), action: "clear_cookies_retry" }, back);
    case "secureDns":
      return spec("dns", t("this_page_did_not_load"), t("secure_dns_couldn_t_look_up_this_site"), retry);
    case "other":
      return spec("warning", t("this_page_did_not_load"), t("check_your_connection_and_try_again"), retry, dns);
    case "httpNotFound": {
      const to: ProblemAction = home(p.url) !== null ? { label: t("go_to_x", host), action: "home" } : retry;
      return spec("find-in-page", t("page_not_found"), t("x_has_no_page_at_this_address", host), to, back);
    }
    case "httpServer":
      return spec("dns", t("x_is_having_a_problem", host), t("the_site_s_server_reported_an_error"), retry);
    case "httpOther":
      return spec("warning", t("this_page_did_not_load"), t("x_sent_an_error", host), retry);
    case "crashed":
      return spec("warning", t("this_page_stopped_working"), t("it_may_have_used_too_much_memory"), retry);
    case "certificate":
      return { ...spec("gpp-bad", t("your_connection_is_not_private"), t("the_certificate_of_x_x_someone", host, p.reason ?? t("could_not_be_verified")), back,
        { label: t("continue_to_x_anyway", host), action: "proceed", alert: true }), tone: "alert" };
    case "blocked":
      return { ...spec("shield", t("this_page_is_blocked_by_your_filters"), t("a_filter_list_you_use_blocks_x", host), back,
        { label: t("open_anyway"), action: "open_anyway" }), tone: "accent" };
    case "noHttps":
      // Always use secure connections: the https try failed, `p.url` is the http address.
      return { ...spec("gpp-maybe", t("this_site_doesn_t_support_a_secure_connection"), t("x_doesn_t_use_https", host), back,
        { label: t("continue_to_site"), action: "proceed", alert: true }), tone: "alert" };
  }
}

export class ProblemPage extends HTMLElement {
  /** The tab and problem on screen, so a re-render with the same one keeps the focus where it is. */
  private shown = "";

  render(tab: TabInfo | null): void {
    const p = tab?.problem ?? null;
    this.hidden = !tab || p === null;
    if (!tab || p === null) {
      this.shown = "";
      this.replaceChildren();
      return;
    }
    const key = `${tab.id} ${p.kind} ${p.url}`;
    if (key === this.shown) return;
    this.shown = key;
    void this.draw(tab.id, p, key);
  }

  private async draw(id: number, p: Problem, key: string): Promise<void> {
    const secureDnsOff = await getSettings().then((s) => s.secure_dns === "off", () => false);
    if (this.shown !== key) return;
    const spec = problemSpec(p, { secureDnsOff, offline: !navigator.onLine });
    const button = (a: ProblemAction, primary: boolean) =>
      h("button", { class: primary ? "button primary" : a.alert ? "button alert" : "button", type: "button", onclick: () => void call("tab_problem_action", { id, action: a.action }) }, a.label);
    const first = button(spec.primary, true);
    const glyph = icon(spec.icon);
    glyph.classList.add("problem-icon", spec.tone);
    this.replaceChildren(
      h(
        "section",
        { class: "problem", "aria-labelledby": "problem-title" },
        glyph,
        h("h1", { id: "problem-title" }, spec.title),
        h("p", {}, spec.body),
        h("p", { class: "address-line" }, p.url),
        ...(spec.code ? [h("p", { class: "code-line" }, spec.code)] : []),
        h("div", { class: "actions" }, first, ...(spec.secondary ? [button(spec.secondary, false)] : [])),
      ),
    );
    first.focus();
  }
}

customElements.define("ct-problem", ProblemPage);
