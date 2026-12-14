// Share diagnostics (P4 Task 15; Android About.kt DiagnosticsScreen): the whole report first, then
// Share (the system's picker) and Copy all. Linux has no picker and its Share copies, so it shows
// Copy all alone.
import { call } from "../ipc.js";
import { h } from "../dom.js";
import { t } from "../i18n.js";
import { note, notify, os, page } from "./kit.js";

export async function diagnosticsPage(host: HTMLElement, back: string): Promise<void> {
  const body = page(t("share_diagnostics"), back);
  host.append(body);
  body.append(note(t("diagnostics_note")));
  const report = await call<string>("diagnostics_report");
  const share = h("button", { class: "button primary", type: "button" }, t("share"));
  share.addEventListener("click", () => void call("diagnostics_share", { text: report }));
  const copy = h("button", { class: "button", type: "button" }, t("copy_all"));
  copy.addEventListener("click", async () => {
    await call("copy_text", { text: report });
    notify(t("copied"));
  });
  body.append(
    h("pre", { class: "diagnostics-report", tabindex: "0" }, report),
    h("div", { class: "screen-tools" }, os() === "linux" ? null : share, copy),
  );
}
