import type { Problem } from "./problem.js";
import { t } from "./i18n.js";

// What the app sends the chrome (src-tauri/src/tablist.rs, tabs.rs).
export interface TabInfo {
  id: number;
  url: string;
  title: string;
  loading: boolean;
  incognito: boolean;
  can_back: boolean;
  can_forward: boolean;
  /** Ads and trackers blocked on the page (the shield). */
  blocked: number;
  trackers: number;
  /** What the tab shows instead of a page (the status page), or null. */
  problem: Problem | null;
  /** Ad blocking is on for the page's site (the per-site switch). */
  site_enabled: boolean;
  /** The site's icon as a data URL, or "" (the letter shows). */
  favicon: string;
  /** The page plays sound. */
  audible: boolean;
  /** The tab's own zoom in percent, 0 while it follows the default. */
  zoom: number;
  /** The tab shows an offline copy (Download page). */
  offline: boolean;
  /** The tab is in simplified view, and whether its page reads as an article. */
  reader: boolean;
  readerable: boolean;
  /** The tab group it is in (groups.ts), or null. */
  group: number | null;
}

/** A tab group of the window (tab_groups.rs): `color` indexes the six group colours. */
export interface TabGroup {
  id: number;
  window: number;
  title: string;
  color: number;
  collapsed: boolean;
}

/** One window's tabs. */
export interface Snapshot {
  window: number;
  tabs: TabInfo[];
  active: number | null;
  groups: TabGroup[];
  /** The window's incognito tabs are locked (P4 Task 14): the chrome covers them. */
  locked: boolean;
}

/** The host of `url`, or "" for about:blank and anything without one. */
export function hostOf(url: string): string {
  try {
    return new URL(url).hostname;
  } catch {
    return "";
  }
}

/** What a tab is called: its title, else its host, else "New tab". */
export function tabName(tab: TabInfo): string {
  return tab.title.trim() || hostOf(tab.url) || t("new_tab");
}
