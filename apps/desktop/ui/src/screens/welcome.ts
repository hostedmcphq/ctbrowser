// The first run (ctbrowser://welcome, P4 Task 12; Android WelcomeScreen, DESIGN.md §7): the brand
// mark and wordmark, the blocking level, the search engine as six tiles, and Start browsing. Start
// saves the choices, marks the first run done and shows the new tab page in this tab.
import { call, core } from "../ipc.js";
import { h } from "../dom.js";
import { t } from "../i18n.js";
import { ENGINES, getSettings, setSetting } from "../settings.js";
import { activeTabId } from "./kit.js";
import { rebuild } from "./adblock.js";
import { startBrowsing } from "../firstrun.js";
import { registerScreen } from "./screen.js";

type Level = "standard" | "maximum";

/** The core's filter_preset value for a blocking level. */
export function presetOf(level: Level): string {
  return level === "maximum" ? "maksimal" : "standar";
}

const SVG = "http://www.w3.org/2000/svg";

function svg(viewBox: string, cls: string, ...shapes: [string, Record<string, string>][]): SVGSVGElement {
  const el = document.createElementNS(SVG, "svg");
  el.setAttribute("viewBox", viewBox);
  el.setAttribute("aria-hidden", "true");
  el.classList.add(cls);
  for (const [name, attrs] of shapes) {
    const shape = document.createElementNS(SVG, name);
    for (const [k, v] of Object.entries(attrs)) shape.setAttribute(k, v);
    el.append(shape);
  }
  return el;
}

/** The C and the keyhole, drawn from the icon's geometry (Android BrandMark): a ring of radius 27
 * and 15 open 34° either side of the right, the keyhole in saffron in both themes. */
function brandMark(): SVGSVGElement {
  return svg(
    "0 0 54 54",
    "brand-mark",
    ["path", { class: "brand-c", d: "M49.384 42.098A27 27 0 1 1 49.384 11.902L39.436 18.612A15 15 0 1 0 39.436 35.388Z" }],
    ["circle", { class: "brand-key", cx: "27", cy: "23", r: "6.2" }],
    ["path", { class: "brand-key", d: "M23.8 25H30.2L32 38H22Z" }],
  );
}

/** CTBrowser in Space Grotesk Bold as a path (tool/make_wordmark.py; Android drawable/wordmark.xml). */
function wordmark(): HTMLElement {
  const mark = svg("0 0 5107 728", "wordmark", ["path", { d: WORDMARK }]);
  return h("span", { class: "wordmark-box", role: "img", "aria-label": "CTBrowser" }, mark);
}

registerScreen("welcome", async (_sub, host) => {
  const s = await getSettings();
  let level: Level = s.filter_preset === "maksimal" ? "maximum" : "standard";
  let engine = ENGINES.some(([id]) => id === s.search_engine) ? s.search_engine : ENGINES[0][0];
  const levels: [Level, string, string][] = [
    ["standard", t("standard"), t("ads_trackers_cookie_notices_and_app")],
    ["maximum", t("maximum"), t("also_social_widgets_pop_ups_newsletter")],
  ];
  const note = h("p", { class: "welcome-note" });
  const levelButtons = levels.map(([id, label]) =>
    h("button", { type: "button", "data-level": id, onclick: () => pickLevel(id) }, label),
  );
  const pickLevel = (id: Level): void => {
    level = id;
    for (const b of levelButtons) b.setAttribute("aria-pressed", String(b.dataset.level === id));
    note.textContent = levels.find(([l]) => l === id)?.[2] ?? "";
  };
  const tiles = ENGINES.map(([id, name]) =>
    h(
      "button",
      { class: "welcome-engine", type: "button", role: "radio", "data-engine": id, onclick: () => pickEngine(id) },
      h("span", { class: "welcome-letter", "aria-hidden": "true" }, name.charAt(0)),
      h("span", { class: "welcome-engine-name" }, name),
    ),
  );
  const pickEngine = (id: string): void => {
    engine = id;
    for (const b of tiles) b.setAttribute("aria-checked", String(b.dataset.engine === id));
  };
  const start = h("button", { class: "button primary welcome-start", type: "button" }, t("start_browsing"));
  start.addEventListener("click", async () => {
    start.disabled = true;
    start.textContent = t("saving");
    try {
      await startBrowsing(presetOf(level) !== s.filter_preset, {
        engine: () => setSetting("search_engine", engine),
        preset: () => core("filters.setPreset", { preset: level === "maximum" ? "Maksimal" : "Standar" }),
        rebuild,
        // The level's lists that were never downloaded come now.
        update: () => void call("filters_update", { force: false }),
        finish: async () => {
          await setSetting("onboarding_done", true);
          await call("tab_blank", { id: activeTabId() });
        },
      });
    } catch {
      start.disabled = false;
      start.textContent = t("start_browsing");
    }
  });
  pickLevel(level);
  pickEngine(engine);
  const heading = (text: string): HTMLElement => h("h2", { class: "welcome-heading" }, text);
  host.append(
    h(
      "div",
      { class: "welcome" },
      h("div", { class: "welcome-brand" }, brandMark(), wordmark()),
      h("h1", { class: "welcome-title" }, t("pages_without_ads_from_the_first")),
      h("p", { class: "welcome-lead" }, t("ads_and_trackers_are_blocked_with")),
      heading(t("blocking_level")),
      h("div", { class: "segmented welcome-level", role: "group", "aria-label": t("blocking_level") }, ...levelButtons),
      note,
      heading(t("search_engine")),
      h("div", { class: "welcome-engines", role: "radiogroup", "aria-label": t("search_engine") }, ...tiles),
      start,
    ),
  );
});

const WORDMARK = "M282 728Q152 728 76 655.5Q0 583 0 448V280Q0 145 76 72.5Q152 0 282 0Q411 0 481.5 70.5Q552 141 552 264V270H422V260Q422 198 387.5 158Q353 118 282 118Q212 118 172 161Q132 204 132 278V450Q132 523 172 566.5Q212 610 282 610Q353 610 387.5 569.5Q422 529 422 468V450H552V464Q552 587 481.5 657.5Q411 728 282 728ZM822 714V134H618V14H1158V134H954V714ZM1228 714V598H1320V130H1228V14H1588Q1652 14 1699.5 35.5Q1747 57 1773.5 96.5Q1800 136 1800 191V201Q1800 249 1782 279.5Q1764 310 1739.5 326.5Q1715 343 1693 350V368Q1715 374 1741 390.5Q1767 407 1785.5 438Q1804 469 1804 519V529Q1804 587 1777 628.5Q1750 670 1702.5 692Q1655 714 1592 714ZM1452 594H1576Q1619 594 1645.5 573Q1672 552 1672 513V503Q1672 464 1646 443Q1620 422 1576 422H1452ZM1452 302H1574Q1615 302 1641.5 281Q1668 260 1668 223V213Q1668 175 1642 154.5Q1616 134 1574 134H1452ZM1916 714V218H2040V274H2058Q2069 244 2094.5 230Q2120 216 2154 216H2214V328H2152Q2104 328 2073 353.5Q2042 379 2042 432V714ZM2548 728Q2474 728 2415 698Q2356 668 2322 611Q2288 554 2288 474V458Q2288 378 2322 321Q2356 264 2415 234Q2474 204 2548 204Q2622 204 2681 234Q2740 264 2774 321Q2808 378 2808 458V474Q2808 554 2774 611Q2740 668 2681 698Q2622 728 2548 728ZM2548 616Q2606 616 2644 578.5Q2682 541 2682 471V461Q2682 391 2644.5 353.5Q2607 316 2548 316Q2490 316 2452 353.5Q2414 391 2414 461V471Q2414 541 2452 578.5Q2490 616 2548 616ZM2964 714 2894 218H3019L3063 629H3081L3145 218H3347L3411 629H3429L3473 218H3598L3528 714H3319L3255 303H3237L3173 714ZM3914 728Q3817 728 3755 686Q3693 644 3680 566L3796 536Q3803 571 3819.5 591Q3836 611 3860.5 619.5Q3885 628 3914 628Q3958 628 3979 612.5Q4000 597 4000 574Q4000 551 3980 538.5Q3960 526 3916 518L3888 513Q3836 503 3793 485.5Q3750 468 3724 437Q3698 406 3698 357Q3698 283 3752 243.5Q3806 204 3894 204Q3977 204 4032 241Q4087 278 4104 338L3987 374Q3979 336 3954.5 320Q3930 304 3894 304Q3858 304 3839 316.5Q3820 329 3820 351Q3820 375 3840 386.5Q3860 398 3894 404L3922 409Q3978 419 4023.5 435.5Q4069 452 4095.5 482.5Q4122 513 4122 565Q4122 643 4065.5 685.5Q4009 728 3914 728ZM4458 728Q4384 728 4327.5 696.5Q4271 665 4239.5 607.5Q4208 550 4208 472V460Q4208 382 4239 324.5Q4270 267 4326 235.5Q4382 204 4456 204Q4529 204 4583 236.5Q4637 269 4667 326.5Q4697 384 4697 460V503H4336Q4338 554 4374 586Q4410 618 4462 618Q4515 618 4540 595Q4565 572 4578 544L4681 598Q4667 624 4640.5 654.5Q4614 685 4570 706.5Q4526 728 4458 728ZM4337 409H4569Q4565 366 4534.5 340Q4504 314 4455 314Q4404 314 4374 340Q4344 366 4337 409ZM4809 714V218H4933V274H4951Q4962 244 4987.5 230Q5013 216 5047 216H5107V328H5045Q4997 328 4966 353.5Q4935 379 4935 432V714Z";
