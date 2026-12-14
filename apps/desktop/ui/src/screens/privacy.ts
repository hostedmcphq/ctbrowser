// The privacy report (docs/decisions/2026-12-05-laporan-privasi.md §5.3; Android
// PrivacyReportScreen): what was blocked on a page, the other sites it contacted, its cookies and
// what it keeps in the browser, in a tab at `ctbrowser://privacy/<page address>`. The requests are
// a snapshot of when it opened. Once the tab it came from shows another page the storage is no
// longer read; deleting cookies still acts on the report's own site. Names and values from the
// page go in as text (dom.ts h()).
import { call } from "../ipc.js";
import { fillIcons, h, siteLetter } from "../dom.js";
import { t } from "../i18n.js";
import { hostOf } from "../types.js";
import { itemDetail, requestsText } from "../report.js";
import type { Report, SiteRow, Storage } from "../report.js";
import { size } from "./downloads.js";
import { action, activeTabId, card, confirm, note, os, plainPage, redraw, row } from "./kit.js";
import { registerScreen } from "./screen.js";

/** The kinds of storage in Android's order, by their key in what the page answers. */
function kinds(): [keyof Storage, string][] {
  return [
    ["local", t("local_storage")],
    ["session", t("session_storage")],
    ["idb", t("databases")],
    ["caches", t("cache_storage")],
    ["sw", t("service_workers")],
  ];
}

function section(title: string): HTMLElement {
  return h("h2", { class: "section-title" }, title);
}

function sub(title: string): HTMLElement {
  return h("h3", { class: "report-sub" }, title);
}

function sites(list: SiteRow[]): HTMLElement {
  return card(
    ...list.map((s) => {
      const el = row({ title: s.site, subtitle: requestsText(s.count, s.trackers) });
      el.querySelector(".row-text")?.before(siteLetter("site-letter small", s.site, s.site));
      return el;
    }),
  );
}

/** A cookie or a stored thing: its name, `detail` on one line until the row is pressed, and its
 * own delete. */
function item(name: string, detail: string, remove: () => void): HTMLElement {
  const text = h(
    "span",
    { class: "row-text" },
    h("span", { class: "row-title strong" }, name),
    detail ? h("span", { class: "row-sub report-value" }, detail) : null,
  );
  const main = detail ? h("button", { class: "row report-item", type: "button", "aria-expanded": "false" }, text) : h("div", { class: "row report-item" }, text);
  if (detail) main.addEventListener("click", () => main.setAttribute("aria-expanded", String(main.getAttribute("aria-expanded") !== "true")));
  return h("div", { class: "row-wrap" }, main, h("span", { class: "row-actions" }, action("delete", t("delete_item_x", name), remove)));
}

async function render(_sub: string, host: HTMLElement): Promise<void> {
  const id = activeTabId();
  const [report, storage] = await Promise.all([
    call<Report>("privacy_report", { id }),
    call<Storage | null>("privacy_storage", { id }).catch(() => null),
  ]);
  const remove = async (what: Record<string, unknown>): Promise<void> => {
    await call("privacy_delete", { id, what }).catch(() => {});
    redraw();
  };
  const name = hostOf(report.site).replace(/^www\./, "") || report.site;
  // The header names the report (its h1); the page starts with the site.
  const body = plainPage();
  body.append(
    h("p", { class: "report-site" }, name),
    h("p", { class: "report-summary" }, t("blocked_x_other_sites_x", report.blocked, report.other_sites.length)),
    section(t("blocked_section")),
    report.blocked_sites.length > 0 ? sites(report.blocked_sites) : note(t("nothing_was_blocked_on_this_page")),
    section(t("other_sites_contacted")),
    report.other_sites.length > 0 ? sites(report.other_sites) : note(t("this_page_didn_t_contact_other_sites")),
  );
  if (report.overflow > 0) body.append(note(t("requests_not_listed_x", report.overflow)));

  body.append(section(t("cookies")), note(t("deleting_a_cookie_can_sign_you_out")), sub(t("this_site")));
  if (report.cookies.length === 0) {
    body.append(note(t("no_cookies")));
  } else {
    body.append(card(...report.cookies.map((c) => item(c.name, c.value, () => void remove({ what: "cookie", name: c.name })))));
  }
  // WebKit keeps other sites' cookies out of a page; WebView2 does not.
  if (os() !== "windows") body.append(note(t("third_party_cookies_are_blocked_here")));
  if (report.cookies.length > 0) {
    body.append(
      card(
        row({
          title: t("delete_all_cookies"),
          onClick: async () => {
            if (await confirm(t("delete_all_cookies"), t("deleting_a_cookie_can_sign_you_out"), t("delete"))) await remove({ what: "cookies" });
          },
        }),
      ),
    );
  }

  body.append(section(t("site_storage")));
  const stored = kinds().filter(([kind]) => (storage?.[kind].length ?? 0) > 0);
  if (stored.length === 0) body.append(note(t("nothing_stored")));
  for (const [kind, title] of stored) {
    const items = storage?.[kind] ?? [];
    body.append(sub(title), card(...items.map((i) => item(i.key, itemDetail(i, size), () => void remove({ what: "item", kind, key: i.key })))));
  }
  body.append(
    card(
      row({
        title: t("delete_all_site_data"),
        onClick: async () => {
          if (await confirm(t("delete_data_for_x", name), t("delete_site_data_explained_desktop"), t("delete"))) await remove({ what: "site_data" });
        },
      }),
    ),
  );
  host.append(body);
  void fillIcons(body, (hosts) => call("favicons", { hosts }));
}

registerScreen("privacy", render);
