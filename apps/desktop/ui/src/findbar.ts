// Find in page (docs/09 §11.3; Android FindBar in PageActions.kt): the field, the match count,
// Previous match, Next match and Close, in the toolbar's row while it is open, as Android's find
// bar takes its bar's place. The page side is src-tauri/src/pagekit/find.js (tab_find).
import { call } from "./ipc.js";
import { h, icon } from "./dom.js";
import { t } from "./i18n.js";

interface Found {
  total: number;
  index: number;
}

/** "current/total" (Android x_of_y); 0/0 without a match. */
export function countText(total: number, index: number): string {
  return t("x_of_y", String(total === 0 ? 0 : index + 1), String(total));
}

export class FindBar extends HTMLElement {
  private tab: number | null = null;
  /** Answers to an older query are dropped. */
  private seq = 0;
  private readonly field = h("input", {
    class: "find-field",
    type: "text",
    spellcheck: "false",
    autocomplete: "off",
    placeholder: t("find_in_page"),
    "aria-label": t("find_in_page"),
  });
  private readonly count = h("span", { class: "find-count", role: "status", "aria-live": "polite" });
  /** The bar closed: the toolbar comes back. */
  onClose: () => void = () => {};

  connectedCallback(): void {
    if (this.childElementCount) return;
    this.field.addEventListener("input", () => void this.run("search"));
    this.field.addEventListener("keydown", (e) => {
      if (e.key === "Enter") {
        e.preventDefault();
        void this.run(e.shiftKey ? "previous" : "next");
      } else if (e.key === "Escape") {
        e.preventDefault();
        this.close();
      }
    });
    this.append(
      h("div", { class: "find-capsule" }, this.field, this.count),
      this.button("keyboard-arrow-up", t("previous_match"), () => void this.run("previous")),
      this.button("keyboard-arrow-down", t("next_match"), () => void this.run("next")),
      this.button("close", t("close_find_in_page"), () => this.close()),
    );
  }

  /** The tab the bar finds in, while it is open. */
  get tabId(): number | null {
    return this.tab;
  }

  /** Opens on tab `id` with the field ready to type; the last query is searched again. */
  show(id: number, incognito: boolean): void {
    if (this.tab !== null && this.tab !== id) this.close();
    this.tab = id;
    this.classList.toggle("incognito", incognito);
    this.hidden = false;
    this.field.focus();
    this.field.select();
    if (this.field.value) void this.run("search");
  }

  step(action: "next" | "previous"): void {
    void this.run(action);
  }

  /** Closes, and the page loses its highlights. */
  close(): void {
    if (this.tab !== null) void call("tab_find", { id: this.tab, action: "clear", query: "" }).catch(() => {});
    this.seq++;
    this.tab = null;
    this.hidden = true;
    this.render(null);
    this.onClose();
  }

  private async run(action: "search" | "next" | "previous"): Promise<void> {
    const id = this.tab;
    if (id === null) return;
    const query = this.field.value;
    const seq = ++this.seq;
    if (!query) {
      if (action === "search") {
        await call("tab_find", { id, action: "clear", query: "" }).catch(() => {});
        if (seq === this.seq) this.render(null);
      }
      return;
    }
    let found: Found;
    try {
      found = await call<Found>("tab_find", { id, action, query });
    } catch {
      found = { total: 0, index: 0 };
    }
    if (seq === this.seq) this.render(found);
  }

  private render(found: Found | null): void {
    this.count.textContent = found ? countText(found.total, found.index) : "";
    this.count.classList.toggle("none", !!found && found.total === 0);
    if (found) {
      this.count.setAttribute("aria-label", t("match_x_of_y", String(found.total === 0 ? 0 : found.index + 1), String(found.total)));
    } else {
      this.count.removeAttribute("aria-label");
    }
  }

  private button(name: string, label: string, onclick: () => void): HTMLButtonElement {
    return h("button", { class: "icon-button", type: "button", "aria-label": label, title: label, onclick }, icon(name));
  }
}

customElements.define("ct-findbar", FindBar);
