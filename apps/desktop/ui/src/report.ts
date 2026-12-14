// The privacy report's lines (Android PrivacyReportScreen and StorageItemsScreen): the part of
// screens/privacy.ts that is plain data to text.
import { plural, t } from "./i18n.js";

/** One site of the report: its requests, and how many of the blocked ones were tracker-like. */
export interface SiteRow {
  site: string;
  count: number;
  trackers: number;
}

export interface Cookie {
  name: string;
  value: string;
}

/** What the app gives for a report tab (src-tauri/src/report.rs Report). */
export interface Report {
  /** The page's address. */
  site: string;
  blocked: number;
  blocked_sites: SiteRow[];
  other_sites: SiteRow[];
  overflow: number;
  cookies: Cookie[];
  /** The tab the report came from still shows this page. */
  same_page: boolean;
}

/** One stored thing: a key with its size in bytes and the start of its value, or just a name. */
export interface Item {
  key: string;
  size: number | null;
  value: string | null;
}

export interface Storage {
  local: Item[];
  session: Item[];
  idb: Item[];
  caches: Item[];
  sw: Item[];
}

/** A site's requests: "5 requests", and how many were tracker-like when some were. */
export function requestsText(n: number, trackers: number): string {
  const requests = plural("requests_count", n);
  return trackers > 0 ? t("x_requests_x_tracking", requests, trackers) : requests;
}

/** A stored item's line: its size, then the start of its value. */
export function itemDetail(item: Item, size: (bytes: number) => string): string {
  return [item.size === null ? "" : size(item.size), item.value ?? ""].filter((part) => part !== "").join("  ");
}
