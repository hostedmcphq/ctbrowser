// Before each screenful of the picture is drawn, where the engine draws only what is in view. What stands
// still while the page scrolls would be in every screenful: a bar at the top stays in the first one only,
// one at the bottom in the last one only, and a sticky bar stays at its own place in the page. `back`
// undoes it all.
// Answers 'ready', 'soon' while the page has yet to hear of the scroll or the engine to decode an image,
// 'wait' while images in view are on their way, 'moved' when the picture is to be begun again, 'longer' when
// at the last screenful the end of the page is further down than it was and the picture is to go on to there,
// or '' when it is no longer the page the picture was begun on. What shifted since the screenful before is
// moved back where that is sure, and is 'moved' where it is not: twice at most.
((first, last, back) => {
  const key = Symbol.for('ct.shot');
  const { since, box } = window[Symbol.for('ct.capture')] || {};
  if (!back && !since) return ''; // capture.js readied another page
  if (first && !window[key]) {
    const shot = {
      changed: new Map(), marks: [], top: 0, high: 0, tall: 0, edge: '', again: 2, more: 3, at: 0, asked: 0,
      views: [], next: [], backgrounds: new Map(), decoded: new Map(), looked: 0, place: 0, loaded: 0, came: 0, never: false,
    };
    shot.heard = () => { shot.at = scrollY; };
    addEventListener('scroll', shot.heard); // after what the page itself does about it
    window[key] = shot;
  }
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
    removeEventListener('scroll', shot.heard);
    delete window[key];
    return '';
  }
  // Some pages keep the event to themselves.
  if (!first && scrollY !== shot.top && scrollY !== shot.at && shot.asked++ < 5) return 'soon';
  const root = document.documentElement;
  if (first && !changed.has(root)) {
    // The page's own place stays where it was scrolled to.
    shot.edge = getComputedStyle(root).marginTop;
    change(root, { 'overflow-anchor': 'none', 'margin-top': shot.edge });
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
  // Where an image in view belongs, or one of the next screenful. One of 1 px only counts the visit.
  const list = ({ left, top, right, bottom, width }) => {
    if (!(width > 1 && right > 0 && left < innerWidth && bottom >= 0 && top < 2 * innerHeight)) return null;
    return top < innerHeight ? shot.views : shot.next;
  };
  // For a background an image with the same address, which is there once that is.
  const background = (url) => {
    if (!shot.backgrounds.has(url)) {
      const i = document.createElement('img');
      i.src = url;
      shot.backgrounds.set(url, i);
    }
    return shot.backgrounds.get(url);
  };
  const visit = (root) => {
    for (const e of root.querySelectorAll('*')) {
      if (e.shadowRoot) visit(e.shadowRoot);
      if (!e.style) continue;
      const { position, backgroundImage } = getComputedStyle(e);
      if (backgroundImage.includes('url(')) {
        const images = list(e.getBoundingClientRect());
        if (images) for (const [, url] of backgroundImage.matchAll(/url\("(.*?)"\)/g)) images.push(background(url));
      }
      if (position === 'sticky') {
        change(e, { position: 'relative', top: 'auto', right: 'auto', bottom: 'auto', left: 'auto' });
      } else if (position === 'fixed' && !e.offsetParent && !held(e)) {
        const low = e.getBoundingClientRect().top > innerHeight / 2;
        if (!(low ? last : first)) change(e, { opacity: '0', transition: 'none', animation: 'none' });
        else if (changed.has(e)) undo(e);
      }
    }
  };
  const now = Date.now();
  // Asked again soon after, the page is as it was.
  if (scrollY !== shot.place || now - shot.looked > 300) {
    shot.place = scrollY;
    shot.looked = now;
    shot.views = [];
    shot.next = [];
    for (const i of document.images) (list(box(i) || {}) || []).push(i);
    visit(document);
  }
  // What fades or slides in as it comes into view is there at once.
  for (const a of document.getAnimations()) {
    if (a.playState === 'running' && a.effect.getComputedTiming().endTime < Infinity) a.finish();
  }
  // One never comes when it has been on its way for long and no other came of late. Those seen only now get half
  // as long, and a moment once another one never came.
  const loaded = [...document.images, ...shot.backgrounds.values()].filter((i) => i.complete).length;
  if (loaded !== shot.loaded) {
    shot.loaded = loaded;
    shot.came = now;
    shot.never = false;
  }
  const late = shot.views.filter((i) => !i.complete);
  const coming = late.filter((i) => {
    if (!since.has(i)) since.set(i, now - (shot.never ? 2700 : 1500));
    return now - since.get(i) < 3000 || now - shot.came < 1500;
  });
  if (coming.length < late.length) shot.never = true;
  const tall = () => (document.scrollingElement || root).scrollHeight;
  if (first && !shot.tall) shot.tall = tall();
  if (coming.length) return 'wait';
  // One that is there but not decoded is left out of what the engine draws, and comes in later.
  // Those of the next screenful begin now, so they are ready by then.
  const decode = (i) => {
    const what = i.currentSrc;
    if (shot.decoded.has(what)) return;
    const done = () => shot.decoded.set(what, 0);
    shot.decoded.set(what, now);
    i.decode().then(done, done);
  };
  [...shot.views, ...shot.next].filter((i) => i.complete).forEach(decode);
  if (shot.views.some((i) => now - shot.decoded.get(i.currentSrc) < 500)) return 'soon';
  // How far each thing at the end of the screenful before is from where it was, the lowest first: with that one
  // the next screenful begins. What stands still moved as far as the page was scrolled.
  const at = (e) => e.getBoundingClientRect().top + scrollY;
  let moved = false;
  if (!first) {
    const [shift = 0, ...more] = shot.marks.filter(([e]) => e.isConnected).map(([e, y]) => at(e) - y)
      .filter((d) => Math.abs(d - (scrollY - shot.top)) > 1.5);
    const like = (d) => Math.abs(d - shift) <= 1;
    moved = Math.abs(shift) > 1;
    // One thing alone may have moved by itself, unless the page got longer or shorter by as much.
    if (moved && (more.some(like) || like(tall() - shot.high) || !shot.again)) {
      const margin = getComputedStyle(root).marginTop;
      const [e] = shot.marks.find(([e, y]) => e.isConnected && like(at(e) - y));
      const from = at(e);
      change(root, { 'margin-top': `${parseFloat(margin) - shift}px` });
      // Not every page follows its own edge.
      if (Math.abs(at(e) - from + shift) <= 1) moved = false;
      else change(root, { 'margin-top': margin });
    }
  }
  if (moved && shot.again) {
    shot.again--;
    shot.tall = 0;
    shot.decoded.clear();
    change(root, { 'margin-top': shot.edge });
    return 'moved';
  }
  // A list without an end grows by more than two screenfuls at a time: its end is not waited for.
  const longer = tall() - shot.tall;
  if (last && longer > 1 && longer < 2 * innerHeight && shot.more) {
    shot.more--;
    shot.tall = tall();
    return 'longer';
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
  shot.asked = 0;
  shot.high = tall();
  return 'ready';
})
