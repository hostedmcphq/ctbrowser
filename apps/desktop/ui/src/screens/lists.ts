// Settings → Ad blocking → Filter lists (docs/09 §3.2; Android FilterListsScreen): the catalog by
// group, folded so the page stays short. Changes apply once, when the page is left: the engine is
// built again, and lists just turned on download.
import { call, core } from "../ipc.js";
import { h, icon } from "../dom.js";
import { t } from "../i18n.js";
import { ago, digits } from "../format.js";
import { FilterListInfo, rebuild, setListsPage } from "./adblock.js";
import { card, note, onLeave, page, redraw } from "./kit.js";

/** The groups in Android's order, with their titles (the security group has no translated line). */
function groups(): [string, string, string | null][] {
  return [
    ["ads", t("ads"), t("banners_video_ads_and_ad_scripts")],
    ["privacy", t("trackers"), t("analytics_tracking_pixels_and_link_tracking")],
    ["annoyances_light", t("cookie_notices_and_app_banners"), t("consent_pop_ups_and_open_in")],
    ["annoyances", t("other_annoyances"), t("social_widgets_pop_ups_newsletters_chat")],
    ["fixes", t("site_fixes"), t("keeps_pages_working_when_other_lists")],
    ["regional", t("regional"), t("ads_on_sites_in_one_language")],
    ["security", t("malware_and_phishing"), null],
    ["custom", t("your_lists"), t("lists_you_added")],
  ];
}

/** Open groups, kept while the app runs (Android opens Ads first). */
const open = new Set<string>(["ads"]);

/** The line under a list: failure, waiting, or its rules and when they came. */
export function listDetail(l: FilterListInfo, now: number = Date.now()): string {
  if (l.enabled && l.last_error !== null) {
    // The core records a list it could not reach as HTTP 0 (src-tauri/src/updater.rs).
    const why = l.last_error === "HTTP 0" ? t("could_not_download_the_lists_check") : l.last_error;
    return t("last_update_failed_x", why);
  }
  if (l.rule_count === null) return l.enabled ? t("downloads_with_the_next_update") : t("off");
  if (l.last_updated_at === null) return t("x_rules", digits(l.rule_count));
  return t("x_rules_updated_x", digits(l.rule_count), ago(l.last_updated_at, now));
}

setListsPage(async (host) => {
  const lists = await core<FilterListInfo[]>("filters.listFilters");
  let dirty = false;
  onLeave(() => {
    if (!dirty) return;
    void rebuild().then(() => call("filters_update", { force: false }));
  });
  const body = page(t("filter_lists"), "ctbrowser://adblock");
  body.append(note(t("downloaded_straight_from_their_open_source")));
  for (const [id, title, about] of groups()) {
    const items = lists.filter((l) => l.group === id);
    if (items.length === 0) continue;
    const on = items.filter((l) => l.enabled).length;
    const expanded = open.has(id);
    const header = h(
      "button",
      {
        class: "row group",
        type: "button",
        "aria-expanded": String(expanded),
        "aria-label": t("x_x_of_x_on", title, on, items.length),
        onclick: () => {
          if (!open.delete(id)) open.add(id);
          redraw();
        },
      },
      h("span", { class: "row-text" }, h("span", { class: "row-title" }, title), about ? h("span", { class: "row-sub" }, about) : null),
      h("span", { class: `group-count${on > 0 ? " on" : ""}` }, `${on}/${items.length}`),
      h("span", { class: "row-chevron" }, icon("expand-more")),
    );
    const rows = !expanded
      ? []
      : [...items]
          .sort((a, b) => Number(b.enabled) - Number(a.enabled) || a.title.localeCompare(b.title))
          .map((l) => {
            const failed = l.enabled && l.last_error !== null;
            let enabled = l.enabled;
            const el = h(
              "button",
              { class: "row", type: "button", role: "switch", "aria-checked": String(enabled) },
              h("span", { class: "row-text" }, h("span", { class: "row-title" }, l.title), h("span", { class: `row-sub${failed ? " alert" : ""}` }, listDetail(l))),
              h("span", { class: "switch", "aria-hidden": "true" }),
            );
            el.addEventListener("click", async () => {
              enabled = !enabled;
              el.setAttribute("aria-checked", String(enabled));
              await core("filters.setListEnabled", { id: l.id, enabled });
              dirty = true;
            });
            return el;
          });
    body.append(card(header, ...rows));
  }
  host.append(body);
});
