// The strip's selection (P4 Task 3; Chrome's multi-select): ⌘-click (Ctrl elsewhere) toggles a tab,
// and the active tab joins the first time, since it is part of what the person is gathering;
// Shift-click selects the run from the active tab to the clicked one; a plain click clears it.

/** The selection after a click on tab `id`, with `order` the strip's tabs and `active` its active one. */
export function clicked(
  sel: ReadonlySet<number>,
  order: number[],
  active: number,
  id: number,
  mods: { toggle: boolean; range: boolean },
): Set<number> {
  if (mods.range) {
    const a = order.indexOf(active);
    const b = order.indexOf(id);
    if (a < 0 || b < 0) return new Set([id]);
    return new Set(order.slice(Math.min(a, b), Math.max(a, b) + 1));
  }
  if (mods.toggle) {
    const next = new Set(sel);
    if (next.size === 0 && id !== active) next.add(active);
    if (next.has(id)) next.delete(id);
    else next.add(id);
    return next;
  }
  return new Set();
}

/** The tabs the tab menu opened on `id` acts on: the selection, in strip order, when `id` is in
 * it; else `id` alone. */
export function menuTargets(sel: ReadonlySet<number>, order: number[], id: number): number[] {
  return sel.has(id) ? order.filter((t) => sel.has(t)) : [id];
}
