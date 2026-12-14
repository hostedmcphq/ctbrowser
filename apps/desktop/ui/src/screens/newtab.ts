// The new tab page (DESIGN.md §5; Android NewTabView.kt): a large search box, the sites visited
// most as tiles, and this week's blocking. No feed and no news (product rule). Drawn by the chrome
// for a blank normal tab (screen.ts screenOf); the omnibox keeps the typing.
import { core, call } from "../ipc.js";
import { fillIcons, h, icon, siteLetter } from "../dom.js";
import { t } from "../i18n.js";
import { digits } from "../format.js";
import { getSettings } from "../settings.js";
import { hostOf } from "../types.js";
import { toggleVoice, voiceAvailable } from "../voice.js";
import { go, typeInOmnibox } from "./kit.js";
import { registerScreen } from "./screen.js";

interface TopSite {
  host: string;
  url: string;
  title: string;
}

/** Ads and trackers blocked over the days given (`adblock.statsSummary`). */
export function weekTotal(days: { requests_blocked: number }[]): number {
  return days.reduce((sum, d) => sum + (d.requests_blocked || 0), 0);
}

/** The blocking level's name, as the Ad blocking screen says it. */
function levelName(preset: string): string {
  if (preset === "maksimal") return t("maximum");
  if (preset === "standar") return t("standard");
  return preset;
}

registerScreen("newtab", async (_sub, host) => {
  const field = h("input", {
    class: "ntp-field",
    type: "text",
    spellcheck: "false",
    autocomplete: "off",
    placeholder: t("search_or_type_a_web_address"),
    "aria-label": t("search_or_type_a_web_address"),
  });
  // Android: the omnibox takes over as soon as one types.
  field.addEventListener("input", () => {
    const text = field.value;
    field.value = "";
    if (text) typeInOmnibox(text);
  });
  const tiles = h("div", { class: "ntp-tiles" });
  const week = h("button", { class: "ntp-week", type: "button", onclick: () => go("ctbrowser://adblock") });
  const capsule = h("label", { class: "ntp-capsule" }, icon("search"), field);
  host.append(h("div", { class: "ntp" }, capsule, tiles, week));
  // Voice search: what is heard goes into the omnibox, as typing here does.
  void voiceAvailable().then((on) => {
    if (!on) return;
    const mic = h("button", { class: "ntp-mic", type: "button", "aria-label": t("search_by_voice"), title: t("search_by_voice"), onclick: () => toggleVoice() });
    mic.append(icon("mic"));
    capsule.append(mic);
  });
  const [top, days, s] = await Promise.all([
    core<TopSite[]>("history.topSites", { limit: 16 }).catch(() => [] as TopSite[]),
    core<{ requests_blocked: number }[]>("adblock.statsSummary", { days: 7 }).catch(() => []),
    getSettings(),
  ]);
  if (top.length === 0) {
    tiles.append(h("p", { class: "ntp-empty" }, t("sites_you_visit_often_will_show")));
  }
  for (const site of top) {
    const name = site.title.trim() || site.host.replace(/^www\./, "");
    tiles.append(
      h(
        "button",
        { class: "ntp-tile", type: "button", title: site.url, onclick: () => go(site.url) },
        siteLetter("ntp-icon", name, hostOf(site.url)),
        h("span", { class: "ntp-name" }, name),
      ),
    );
  }
  void fillIcons(tiles, (hosts) => call("favicons", { hosts }));
  week.append(
    h("span", { class: "ntp-week-label" }, t("this_week")),
    h("span", { class: "ntp-week-count" }, digits(weekTotal(days))),
    h("span", { class: "ntp-week-sub" }, t("ads_and_trackers_blocked")),
    h("span", { class: "ntp-week-level" }, `${t("blocking_level")}: ${levelName(String(s.filter_preset))}`),
  );
});
