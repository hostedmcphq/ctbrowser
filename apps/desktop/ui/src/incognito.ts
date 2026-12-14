// A blank incognito tab (docs/09 §5): what incognito keeps from this device and what it does not
// hide. The chrome takes the whole window while it shows (src-tauri/src/layout.rs, chrome_fills).
import { h } from "./dom.js";
import { t } from "./i18n.js";
import { TabInfo } from "./types.js";

export class Incognito extends HTMLElement {
  render(tab: TabInfo | null): void {
    const show = !!tab && tab.incognito && tab.url === "about:blank" && tab.problem === null;
    this.hidden = !show;
    if (!show) {
      this.replaceChildren();
      return;
    }
    if (this.childElementCount > 0) return;
    this.replaceChildren(
      h(
        "section",
        { class: "incognito-note", "aria-labelledby": "incognito-title" },
        h("h1", { id: "incognito-title" }, t("you_re_incognito")),
        h("p", {}, t("pages_you_view_here_won_t")),
        h("p", {}, t("cookies_and_site_data_are_deleted")),
      ),
    );
  }
}

customElements.define("ct-incognito", Incognito);
