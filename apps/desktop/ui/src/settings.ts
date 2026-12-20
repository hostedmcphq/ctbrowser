// The core's settings (docs/03 Settings) for the screens. Every change reads the settings again and
// saves the whole struct at once, so a change made in another window in between is kept.
import { core } from "./ipc.js";
import { t } from "./i18n.js";

/** The fields desktop reads or shows; the core keeps the rest as they are. */
export interface Settings {
  search_engine: string;
  adblock: boolean;
  cosmetic: boolean;
  filter_preset: string;
  restore_tabs: boolean;
  /** system | light | dark (Settings › Appearance). */
  theme: string;
  /** The app's language tag; "" follows the device (desktop). */
  language: string;
  /** Tabs kept in memory: 0 is Automatic, from the device's memory (P4 Task 6). */
  max_live_tabs: number;
  /** "" is the new tab page; else an http(s) address (Home button, P4 Task 8). */
  homepage: string;
  /** User-added sites shown on the new tab page. */
  home_shortcuts?: { title: string; url: string }[];
  /** share | voice | none | new_tab | bookmark; desktop shows only Share or Voice (P4 Task 9). */
  toolbar_shortcut: string;
  download_ask: boolean;
  /** Files at least this many MB wait for Wi-Fi on an expensive network; 0 is off (P4 Task 17). */
  download_wifi_only_mb: number;
  /** off | mobile (on a network that costs money) | always. */
  data_saver: string;
  clear_on_exit: boolean;
  clear_on_exit_types: string;
  [field: string]: unknown;
}

export function getSettings(): Promise<Settings> {
  return core<Settings>("settings.getSettings");
}

/** Sets one field and saves; returns the settings as saved. */
export async function setSetting<K extends keyof Settings>(key: K, value: Settings[K]): Promise<Settings> {
  const settings = await getSettings();
  settings[key] = value;
  await core("settings.saveSettings", { settings });
  return settings;
}

/** The search engines, as Android's onboarding (WelcomeScreen.kt ENGINES): id and name. */
export const ENGINES: [string, string][] = [
  ["duckduckgo", "DuckDuckGo"],
  ["google", "Google"],
  ["bing", "Bing"],
  ["startpage", "Startpage"],
  ["ecosia", "Ecosia"],
  ["brave", "Brave Search"],
];

/** The host an own engine's address is shown by; "" for the engines the app names. */
export function ownEngineHost(engine: string): string {
  if (!engine.includes("://")) return "";
  try {
    return new URL(engine.replaceAll("%s", "x")).hostname.replace(/^www\./, "");
  } catch {
    return "";
  }
}

/** Text size (Settings → Accessibility; Android's choices, src-tauri/src/zoom.rs SIZES): the page
 * zoom new tabs get and Actual size returns to. */
export const TEXT_SIZES = [50, 75, 90, 100, 115, 130, 150, 175, 200, 250, 300] as const;

/** The Text size choices as id and label ("100%"). */
export function textSizes(): [string, string][] {
  return TEXT_SIZES.map((n) => [String(n), t("x_percent", String(n))]);
}

/** Secure DNS resolvers (src-tauri/src/secure_dns/mod.rs RESOLVERS, Android DOH_RESOLVERS): id
 * and name. Names are the services' own, in every language. */
export const RESOLVERS: [string, string][] = [
  ["cloudflare", "Cloudflare"],
  ["quad9", "Quad9"],
  ["adguard", "AdGuard"],
  ["google", "Google"],
];

/** An address a custom resolver may have: https:// and a host (Android's rule, the core's too). */
export function resolverAddressOk(text: string): boolean {
  const t = text.trim();
  if (!t.startsWith("https://") || /\s/.test(t)) return false;
  try {
    return new URL(t).hostname !== "";
  } catch {
    return false;
  }
}

/** Secure DNS's value in Settings: Off, the resolver's name, or a custom address's host. */
export function resolverLabel(choice: string): string {
  if (choice === "off") return t("off");
  const named = RESOLVERS.find(([id]) => id === choice);
  if (named) return named[1];
  try {
    return new URL(choice).hostname || t("custom_resolver");
  } catch {
    return t("custom_resolver");
  }
}

/** What the Secure DNS select shows for the stored value: Off, a resolver, or Custom for an address. */
export function secureDnsChoice(stored: string): string {
  if (stored.startsWith("https://")) return "custom";
  return stored === "off" || RESOLVERS.some(([id]) => id === stored) ? stored : "off";
}

/** Whether Settings offers Make CTBrowser your default: where the OS lets the app ask, until it is. */
export function showDefaultTile(d: { supported: boolean; is_default: boolean }): boolean {
  return d.supported && !d.is_default;
}

/** The kinds of Clear data on exit, in the core's order (`CLEAR_ON_EXIT_TYPES`). */
export const CLEAR_KINDS = ["tabs", "history", "cookies", "cache"] as const;

/** `clear_on_exit_types` as a set; unknown kinds are dropped (Android ClearOnExit.types). */
export function clearKinds(csv: string): Set<string> {
  return new Set(csv.split(",").map((k) => k.trim()).filter((k) => (CLEAR_KINDS as readonly string[]).includes(k)));
}

/** `csv` with `kind` added or taken out, in the core's order (Android ClearOnExit.with). */
export function clearOnExitWith(csv: string, kind: string, on: boolean): string {
  const now = clearKinds(csv);
  if (on) now.add(kind);
  else now.delete(kind);
  return CLEAR_KINDS.filter((k) => now.has(k)).join(",");
}
