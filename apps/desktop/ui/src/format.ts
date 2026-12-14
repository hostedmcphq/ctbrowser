// Numbers and times in the person's language, as Android's Format (core/Model.kt).
import { lang, t } from "./i18n.js";

/** A whole number with the locale's grouping (12,345 / 12.345). */
export function digits(n: number): string {
  return new Intl.NumberFormat(lang()).format(n);
}

/** How long ago `ms` was: just now, minutes, hours, yesterday, days. */
export function ago(ms: number, now: number = Date.now()): string {
  const min = Math.floor((now - ms) / 60_000);
  if (min < 1) return t("just_now");
  if (min < 60) return t("x_min_ago", min);
  if (min < 1440) return t("x_h_ago", Math.floor(min / 60));
  if (min < 2880) return t("yesterday_lower");
  return t("x_days_ago", Math.floor(min / 1440));
}
