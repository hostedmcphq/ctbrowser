// Share diagnostics (P4 Task 15; Android About.kt DiagnosticsScreen): the whole report first, then
// Share (the system's picker) and Copy all. Linux has no picker and its Share copies, so it shows
// Copy all alone. Report a broken site is the same screen with the page's lines on top and a switch,
// off each time, for its whole address (docs/superpowers/specs/2026-12-31-site-report-and-week-design.md).
import { call } from "../ipc.js";
import { h } from "../dom.js";
import { t } from "../i18n.js";
import { card, note, notify, os, page, row } from "./kit.js";

/** `reported` is the number of the page to report (src-tauri/src/diagnostics.rs), if any. */
export async function diagnosticsPage(host: HTMLElement, back: string, reported?: number): Promise<void> {
  const about = reported !== undefined;
  const body = page(about ? t("report_a_broken_site") : t("share_diagnostics"), back);
  host.append(body);
  body.append(note(about ? t("report_note") : t("diagnostics_note")));
  const read = (full: boolean): Promise<string> => call<string>("diagnostics_report", { page: reported ?? null, full });
  let report = await read(false);
  const shown = h("pre", { class: "diagnostics-report", tabindex: "0" }, report);
  if (about) {
    let turn = 0;
    const onSwitch = async (on: boolean): Promise<void> => {
      const mine = ++turn;
      const text = await read(on);
      if (mine !== turn) return;
      report = text;
      shown.textContent = text;
    };
    body.append(card(row({ title: t("include_the_full_address"), checked: false, onSwitch: (on) => void onSwitch(on) })));
  }
  const share = h("button", { class: "button primary", type: "button" }, t("share"));
  share.addEventListener("click", () => void call("diagnostics_share", { text: report }));
  const copy = h("button", { class: "button", type: "button" }, t("copy_all"));
  copy.addEventListener("click", async () => {
    await call("copy_text", { text: report });
    notify(t("copied"));
  });
  body.append(
    shown,
    h("div", { class: "screen-tools" }, os() === "linux" ? null : share, copy),
  );
}
