// Tab groups in the strip (P4 Task 4): the six colours in Android's order (TabGroups.kt), lifted
// on dark chrome so a dot keeps 3:1 against the bar, and which tabs a collapsed group hides.
import type { TabGroup, TabInfo } from "./types.js";

const COLORS = [0x34557a, 0x6b4e71, 0x8a4f2a, 0x2e6a80, 0x7a4148, 0x4a6633];

/** Group colour `index` (clamped to the six) as `#rrggbb`; on dark chrome each channel moves 30 %
 * toward white. */
export function groupColor(index: number, dark: boolean): string {
  const c = COLORS[Math.max(0, Math.min(COLORS.length - 1, index))];
  const lift = (v: number) => (dark ? v + Math.round((255 - v) * 0.3) : v);
  const channels = [(c >> 16) & 0xff, (c >> 8) & 0xff, c & 0xff].map(lift);
  return "#" + channels.map((v) => v.toString(16).padStart(2, "0")).join("");
}

/** A tab a collapsed group keeps out of the strip: every one of its tabs but the active one. */
export function hiddenByGroup(
  tab: Pick<TabInfo, "id" | "group">,
  groups: Pick<TabGroup, "id" | "collapsed">[],
  active: number | null,
): boolean {
  if (tab.group === null || tab.id === active) return false;
  return groups.some((g) => g.id === tab.group && g.collapsed);
}
