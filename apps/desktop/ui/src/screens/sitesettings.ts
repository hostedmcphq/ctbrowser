// Site settings (docs/10 §5, docs/03 §6.9; Android SiteSettingsScreen and SiteDetailScreen): the
// settings every site follows, the sites someone changed, and one site's own settings at
// `ctbrowser://site-settings/<site>`. A changed site's pages reload when its screen is left.
import { call, core } from "../ipc.js";
import { h } from "../dom.js";
import { t } from "../i18n.js";
import { getSettings, setSetting } from "../settings.js";
import { agentChoice, defaultLabel, permissionsOn, stateOf, summary } from "../sitesettings.js";
import type { Site } from "../sitesettings.js";
import { card, confirm, go, note, notify, onLeave, os, page, prompt, redraw, row, selectRow } from "./kit.js";
import { registerScreen } from "./screen.js";

const HOME = "ctbrowser://site-settings";

/** Sites changed on their screen whose pages have not loaded again yet. */
const dirty = new Set<string>();

/** The changed sites' pages load again (Android `siteSettingsChanged`). */
function flush(): void {
  for (const site of dirty) void call("site_changed", { site });
  dirty.clear();
}

async function all(host: HTMLElement): Promise<void> {
  const [s, sites, held] = await Promise.all([getSettings(), core<Site[]>("sites.listSiteSettings"), call<boolean>("data_saver_holds")]);
  const images: [string, string][] = [
    ["always", t("always")],
    ["wifi", t("only_on_wi_fi")],
    ["never", t("never")],
  ];
  const current = typeof s.images === "string" ? s.images : "always";
  const body = page(t("site_settings"), "ctbrowser://settings/privacy");
  body.append(
    h("h2", { class: "section-title" }, t("all_sites")),
    card(
      row({
        title: t("javascript"),
        subtitle: t("javascript_explained"),
        checked: s.javascript !== false,
        onSwitch: (on) => void setSetting("javascript", on),
      }),
      row({
        title: t("pop_ups_and_redirects"),
        subtitle: t("pop_ups_explained"),
        checked: s.popups === true,
        onSwitch: (on) => void setSetting("popups", on),
      }),
      row({
        title: t("sound"),
        subtitle: t("sound_explained"),
        checked: s.sound !== false,
        onSwitch: (on) => void setSetting("sound", on),
      }),
      selectRow({
        title: t("images"),
        // The data saver goes before this choice: said here, or "Always" would look broken.
        subtitle: held && current !== "never" ? t("held_by_data_saver") : undefined,
        value: images.some(([id]) => id === current) ? current : "always",
        options: images,
        onChange: async (picked) => {
          await setSetting("images", picked);
          redraw();
        },
      }),
    ),
    note(t("camera_microphone_location_ask")),
    h("h2", { class: "section-title" }, t("changed_sites")),
  );
  if (sites.length === 0) {
    body.append(note(t("sites_you_change_show_here")));
  } else {
    body.append(
      card(
        ...sites.map((site) =>
          row({ icon: "public", title: site.host, subtitle: summary(site, os()), onClick: () => go(`${HOME}/${site.host}`) }),
        ),
      ),
      card(
        row({
          title: t("reset_all_sites"),
          onClick: async () => {
            if (!(await confirm(t("reset_all_sites_question"), t("reset_all_sites_explained"), t("reset"), "restart-alt"))) return;
            await core("sites.resetAllSiteSettings");
            dirty.clear();
            await call("site_changed", { site: "" });
            redraw();
          },
        }),
      ),
    );
  }
  host.append(body);
}

/** User agent for the site. Desktop's own string is the default, so there is no Desktop site
 * choice; a stored `desktop` shows as the default. */
function agentRow(site: Site, changed: () => void): HTMLElement {
  const stored = site.user_agent ?? "";
  const current = agentChoice(stored);
  const custom = current === "custom" ? stored.slice("custom:".length) : "";
  const options: [string, string][] = [
    ["", t("ua_default")],
    ["iphone", "iPhone"],
    ["android", "Android"],
    ["custom", t("ua_custom")],
  ];
  const set = async (value: string) => {
    try {
      await core("sites.setSiteUserAgent", { url_or_host: site.host, value });
      changed();
    } catch {
      notify(t("user_agent_not_valid"));
    }
  };
  return selectRow({
    title: t("user_agent"),
    subtitle: current === "custom" ? custom : undefined,
    value: current,
    options,
    onChange: async (picked) => {
      if (picked !== "custom") {
        await set(picked);
        return;
      }
      const text = await prompt(t("custom_user_agent"), { initial: custom, placeholder: "Mozilla/5.0 (…)", action: t("save") });
      // Cancelled: the select shows what is stored again.
      if (text === null) redraw();
      else await set(`custom:${text.trim()}`);
    },
  });
}

async function one(sub: string, host: HTMLElement): Promise<void> {
  const [site, s] = await Promise.all([core<Site>("sites.getSiteSettings", { url_or_host: sub }), getSettings()]);
  const name = site.host;
  onLeave(flush);
  const changed = () => {
    dirty.add(name);
    redraw();
  };
  const body = page(name, HOME);
  body.append(
    card(
      row({
        title: t("block_ads_on_this_site"),
        subtitle: t("turn_off_if_the_page_looks_2"),
        checked: site.adblock,
        onSwitch: async (on) => {
          await core("adblock.setSiteEnabled", { url_or_host: name, enabled: on });
          dirty.add(name);
        },
      }),
      agentRow(site, changed),
    ),
    h("h2", { class: "section-title" }, t("permissions")),
    card(
      ...permissionsOn(os()).map((p) => {
        const options: [string, string][] = [
          ["Default", defaultLabel(p.name, s)],
          ["Allow", t("allow")],
          ["Block", t("block")],
        ];
        return selectRow({
          title: p.title(),
          value: stateOf(site, p),
          options,
          onChange: async (picked) => {
            await core("sites.setSitePermission", { url_or_host: name, permission: p.name, state: picked });
            changed();
          },
        });
      }),
    ),
    note(t("site_changes_apply_on_reload")),
    card(
      row({
        title: t("reset_site"),
        onClick: async () => {
          if (!(await confirm(t("reset_x_question", name), t("reset_site_explained"), t("reset"), "restart-alt"))) return;
          await core("sites.resetSiteSettings", { url_or_host: name });
          dirty.add(name);
          go(HOME);
        },
      }),
    ),
  );
  host.append(body);
}

registerScreen("site-settings", (sub, host) => (sub ? one(sub, host) : all(host)));
