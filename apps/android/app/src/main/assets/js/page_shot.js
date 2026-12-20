// Full-page screenshot (PageShot.kt), before each screenful is drawn. What stands still while the page
// scrolls would be in every screenful: a bar at the top stays in the first one only, one at the bottom
// in the last one only, and a sticky bar stays at its own place in the page. `back` undoes it all.
// Answers 'ready', 'wait' while images in view are on their way, 'moved' when the page shifted since the
// screenful before, or '' when it is no longer the page the picture was begun on.
((first, last, back) => {
  const key = Symbol.for('ct.shot');
  if (first && !window[key]) window[key] = { changed: new Map(), marks: [], top: 0 };
  const shot = window[key];
  if (!shot) return '';
  const { changed } = shot;
  const undo = (e) => {
    const { bare, styles } = changed.get(e);
    changed.delete(e);
    for (const [name, value, priority] of styles) {
      if (value) e.style.setProperty(name, value, priority);
      else e.style.removeProperty(name);
      // Taken in before its transition is back, or it would fade in.
      if (name === 'opacity') getComputedStyle(e).opacity;
    }
    if (bare && !e.getAttribute('style')) e.removeAttribute('style');
  };
  const change = (e, styles) => {
    if (!changed.has(e)) {
      changed.set(e, {
        bare: !e.hasAttribute('style'),
        styles: Object.keys(styles).map((n) => [n, e.style.getPropertyValue(n), e.style.getPropertyPriority(n)]),
      });
    }
    for (const name in styles) e.style.setProperty(name, styles[name], 'important');
  };
  if (back) {
    for (const e of [...changed.keys()]) undo(e);
    delete window[key];
    return '';
  }
  const visit = (root) => {
    for (const e of root.querySelectorAll('*')) {
      if (e.shadowRoot) visit(e.shadowRoot);
      if (!e.style) continue;
      const { position } = getComputedStyle(e);
      if (position === 'sticky') {
        change(e, { position: 'relative', top: 'auto', right: 'auto', bottom: 'auto', left: 'auto' });
      } else if (position === 'fixed' && !e.offsetParent) {
        const low = e.getBoundingClientRect().top > innerHeight / 2;
        if (!(low ? last : first)) change(e, { opacity: '0', transition: 'none', animation: 'none' });
        else if (changed.has(e)) undo(e);
      }
    }
  };
  visit(document);
  // What fades or slides in as it comes into view is there at once.
  for (const a of document.getAnimations()) {
    if (a.playState === 'running' && a.effect.getComputedTiming().endTime < Infinity) a.finish();
  }
  const coming = (i) => {
    if (i.complete || (i.checkVisibility && !i.checkVisibility())) return false; // folded away, it never loads
    const { top, bottom, width } = i.getBoundingClientRect();
    return width > 0 && bottom > 0 && top < innerHeight;
  };
  if ([...document.images].some(coming)) return 'wait';
  // Two things at the end of the screenful before that are both as far from where they were, or the only
  // one there: the page shifted. What stands still moved as far as the page was scrolled.
  const at = (e) => e.getBoundingClientRect().top + scrollY;
  if (!first) {
    const by = shot.marks.filter(([e]) => e.isConnected).map(([e, y]) => Math.round(at(e) - y))
      .filter((d) => Math.abs(d - (scrollY - shot.top)) > 1);
    if (by.some((d, i) => Math.abs(d) > 1 && (by.length === 1 || by.indexOf(d) !== i))) return 'moved';
  }
  const hidden = [...changed.keys()];
  const found = new Set();
  for (const y of [8, 60, 120]) {
    for (const x of [0.2, 0.5, 0.8]) {
      const e = document.elementsFromPoint(innerWidth * x, innerHeight - y).find((e) => !hidden.some((h) => h.contains(e)));
      if (e) found.add(e);
    }
  }
  shot.marks = [...found].map((e) => [e, at(e)]);
  shot.top = scrollY;
  return 'ready';
})
