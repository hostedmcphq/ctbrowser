// Readies a page for a picture of all of it. Asked again and again: '' while it works, then, with the
// page at its top, the size of the page in CSS pixels. Asked with `back`, it puts the page back.
((ms, back) => {
  const key = Symbol.for('ct.capture');
  const root = document.scrollingElement || document.documentElement;
  const go = (left, top) => scrollTo({ left, top, behavior: 'instant' });
  let state = window[key];
  if (back) {
    delete window[key];
    if (state) go(state.x, state.y);
    return '';
  }
  if (!state) {
    state = window[key] = { x: scrollX, y: scrollY, size: '' };
    const pause = (time) => new Promise((done) => setTimeout(done, time));
    // One in a closed menu or a folded part never loads, and is not in the picture.
    const shown = (i) => i.getClientRects().length && (!i.checkVisibility || i.checkVisibility());
    const missing = () => [...document.images].some((i) => !i.complete && shown(i));
    (async () => {
      const end = Date.now() + ms;
      // As long at each place as there is time for: many pages load only what stays in view.
      const stay = Math.min(250, Math.max(100, (ms * innerHeight) / root.scrollHeight));
      for (let top = 0; top < root.scrollHeight && Date.now() < end && window[key] === state; top += innerHeight) {
        go(0, top);
        await pause(stay);
      }
      for (let i = 0; i < 15 && missing(); i++) await pause(100);
      if (window[key] !== state) return;
      go(0, 0);
      await pause(100);
      // What fades or slides in as it comes into view is there at once.
      for (const a of document.getAnimations()) {
        if (a.playState === 'running' && a.effect.getComputedTiming().endTime < Infinity) a.finish();
      }
      state.size = JSON.stringify([root.clientWidth, root.scrollHeight]);
    })();
  }
  return state.size;
})
