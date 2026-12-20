// The toolbar: Back, Forward, Reload/Stop, the omnibox with the site button, and the menu. At rest the omnibox shows the
// address domain first (DESIGN.md §2, omnibox.displayUrl); focused, it holds the full address,
// selected. What is typed goes to the core (tab_navigate → omnibox.classifyInput).
import { call, core } from "./ipc.js";
import { h, icon } from "./dom.js";
import { setListening, toggleVoice, voiceText } from "./voice.js";
import { plural, t } from "./i18n.js";
import { Suggest } from "./suggest.js";
import { panelHeight, type SiteInfo } from "./sitepanel.js";
import { downloadsPanelHeight } from "./downloadspanel.js";
import { signinHeight, type SigninData } from "./signin.js";
import { PERMISSION_HEIGHT, type PermissionData } from "./permission.js";
import { APP_HEIGHT, type AppData } from "./appsheet.js";
import { PROFILES_WIDTH, avatar, profileMenu, profileName, profilesHeight, type ProfileList } from "./profiles.js";
import { TabInfo } from "./types.js";
import { ReadAloud, speedLabel, type Synth, type Utterance } from "./readaloud.js";

interface DisplayUrl {
  sub: string;
  domain: string;
  rest: string;
}

/** The shield's badge: the blocked count, 99+ past that, nothing at 0. */
export function badgeText(count: number): string {
  return count <= 0 ? "" : count > 99 ? "99+" : String(count);
}

/** The zoom icon shows while the tab has a zoom of its own (`TabInfo.zoom`, 0 at the default). */
export function zoomShown(zoom: number): boolean {
  return zoom > 0;
}

/**
 * The omnibox's reader icon (P2 Task 10): on a page Readability reads as an article it offers
 * simplified view; in the view it is on and closes it.
 */
export function readerState(tab: Pick<TabInfo, "url" | "problem" | "reader" | "readerable"> | null): { shown: boolean; on: boolean } {
  const web = !!tab && /^https?:\/\//.test(tab.url) && !tab.problem;
  const on = web && !!tab?.reader;
  return { shown: web && (on || !!tab?.readerable), on };
}

/** An offline copy's file name, from its file: address ("" when it is not one). */
export function offlineName(url: string): string {
  try {
    const path = new URL(url).pathname;
    return decodeURIComponent(path.slice(path.lastIndexOf("/") + 1));
  } catch {
    return "";
  }
}

/**
 * The toolbar button Settings › Appearance picked (P4 Task 9): Share, or Voice search where it
 * works. New tab and Bookmark already have their places on desktop (the strip's +, the omnibox's
 * star), so they, and the core's default, show nothing.
 */
export function shortcutShown(stored: string, voice: boolean): "share" | "voice" | null {
  if (stored === "share") return "share";
  if (stored === "voice" && voice) return "voice";
  return null;
}

export class Toolbar extends HTMLElement {
  private tab: TabInfo | null = null;
  /** The person typed in the field: their text stays until they submit or press Escape. */
  private dirty = false;
  private readonly back = this.button("arrow-back", t("back"), () => this.run("tab_back"));
  private readonly forward = this.button("arrow-forward", t("forward"), () => this.run("tab_forward"));
  private readonly reload = this.button("refresh", t("reload"), () => this.run(this.tab?.loading ? "tab_stop" : "tab_reload"));
  private readonly home = this.button("home", t("home"), () => this.run("tab_home"));
  private readonly input = h("input", {
    class: "address",
    type: "text",
    spellcheck: "false",
    autocomplete: "off",
    "aria-label": t("address_and_search"),
    placeholder: t("search_or_type_a_web_address"),
  });
  private readonly shown = h("span", { class: "shown", "aria-hidden": "true" });
  /** The site button (docs/09 §3.7): tune on https, a warning otherwise. */
  private readonly site = h("button", {
    class: "site",
    type: "button",
    onclick: () => void this.openSitePanel(),
  });
  private readonly message = h("span", { class: "message", role: "status", "aria-live": "polite" });
  private suggest: Suggest | null = null;
  /** The star (P1 Task 7): saves the page, or opens the edit sheet when it is saved. */
  private bookmarked = false;
  private readonly star = h("button", { class: "omni-icon star", type: "button", onclick: () => void this.starClicked() });
  /** The reader icon: simplified view on or off. */
  private readonly readerButton = h("button", {
    class: "omni-icon",
    type: "button",
    hidden: true,
    onclick: () => {
      if (this.tab) void call("tab_reader", { id: this.tab.id });
    },
  });
  /** Read aloud in simplified view (five-features §1): the system voices, where the chrome has one. */
  private readonly speech = new ReadAloud(
    // The DOM type takes only its own utterances; this one makes nothing else.
    "speechSynthesis" in window ? (window.speechSynthesis as unknown as Synth) : null,
    (text) => new SpeechSynthesisUtterance(text) as unknown as Utterance,
    () => this.renderSpeech(),
  );
  /** The tab whose article `speech` holds; null when no tab is in simplified view. */
  private speechTab: number | null = null;
  private readonly speakButton = h("button", { class: "omni-icon", type: "button", hidden: true, onclick: () => this.speech.toggle() });
  private readonly speedButton = h("button", { class: "omni-icon speed", type: "button", hidden: true, onclick: () => this.speech.cycleSpeed() });
  /** Voice search's mic (P4 Task 16), where voice search works. */
  private readonly mic = h("button", {
    class: "omni-icon",
    type: "button",
    hidden: true,
    "aria-label": t("search_by_voice"),
    title: t("search_by_voice"),
    "aria-pressed": "false",
    onclick: () => toggleVoice(),
  });
  /** The zoom icon: the tab back to the default size. */
  private readonly zoomButton = h("button", {
    class: "omni-icon",
    type: "button",
    hidden: true,
    onclick: () => {
      if (this.tab) void call("tab_zoom_reset", { id: this.tab.id });
    },
  });
  /** The shield as a toolbar button, the blocked count as its badge. */
  private readonly shieldBadge = h("span", { class: "badge", "aria-hidden": "true", hidden: true });
  private readonly shield = h("button", {
    class: "icon-button shield-button",
    type: "button",
    onclick: () => void this.openSitePanel(),
  });

  /** The site panel in the overlay, under the omnibox's site end. */
  private async openSitePanel(): Promise<void> {
    if (!this.tab) return;
    const info = await call<SiteInfo>("site_info", { id: this.tab.id }).catch(() => null);
    if (!info) return;
    const r = this.site.getBoundingClientRect();
    const bottom = this.getBoundingClientRect().bottom;
    void call("overlay_show", { kind: "site", rect: { x: Math.max(8, r.left - 8), y: bottom + 4, w: 360, h: panelHeight(info) }, data: info });
  }
  /** A site's sign-in sheet (src-tauri prompts.rs), hanging under the omnibox's left edge. */
  showSignin(data: SigninData): void {
    const r = this.input.getBoundingClientRect();
    const bottom = this.getBoundingClientRect().bottom;
    void call("overlay_show", { kind: "signin", rect: { x: Math.max(8, r.left), y: bottom + 4, w: 340, h: signinHeight(data) }, data });
  }
  /** A page that opens another app by itself: its sheet, in the same place. */
  showApp(data: AppData): void {
    const r = this.input.getBoundingClientRect();
    const bottom = this.getBoundingClientRect().bottom;
    void call("overlay_show", { kind: "app", rect: { x: Math.max(8, r.left), y: bottom + 4, w: 340, h: APP_HEIGHT }, data });
  }
  /** A site's camera, microphone or location sheet, in the same place. */
  showPermission(data: PermissionData): void {
    const r = this.input.getBoundingClientRect();
    const bottom = this.getBoundingClientRect().bottom;
    void call("overlay_show", { kind: "permission", rect: { x: Math.max(8, r.left), y: bottom + 4, w: 340, h: PERMISSION_HEIGHT }, data });
  }

  /** Downloads: shows after the run's first download, turns while one runs. */
  private running = 0;
  /** The toolbar button (shortcutShown), right before the avatar. */
  private readonly shortcut = h("button", { class: "icon-button shortcut", type: "button", hidden: true });
  private shortcutKind: "share" | "voice" | null = null;
  private readonly downloads = h("button", {
    class: "icon-button downloads-button",
    type: "button",
    hidden: true,
    "aria-label": t("downloads"),
    title: t("downloads"),
    onclick: () => void this.openDownloadsPanel(),
  });

  /** The downloads panel in the overlay, under the Downloads button, right-aligned to it. */
  private async openDownloadsPanel(): Promise<void> {
    const recent = await call<unknown[]>("downloads_recent").catch(() => []);
    const r = this.downloads.getBoundingClientRect();
    void call("overlay_show", {
      kind: "downloads",
      rect: { x: r.right - 360, y: this.getBoundingClientRect().bottom + 4, w: 360, h: downloadsPanelHeight(recent.length) },
      data: {},
    });
  }

  /** The active profile's avatar, right before ⋮, once the profiles are known; not in an incognito tab. */
  private hasProfiles = false;
  private readonly profile = h("button", { class: "icon-button profile-button", type: "button", hidden: true, "aria-haspopup": "dialog", onclick: () => void this.openProfiles() });

  /** The active profile changed: another one, or its name or colour. */
  setProfile(list: ProfileList): void {
    const active = list.profiles.find((p) => p.id === list.active);
    this.hasProfiles = !!active;
    this.profile.hidden = !this.hasProfiles || !!this.tab?.incognito;
    if (!active) return;
    const label = t("profile_x", profileName(active));
    this.profile.replaceChildren(avatar(active));
    this.profile.setAttribute("aria-label", label);
    this.profile.title = label;
  }

  /** The panel closed from inside: the keyboard is back on what opened it. */
  focusProfile(): void {
    this.profile.focus();
  }

  /** The profile panel in the overlay, under the avatar, right-aligned to it. */
  private async openProfiles(): Promise<void> {
    const list = await call<ProfileList>("profiles_list").catch(() => null);
    if (!list) return;
    const r = this.profile.getBoundingClientRect();
    void call("overlay_show", {
      kind: "profiles",
      rect: { x: r.right - PROFILES_WIDTH, y: this.getBoundingClientRect().bottom + 4, w: PROFILES_WIDTH, h: profilesHeight(profileMenu(list)) },
      data: list,
    });
  }

  private readonly progress = h("span", { class: "progress", "aria-hidden": "true" });

  connectedCallback(): void {
    const form = h(
      "form",
      { class: "omnibox", role: "search", onsubmit: (e: Event) => this.submit(e) },
      this.site,
      this.input,
      this.shown,
      this.zoomButton,
      this.readerButton,
      this.speakButton,
      this.speedButton,
      this.star,
      this.mic,
    );
    this.mic.append(icon("mic"));
    const suggest = new Suggest(this.input, form, () => this.tab, (text) => void this.go(text));
    this.suggest = suggest;
    this.input.addEventListener("focus", () => {
      this.editing(true);
      void suggest.focus();
    });
    this.input.addEventListener("blur", () => {
      this.editing(false);
      suggest.blurred();
    });
    this.input.addEventListener("input", () => {
      this.dirty = true;
      suggest.changed();
    });
    this.input.addEventListener("keydown", (e) => {
      if (suggest.key(e)) return;
      if (e.key === "Escape") {
        this.dirty = false;
        this.input.value = this.tab?.url === "about:blank" ? "" : (this.tab?.url ?? "");
        this.input.blur();
      }
    });
    this.shown.addEventListener("click", () => this.focusOmnibox());
    // The voice pauses when the window is hidden (a click into the page only blurs the chrome);
    // play goes on from the chunk that was speaking.
    document.addEventListener("visibilitychange", () => {
      if (document.hidden) this.speech.pause();
    });
    window.speechSynthesis?.addEventListener?.("voiceschanged", () => this.renderSpeech());
    this.shortcut.addEventListener("click", () => {
      if (this.shortcutKind === "share") this.run("page_share");
      else if (this.shortcutKind === "voice") toggleVoice();
    });
    const menu = this.button("more-vert", t("more_options"), () => void call("chrome_menu"));
    this.shield.replaceChildren(icon("shield"), this.shieldBadge);
    this.downloads.replaceChildren(icon("download"));
    this.replaceChildren(this.back, this.forward, this.reload, this.home, form, this.message, this.noteAction, this.shield, this.downloads, this.shortcut, this.profile, menu, this.progress);
  }

  private async loadSpeech(id: number): Promise<void> {
    try {
      const s = await call<{ chunks: string[]; lang: string }>("reader_speech", { id });
      if (this.speechTab === id) this.speech.load(s.chunks, s.lang);
    } catch {
      // Not in simplified view any more: the control stays hidden.
    }
    this.renderSpeech();
  }

  private renderSpeech(): void {
    const shown = this.speechTab !== null && this.speech.count > 0 && this.speech.available;
    this.speakButton.hidden = !shown;
    this.speedButton.hidden = !shown;
    if (!shown) return;
    const label = this.speech.speaking ? t("pause_reading") : t("read_aloud");
    this.speakButton.replaceChildren(icon(this.speech.speaking ? "pause" : "volume-up"));
    this.speakButton.setAttribute("aria-label", label);
    this.speakButton.setAttribute("aria-pressed", String(this.speech.speaking));
    this.speakButton.title = label;
    this.speedButton.textContent = speedLabel(this.speech.speed);
    this.speedButton.setAttribute("aria-label", t("reading_speed"));
    this.speedButton.title = t("reading_speed");
  }

  render(tab: TabInfo | null): void {
    if (tab?.id !== this.tab?.id) this.dirty = false;
    const changed = tab?.url !== this.tab?.url || tab?.id !== this.tab?.id;
    this.tab = tab;
    this.classList.toggle("incognito", tab?.incognito ?? false);
    this.classList.toggle("loading", tab?.loading ?? false);
    this.profile.hidden = !this.hasProfiles || !!tab?.incognito;
    this.back.disabled = !tab?.can_back;
    this.forward.disabled = !tab?.can_forward;
    this.reload.replaceChildren(icon(tab?.loading ? "close" : "refresh"));
    this.reload.setAttribute("aria-label", tab?.loading ? t("stop_loading") : t("reload"));
    this.reload.title = tab?.loading ? t("stop_loading") : t("reload");
    this.shortcut.disabled = this.shortcutKind === "share" && !/^https?:\/\//.test(tab?.url ?? "");
    if (changed && !this.dirty) void this.showAddress();
    this.renderSite(tab);
    if (changed) void this.renderStar();
    const reader = readerState(tab);
    this.readerButton.hidden = !reader.shown;
    if (reader.shown) {
      this.readerButton.replaceChildren(icon("reader"));
      this.readerButton.classList.toggle("on", reader.on);
      const label = reader.on ? t("close_simplified_view") : t("show_simplified_view");
      this.readerButton.setAttribute("aria-label", label);
      this.readerButton.setAttribute("aria-pressed", String(reader.on));
      this.readerButton.title = label;
    }
    // Reader exit and tab switch stop the voice; a new article is asked for.
    const reading = reader.on && tab ? tab.id : null;
    if (reading !== this.speechTab) {
      this.speechTab = reading;
      this.speech.load([], "");
      if (reading !== null) void this.loadSpeech(reading);
    }
    this.renderSpeech();
    const zoom = tab?.zoom ?? 0;
    this.zoomButton.hidden = !zoomShown(zoom);
    if (zoomShown(zoom)) {
      const label = `${t("zoom_reset_to_default")} (${t("x_percent", String(zoom))})`;
      this.zoomButton.replaceChildren(icon("zoom-in"));
      this.zoomButton.setAttribute("aria-label", label);
      this.zoomButton.title = label;
    }
  }

  /** The star as the page is: filled when bookmarked; hidden off web pages. */
  async renderStar(): Promise<void> {
    const url = this.tab?.url ?? "";
    const web = /^https?:\/\//.test(url) && !this.tab?.problem;
    this.star.hidden = !web;
    if (!web) return;
    this.bookmarked = await core<boolean>("bookmarks.isBookmarked", { url }).catch(() => false);
    if ((this.tab?.url ?? "") !== url) return;
    this.star.replaceChildren(icon(this.bookmarked ? "star-fill" : "star"));
    this.star.classList.toggle("on", this.bookmarked);
    const label = this.bookmarked ? t("edit_bookmark") : t("bookmark_this_page");
    this.star.setAttribute("aria-label", label);
    this.star.title = label;
  }

  private async starClicked(): Promise<void> {
    const tab = this.tab;
    if (!tab) return;
    if (this.bookmarked) return this.editBookmark();
    try {
      await core("bookmarks.addBookmark", { parent_id: null, url: tab.url, title: tab.title.trim() || tab.url });
      this.note(t("bookmarked"));
    } catch {
      this.note(t("could_not_save_the_bookmark"));
    }
    void this.renderStar();
  }

  /** The edit sheet (name, folder, Delete, Save) in the overlay, under the star. */
  async editBookmark(): Promise<void> {
    const tab = this.tab;
    if (!tab) return;
    const node = await core<{ id: number; title: string; parent_id: number | null } | null>("bookmarks.findBookmark", { url: tab.url }).catch(() => null);
    if (!node) return void this.starClicked();
    const folders = await core<{ id: number; title: string }[]>("bookmarks.listFolders").catch(() => []);
    const r = this.star.getBoundingClientRect();
    void call("overlay_show", {
      kind: "bookmark",
      rect: { x: r.right - 320, y: r.bottom + 10, w: 320, h: 236 },
      data: { id: node.id, title: node.title, parent_id: node.parent_id, folders },
    });
  }

  /** The edit sheet saved or deleted the bookmark. */
  bookmarkChanged(action: string): void {
    if (action === "removed") this.note(t("bookmark_removed"));
    void this.renderStar();
  }

  /** A download started, finished, failed or waits for Wi-Fi (main.ts). */
  downloadEvent(state: "started" | "done" | "failed" | "waiting"): void {
    if (state !== "waiting") this.running = Math.max(0, this.running + (state === "started" ? 1 : -1));
    this.downloads.hidden = false;
    this.downloads.classList.toggle("running", this.running > 0);
  }

  /** Another profile opened: the Downloads button tells of its downloads, `running` of them on their
   * way, and a note about the old one's goes (its button would open this one's file or tab). */
  profileOpened(running: number): void {
    this.clearNote();
    this.running = running;
    this.downloads.hidden = running === 0;
    this.downloads.classList.toggle("running", running > 0);
  }

  private renderSite(tab: TabInfo | null): void {
    const url = tab?.url ?? "";
    const web = url.startsWith("http://") || url.startsWith("https://");
    this.site.hidden = !web || !!tab?.problem;
    this.shield.hidden = this.site.hidden;
    if (!tab || this.site.hidden) return;
    const secure = url.startsWith("https://");
    this.site.classList.toggle("insecure", !secure);
    this.site.replaceChildren(icon(secure ? "tune" : "gpp-maybe"));
    const label = secure ? t("connection_is_secure_site_information") : t("not_secure_site_information");
    this.site.setAttribute("aria-label", label);
    this.site.title = label;
    // The shield: the count as its badge (it was on the site button before P1).
    const count = tab.blocked;
    const badge = tab.site_enabled ? badgeText(count) : "";
    this.shieldBadge.hidden = badge === "";
    this.shieldBadge.textContent = badge;
    this.shield.classList.toggle("off", !tab.site_enabled);
    const detail = !tab.site_enabled ? t("ad_blocking_is_off_for_this") : count === 0 ? t("no_ads_blocked_on_this_page") : plural("ads_blocked_on_page", count);
    this.shield.setAttribute("aria-label", `${t("ad_blocking")}. ${detail}`);
    this.shield.title = detail;
  }

  private noteTimer = 0;
  /** The note's button (Show), beside it while the note is up. */
  private readonly noteAction = h("button", { class: "note-action", type: "button", hidden: true });

  /**
   * A short note beside the omnibox (Pop-up ad blocked, Downloaded x), gone after 3 s, or 6 s
   * when it has a button, so there is time to reach it.
   */
  note(text: string, action?: { label: string; run: () => void }, ms = action ? 6000 : 3000): void {
    window.clearTimeout(this.noteTimer);
    this.message.classList.add("note");
    this.message.textContent = text;
    this.noteAction.hidden = !action;
    this.noteAction.textContent = action?.label ?? "";
    this.noteAction.onclick = action
      ? () => {
          action.run();
          this.clearNote();
        }
      : null;
    this.noteTimer = window.setTimeout(() => {
      if (this.message.textContent === text) this.clearNote();
    }, ms);
  }

  private clearNote(): void {
    window.clearTimeout(this.noteTimer);
    this.message.classList.remove("note");
    this.message.textContent = "";
    this.noteAction.hidden = true;
    this.noteAction.onclick = null;
  }

  /** The new tab page's search box: its text goes on in the omnibox, caret at the end. */
  typeInto(text: string): void {
    this.input.focus();
    this.input.value = text;
    this.dirty = true;
    this.input.setSelectionRange(text.length, text.length);
    this.input.dispatchEvent(new Event("input"));
  }

  /** Voice search works here: the omnibox shows the mic. */
  setVoice(on: boolean): void {
    this.mic.hidden = !on;
  }

  /** A `voice` event: what was heard goes into the omnibox (nothing loads until Enter). */
  heard(text: string, done: boolean): void {
    setListening(!done);
    this.mic.classList.toggle("on", !done);
    this.mic.setAttribute("aria-pressed", String(!done));
    if (this.shortcutKind === "voice") {
      this.shortcut.classList.toggle("on", !done);
      this.shortcut.setAttribute("aria-pressed", String(!done));
    }
    const value = voiceText(this.input.value, text);
    if (value !== this.input.value) this.typeInto(value);
  }

  /** Settings' toolbar button, at start and after each save (the `toolbar-button` event). */
  setShortcut(stored: string, voice: boolean): void {
    const kind = shortcutShown(stored, voice);
    this.shortcutKind = kind;
    this.shortcut.hidden = kind === null;
    this.shortcut.classList.remove("on");
    if (kind === "voice") this.shortcut.setAttribute("aria-pressed", "false");
    else this.shortcut.removeAttribute("aria-pressed");
    if (kind === null) return;
    const label = kind === "share" ? t("share") : t("search_by_voice");
    this.shortcut.replaceChildren(icon(kind === "share" ? "share" : "mic"));
    this.shortcut.setAttribute("aria-label", label);
    this.shortcut.title = label;
    this.render(this.tab);
  }

  /** ⌘/Ctrl+L, New tab: the full address, selected, ready to type over. */
  focusOmnibox(): void {
    this.input.focus();
    this.input.select();
  }

  private button(name: string, label: string, onclick: () => void): HTMLButtonElement {
    return h("button", { class: "icon-button", type: "button", "aria-label": label, title: label, onclick }, icon(name));
  }

  private run(command: string): void {
    if (this.tab) void call(command, { id: this.tab.id });
  }

  private editing(on: boolean): void {
    this.classList.toggle("editing", on);
    if (on) this.clearNote();
    else if (!this.dirty) void this.showAddress();
  }

  private async showAddress(): Promise<void> {
    const url = this.tab?.url ?? "";
    const blank = !url || url === "about:blank";
    this.classList.toggle("has-address", !blank);
    this.input.value = blank ? "" : url;
    this.shown.replaceChildren();
    if (blank) return;
    if (url.startsWith("ctbrowser://")) {
      this.shown.replaceChildren(h("span", { class: "domain" }, url));
      return;
    }
    // A page from Download page: its path means little, the chip says what it is (Android).
    if (this.tab?.offline) {
      this.shown.replaceChildren(h("span", { class: "chip" }, t("offline_copy")), h("span", { class: "domain" }, offlineName(url)));
      return;
    }
    try {
      const d = await core<DisplayUrl>("omnibox.displayUrl", { url });
      this.shown.replaceChildren(
        h("span", { class: "muted" }, d.sub),
        h("span", { class: "domain" }, d.domain),
        h("span", { class: "muted" }, d.rest),
      );
    } catch {
      this.shown.replaceChildren(h("span", { class: "domain" }, url));
    }
  }

  /** What the overlay's suggestion list says (a row picked, the link copied, Edit address). */
  suggestEvent(e: { action: string; index?: number }): void {
    this.suggest?.event(e);
  }

  /** The overlay closed the list itself (a resize, a tab change). */
  suggestClosed(): void {
    if (this.suggest) this.suggest.open = false;
  }

  /** Opens what a suggestion row stands for, in the active tab. */
  private async go(text: string): Promise<void> {
    if (!this.tab || !text) return;
    try {
      await call("tab_navigate", { id: this.tab.id, input: text });
      this.dirty = false;
      this.input.blur();
    } catch (error) {
      this.message.textContent = String(error);
    }
  }

  private async submit(event: Event): Promise<void> {
    event.preventDefault();
    const text = this.input.value.trim();
    if (!this.tab || !text) return;
    this.suggest?.close();
    try {
      await call("tab_navigate", { id: this.tab.id, input: text });
      this.dirty = false;
      this.input.blur();
    } catch (error) {
      this.clearNote();
      this.message.textContent = `Could not open that: ${String(error)}`;
    }
  }
}

customElements.define("ct-toolbar", Toolbar);
