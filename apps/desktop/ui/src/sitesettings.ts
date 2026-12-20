// What a site may do (docs/03 §6.9; Android SiteSettings.kt): the permissions desktop enforces,
// a changed site's summary and each permission's label. The screens are in
// screens/sitesettings.ts.
import { t } from "./i18n.js";

export type State = "Default" | "Allow" | "Block";

/** One site's row (the core's `SiteSettings`). */
export interface Site {
  host: string;
  adblock: boolean;
  /** `""`, `desktop`, `iphone`, `android` or `custom:<text>`. */
  user_agent: string;
  [permission: string]: unknown;
}

export interface Permission {
  /** The core's name for it (`sites.setSitePermission`). */
  name: string;
  /** Its field in a site's row. */
  key: string;
  icon: string;
  /** Asked for each site when the page wants it; else the setting for all sites decides. */
  asks: boolean;
  title: () => string;
}

/** The permissions desktop enforces, in Android's order. Third-party cookies and Protected
 * content are not here: no engine lets the app decide them for one site. */
export const PERMISSIONS: Permission[] = [
  { name: "Javascript", key: "javascript", icon: "code", asks: false, title: () => t("javascript") },
  { name: "Popups", key: "popups", icon: "open-in-new", asks: false, title: () => t("pop_ups_and_redirects") },
  { name: "Sound", key: "sound", icon: "volume-up", asks: false, title: () => t("sound") },
  { name: "Camera", key: "camera", icon: "photo-camera", asks: true, title: () => t("camera") },
  { name: "Microphone", key: "microphone", icon: "mic", asks: true, title: () => t("microphone") },
  { name: "Location", key: "location", icon: "location-on", asks: true, title: () => t("location") },
  { name: "Images", key: "images", icon: "image", asks: false, title: () => t("images") },
];

/** Whether desktop shows `permission` on `os` ("macos", "linux", "windows"): WebKit on macOS has
 * no public way to answer a page that asks for the location. */
export function shown(permission: string, os: string): boolean {
  if (!PERMISSIONS.some((p) => p.name === permission)) return false;
  return !(permission === "Location" && os === "macos");
}

/** The permissions a site's screen lists on `os`. */
export function permissionsOn(os: string): Permission[] {
  return PERMISSIONS.filter((p) => shown(p.name, os));
}

export function stateOf(site: Site, p: Permission): State {
  const s = site[p.key];
  return s === "Allow" || s === "Block" ? s : "Default";
}

/** "Ads allowed, JavaScript blocked": what differs from the defaults. */
export function summary(site: Site, os: string): string {
  const parts: string[] = [];
  if (!site.adblock) parts.push(t("ads_allowed"));
  for (const p of permissionsOn(os)) {
    const state = stateOf(site, p);
    if (state === "Allow") parts.push(t("x_allowed", p.title()));
    else if (state === "Block") parts.push(t("x_blocked", p.title()));
  }
  return parts.join(", ");
}

/** The settings for all sites that a default follows: `javascript`, `popups`, `sound`, `images`. */
export type Defaults = Record<string, unknown>;

/** "Ask (default)" for what a page asks for; else what the setting for all sites does now. */
export function defaultLabel(permission: string, settings: Defaults): string {
  const p = PERMISSIONS.find((x) => x.name === permission);
  if (p?.asks) return t("ask_default");
  if (permission === "Images") {
    // As the core settles it (app/sites.rs `effective`): the data saver goes before this setting.
    if (settings.images === "never" || settings.data_saver === "always") return t("blocked_default");
    return settings.images === "wifi" || settings.data_saver === "mobile" ? t("only_on_wi_fi_default") : t("allowed_default");
  }
  const on = permission === "Javascript" ? settings.javascript !== false : permission === "Popups" ? settings.popups === true : settings.sound !== false;
  return on ? t("allowed_default") : t("blocked_default");
}

export function stateLabel(permission: string, state: State, settings: Defaults): string {
  if (state === "Allow") return t("allowed");
  if (state === "Block") return t("blocked");
  return defaultLabel(permission, settings);
}

/** The user agent choice a stored value shows as: desktop's own string is the default here. */
export function agentChoice(stored: string): string {
  if (stored.startsWith("custom:")) return "custom";
  return stored === "iphone" || stored === "android" ? stored : "";
}
