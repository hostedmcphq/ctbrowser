// Ad blocking, Filter lists and My filters (docs/09 §3.7; Android AdblockScreens.kt, MyFilters.kt):
// this week's count, the engine's state, the switches, the level, the lists and the person's own rules.
import { call, core, CoreError } from "../ipc.js";
import { h, icon } from "../dom.js";
import { t } from "../i18n.js";
import { ago, digits } from "../format.js";
import { getSettings, setSetting } from "../settings.js";
import { card, go, note, notify, page, redraw, row } from "./kit.js";
import { registerScreen } from "./screen.js";
import { myScripts } from "./myscripts.js";

const HOME = "ctbrowser://adblock";

/** uBlock Origin's own page on rule syntax (MyFilters.kt SYNTAX). */
const SYNTAX = "https://github.com/gorhill/uBlock/wiki/Static-filter-syntax";

type EngineStatus =
  | "Empty"
  | "Loading"
  | { Starter: { rules: number } }
  | { Ready: { rules: number; lists: number; built_at_ms: number } }
  | { Failed: { message: string } };

export interface FilterListInfo {
  id: string;
  title: string;
  url: string;
  group: string;
  enabled: boolean;
  builtin: boolean;
  rule_count: number | null;
  last_updated_at: number | null;
  last_error: string | null;
}

/** The engine's state as two lines (Android EngineStatus.title and .detail). */
export function engineText(status: EngineStatus): { title: string; detail: string } {
  if (typeof status === "string") {
    return { title: status === "Loading" ? t("loading_ad_blocking") : t("ad_blocking_is_starting"), detail: "" };
  }
  if ("Ready" in status) {
    const r = status.Ready;
    return { title: t("ad_blocking_is_on"), detail: t("x_rules_from_x_lists_updated", digits(r.rules), r.lists, ago(r.built_at_ms)) };
  }
  if ("Starter" in status) return { title: t("basic_blocking_until_the_lists_download"), detail: t("x_built_in_rules_for_the", digits(status.Starter.rules)) };
  return { title: t("ad_blocking_could_not_start"), detail: status.Failed.message };
}

/** The new lists reach pages from the next page each opens (src-tauri engine refresh). */
export function refreshEngine(): Promise<void> {
  return call("adblock_refresh");
}

/** After lists changed: the engine is built again, then WebKit gets the new lists. */
export async function rebuild(): Promise<void> {
  await core("filters.rebuildEngine");
  await refreshEngine();
}

const lists: { render?: (host: HTMLElement) => Promise<void> } = {};

/** The Filter lists page (Task 5 draws it). */
export function setListsPage(render: (host: HTMLElement) => Promise<void>): void {
  lists.render = render;
}

registerScreen("adblock", async (sub, host) => {
  if (sub === "my-filters") return myFilters(host);
  if (sub === "my-scripts") return myScripts(host, HOME);
  if (sub === "lists" && lists.render) return lists.render(host);
  return renderAdblockMain(host);
});

/** The Ad blocking page: also what Settings opens on (its first group). */
export async function renderAdblockMain(host: HTMLElement): Promise<void> {
  const [s, status, week, filters, updating] = await Promise.all([
    getSettings(),
    core<EngineStatus>("adblock.engineStatus"),
    core<{ requests_blocked: number; held: number }[]>("adblock.statsSummary", { days: 7 }),
    core<FilterListInfo[]>("filters.listFilters"),
    call<boolean>("filters_updating"),
  ]);
  const blocked = week.reduce((n, d) => n + d.requests_blocked, 0);
  const held = week.reduce((n, d) => n + d.held, 0);
  const engine = engineText(status);
  const on = filters.filter((f) => f.enabled).length;
  const failed = filters.filter((f) => f.enabled && f.last_error !== null).length;
  const preset = s.filter_preset;
  const level = h(
    "div",
    { class: "segmented", role: "group", "aria-label": t("blocking_level") },
    ...(
      [
        ["standar", "Standar", t("standard")],
        ["maksimal", "Maksimal", t("maximum")],
      ] as const
    ).map(([id, arg, label]) =>
      h(
        "button",
        {
          type: "button",
          "aria-pressed": String(preset === id),
          disabled: !s.adblock,
          onclick: async () => {
            if (preset === id) return;
            await core("filters.setPreset", { preset: arg });
            await rebuild();
            redraw();
            // The level's lists that were never downloaded come now.
            void call("filters_update", { force: false });
          },
        },
        label,
      ),
    ),
  );
  const body = page(t("ad_blocking"));
  host.append(body);
  body.append(
    card(
      h(
        "div",
        { class: "stat" },
        h(
          "span",
          { class: "stat-label" },
          blocked === 0 ? t("nothing_blocked_yet_this_week") : t("ads_and_trackers_blocked_this_week"),
          held === 0 ? null : h("span", { class: "stat-more" }, t("images_and_videos_held_this_week", digits(held))),
        ),
        blocked === 0 ? null : h("span", { class: "stat-count" }, digits(blocked)),
      ),
      status_(engine, updating),
    ),
    card(
      row({
        title: t("block_ads_and_trackers"),
        checked: s.adblock,
        accent: true,
        onSwitch: async (v) => {
          await setSetting("adblock", v);
          redraw();
        },
      }),
      row({
        title: t("hide_empty_ad_spaces"),
        subtitle: t("applies_from_the_next_page_you"),
        checked: s.cosmetic,
        disabled: !s.adblock,
        onSwitch: (v) => void setSetting("cosmetic", v),
      }),
    ),
    h("h2", { class: "section-title" }, t("blocking_level")),
    level,
    note(
      preset === "maksimal"
        ? t("also_hides_social_widgets_pop_ups")
        : preset === "standar"
          ? t("ads_trackers_cookie_notices_and_app")
          : t("you_changed_single_lists_so_neither"),
    ),
    card(
      row({
        title: t("filter_lists"),
        subtitle: failed > 0 ? t("x_on_x_did_not_update", on, failed) : t("x_on_from_ublock_origin_easylist", on),
        onClick: () => go(`${HOME}/lists`),
      }),
      row({ title: t("my_filters"), subtitle: t("my_filters_about"), onClick: () => go(`${HOME}/my-filters`) }),
      row({ title: t("my_scripts"), subtitle: t("my_scripts_about"), onClick: () => go(`${HOME}/my-scripts`) }),
    ),
  );
}

/** The engine's state with Update lists now; while lists download, "Updating lists". */
function status_(engine: { title: string; detail: string }, updating: boolean): HTMLElement {
  const detail = h("span", { class: "row-sub" }, updating ? t("updating_lists") : engine.detail);
  const update = h(
    "button",
    { class: "icon-button", type: "button", "aria-label": t("update_lists_now"), title: t("update_lists_now"), hidden: updating },
    icon("refresh"),
  );
  update.addEventListener("click", async () => {
    update.hidden = true;
    detail.textContent = t("updating_lists");
    try {
      const report = await call<{ updated: number; failed: number }>("filters_update", { force: true });
      if (report.updated === 0 && report.failed > 0) notify(t("could_not_download_the_lists_check"));
    } catch (error) {
      notify(String(error));
    }
    redraw();
  });
  return h("div", { class: "status" }, h("span", { class: "row-text" }, h("span", { class: "status-title" }, engine.title), detail), update);
}

/** My filters: the person's own rules as text; saved with Save and when the field is left. */
async function myFilters(host: HTMLElement): Promise<void> {
  const mine = await core<{ text: string; rules: number }>("adblock.myFilters");
  let saved = mine.text;
  const field = h("textarea", {
    class: "field",
    rows: "14",
    spellcheck: "false",
    "aria-label": t("my_filters"),
    placeholder: "||ads.example^\nnews.example##.promo",
  });
  field.value = mine.text;
  const count = h("span", { class: "row-sub" }, t("rules_x", digits(mine.rules)));
  const problems = h("div", { class: "problems", role: "status" });
  const save = async (quiet: boolean): Promise<void> => {
    const text = field.value;
    try {
      const result = await core<{ rules: number; invalid: { line: number; text: string }[] }>("adblock.setMyFilters", { text });
      saved = text;
      count.textContent = t("rules_x", digits(result.rules));
      problems.replaceChildren(...result.invalid.map((l) => h("p", { class: "problem" }, t("line_x_not_a_rule", digits(l.line), l.text))));
      await refreshEngine();
      if (!quiet) notify(t("saved"));
    } catch (error) {
      if (error instanceof CoreError && error.kind === "InvalidInput") notify(t("my_filters_too_long", digits(10_000)));
      else notify(String(error));
    }
  };
  // Leaving the field keeps what was typed (Android saves on close).
  field.addEventListener("change", () => {
    if (field.value !== saved) void save(true);
  });
  const body = page(t("my_filters"), HOME);
  body.append(
    note(t("my_filters_note")),
    h("div", { class: "editor" }, field),
    h("div", { class: "screen-tools" }, count, h("span", { class: "spacer" }), h("button", { class: "button primary", type: "button", onclick: () => void save(false) }, t("save"))),
    problems,
    h("button", { class: "link", type: "button", onclick: () => void call("tab_open", { url: SYNTAX, incognito: false }) }, t("how_to_write_rules")),
  );
  host.append(body);
}
