// Recent tabs (docs/09 §11.1; Android RecentTabsScreen in History.kt): the tabs closed lately,
// newest first. A row opens its page in this tab and leaves the list; Reopen closed tab (the menus
// and its keys) puts the newest back where it was.
import { call } from "../ipc.js";
import { fillIcons, siteLetter } from "../dom.js";
import { t } from "../i18n.js";
import { hostOf } from "../types.js";
import { activeTabId, card, note, page, row } from "./kit.js";
import { registerScreen } from "./screen.js";

export interface ClosedTab {
  seq: number;
  url: string;
  title: string;
}

/** A row's title (the page's, else its site) and its site. */
export function recentLabel(c: ClosedTab): { title: string; site: string } {
  const site = c.url.startsWith("ctbrowser://") ? c.url : hostOf(c.url).replace(/^www\./, "") || c.url;
  return { title: c.title.trim() || site, site };
}

registerScreen("recent", async (_sub, host) => {
  const closed = await call<ClosedTab[]>("closed_tabs");
  const body = page(t("recent_tabs"));
  host.append(body);
  if (closed.length === 0) {
    body.append(note(t("tabs_you_close_show_up_here")));
    return;
  }
  const rows = closed.map((c) => {
    const { title, site } = recentLabel(c);
    const el = row({ title, subtitle: site, onClick: () => void call("closed_open", { id: activeTabId(), seq: c.seq }) });
    el.querySelector(".row-text")?.before(siteLetter("site-letter small", site, hostOf(c.url)));
    return el;
  });
  body.append(card(...rows));
  void fillIcons(host, (hosts) => call("favicons", { hosts }));
});
