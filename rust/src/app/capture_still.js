// Before each screenful of the picture is drawn, where the engine draws only what is in view. What stands
// still while the page scrolls would be in every screenful: a bar at the top stays in the first one only,
// one at the bottom in the last one only, and a sticky bar stays at its own place in the page. `back`
// undoes it all.
// Answers 'ready', 'wait' while images in view are on their way, 'moved' when the picture is to be begun
// again, or '' when it is no longer the page the picture was begun on. It is begun again at most twice:
// when the page shifted since the screenful before, or when at the last one its end is further down than at
// the first. A page that still shifts does so on every scroll, like one whose header gets smaller: what
// shifted is then moved back.
((first, last, back) => {
  const key = Symbol.for('ct.shot');
  if (!back && !window[Symbol.for('ct.capture')]) return ''; // capture.js readied another page
  if (first && !window[key]) window[key] = { changed: new Map(), marks: [], top: 0, high: 0, tall: 0, again: 2 };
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
  const root = document.documentElement;
  if (first && !changed.has(root)) {
    // The page's own place stays where it was scrolled to.
    change(root, { 'overflow-anchor': 'none', 'margin-top': getComputedStyle(root).marginTop });
  }
  // Inside such a box `fixed` scrolls along. Chromium says so with `offsetParent`, WebKit does not.
  const held = (e) => {
    for (let p = e.parentElement || e.getRootNode().host; p; p = p.parentElement || p.getRootNode().host) {
      const s = getComputedStyle(p);
      if ([s.transform, s.translate, s.scale, s.rotate, s.perspective, s.filter].some((v) => v && v !== 'none')
        || /transform|perspective|filter/.test(s.willChange) || /paint|layout|strict|content/.test(s.contain)) return true;
    }
    return false;
  };
  const visit = (root) => {
    for (const e of root.querySelectorAll('*')) {
      if (e.shadowRoot) visit(e.shadowRoot);
      if (!e.style) continue;
      const { position } = getComputedStyle(e);
      if (position === 'sticky') {
        change(e, { position: 'relative', top: 'auto', right: 'auto', bottom: 'auto', left: 'auto' });
      } else if (position === 'fixed' && !e.offsetParent && !held(e)) {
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
  const tall = (document.scrollingElement || root).scrollHeight;
  if (first && !shot.tall) shot.tall = tall;
  if ([...document.images].some(coming)) return 'wait';
  // A list without an end grows by more than two screenfuls at a time: its end is not waited for.
  let moved = last && tall - shot.tall > 1 && tall - shot.tall < 2 * innerHeight;
  // Two things at the end of the screenful before that are both as far from where they were, or the only
  // one there: the page shifted. What stands still moved as far as the page was scrolled.
  const at = (e) => e.getBoundingClientRect().top + scrollY;
  if (!first) {
    const by = shot.marks.filter(([e]) => e.isConnected).map(([e, y]) => at(e) - y)
      .filter((d) => Math.abs(d - (scrollY - shot.top)) > 1.5);
    const like = (d) => by.filter((other) => Math.abs(other - d) <= 1).length;
    const shifts = by.filter((d) => Math.abs(d) > 1 && (by.length === 1 || like(d) > 1));
    moved = moved || shifts.length > 0;
    // One thing alone may move by itself: then the page is to have got longer or shorter by as much.
    const sure = shifts.length > 1 ? shifts.length * 2 > by.length : Math.abs(tall - shot.high - shifts[0]) <= 1;
    if (sure && !shot.again) {
      const margin = getComputedStyle(root).marginTop;
      const [e] = shot.marks.find(([e, y]) => Math.abs(at(e) - y - shifts[0]) <= 1);
      const from = at(e);
      change(root, { 'margin-top': `${parseFloat(margin) - shifts[0]}px` });
      // Not every page follows its own edge.
      if (Math.abs(at(e) - from + shifts[0]) > 1) change(root, { 'margin-top': margin });
    }
  }
  if (moved && shot.again) {
    shot.again--;
    shot.tall = 0;
    return 'moved';
  }
  const hidden = [...changed.keys()].filter((e) => e !== root);
  const found = new Set();
  for (const y of [8, 60, 120]) {
    for (const x of [0.2, 0.5, 0.8]) {
      const e = document.elementsFromPoint(innerWidth * x, innerHeight - y).find((e) => !hidden.some((h) => h.contains(e)));
      if (e) found.add(e);
    }
  }
  // What is around another one stays where it is when the page shifts inside it.
  shot.marks = [...found].filter((e) => ![...found].some((other) => other !== e && e.contains(other))).map((e) => [e, at(e)]);
  shot.top = scrollY;
  shot.high = tall;
  return 'ready';
})
