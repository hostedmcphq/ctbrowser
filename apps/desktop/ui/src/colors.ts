// The six colours to pick from (DESIGN.md: a tab group's, and a profile's): one round swatch each,
// the picked one ringed.
import { h } from "./dom.js";
import { groupColor } from "./groups.js";
import { t } from "./i18n.js";

/** The colours' names, in the order of `groupColor`. */
export function colorNames(): string[] {
  return [t("color_blue"), t("color_purple"), t("color_brown"), t("color_teal"), t("color_rose"), t("color_green")];
}

/** The swatches with `current` ringed; `pick` gets the one the person presses. */
export function colorRow(current: number, pick: (color: number) => void): HTMLElement {
  const dark = matchMedia("(prefers-color-scheme: dark)").matches;
  const swatches = colorNames().map((name, i) =>
    h("button", {
      class: "ge-color",
      type: "button",
      role: "radio",
      "data-color": String(i),
      "aria-label": name,
      title: name,
      "aria-checked": String(i === current),
      onclick: () => {
        for (const s of swatches) s.setAttribute("aria-checked", String(s === swatches[i]));
        pick(i);
      },
    }),
  );
  swatches.forEach((s, i) => s.style.setProperty("--swatch", groupColor(i, dark)));
  return h("div", { class: "ge-colors", role: "radiogroup" }, ...swatches);
}
