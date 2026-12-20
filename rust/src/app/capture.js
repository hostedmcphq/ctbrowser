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
    const pause = (time) => new Promise((done) => setTimeout(done, time));
    // Where an image is, in view or not. One in a closed menu or a folded part is nowhere: it may never load,
    // and is not in the picture.
    const box = (i) => i.getClientRects().length && (!i.checkVisibility || i.checkVisibility()) && i.getBoundingClientRect();
    state = window[key] = { x: scrollX, y: scrollY, size: '', since: new Map(), box };
    // On its way with no room kept for it: what is below moves down once it is there. The others are
    // waited for where they are, before that screenful is drawn.
    const missing = () => [...document.images].some((i) => !i.complete && i.height < 40 && box(i));
    // Those that load only once they are near load from now on, all at the same time. And since when each is
    // on its way (capture_still.js).
    const hurry = () => {
      for (const i of document.images) {
        if (i.complete || state.since.has(i)) continue;
        const { left, right } = box(i) || {};
        if (!(right > 0 && left < innerWidth)) continue;
        i.loading = 'eager';
        state.since.set(i, Date.now());
      }
    };
    // In view, and still without the picture that its `data-src` names: many pages give it one only when
    // it stays in view, or give it to what is around it. One that got none is not waited for at the next place.
    const given = new Set();
    const waiting = () => [...document.images].filter((i) => {
      if (given.has(i) || !/^(data:|$)/.test(i.currentSrc) || !Object.keys(i.dataset).some((n) => /src|lazy|original/i.test(n))) return false;
      const { top, bottom } = box(i.getClientRects().length ? i : i.parentElement || i) || {};
      return bottom > 0 && top < innerHeight;
    });
    // What the page asks for meanwhile, and when: its next part may come with it.
    const asked = new Map();
    const ask = () => {
      const one = {};
      asked.set(one, Date.now());
      return () => asked.delete(one);
    };
    const coming = () => [...asked.values()].some((at) => Date.now() - at < 1000);
    const { fetch } = window;
    const { send } = XMLHttpRequest.prototype;
    const fetching = function (...args) {
      const answer = fetch.apply(this, args);
      const done = ask();
      Promise.resolve(answer).then(done, done);
      return answer;
    };
    const sending = function (...args) {
      this.addEventListener('loadend', ask(), { once: true });
      return send.apply(this, args);
    };
    let added = false;
    const watch = new MutationObserver((all) => {
      added = added || all.some((m) => [...m.addedNodes].some((n) => n.nodeType === 1));
    });
    (async () => {
      const end = Date.now() + ms;
      // At each place until nothing more is added there, and no longer than there is time for.
      const stay = Math.min(150, Math.max(100, (ms * innerHeight) / root.scrollHeight));
      watch.observe(document, { childList: true, subtree: true });
      window.fetch = fetching;
      XMLHttpRequest.prototype.send = sending;
      // At the end until the page has kept its length for a moment: many load their next part only there.
      for (let top = 0, same = 0, tall = 0, since = 0; same < 8 && Date.now() < end && window[key] === state;) {
        go(0, top);
        hurry();
        if (top + innerHeight < root.scrollHeight) {
          for (let left = stay; left > 0; left -= 50) {
            added = false;
            await pause(50);
            if (!added && !waiting().length) break;
          }
          waiting().forEach((i) => given.add(i));
          top += innerHeight;
          same = 0;
          since = Date.now();
        } else {
          await pause(50);
          if (tall !== root.scrollHeight) since = Date.now();
          // What never comes does not take all the time there is.
          const on = Date.now() - since < 1500 && (coming() || missing());
          same = tall === root.scrollHeight && !on ? same + 1 : 0;
        }
        tall = root.scrollHeight;
      }
      watch.disconnect();
      if (window.fetch === fetching) window.fetch = fetch;
      if (XMLHttpRequest.prototype.send === sending) XMLHttpRequest.prototype.send = send;
      if (window[key] !== state) return;
      go(0, 0);
      await pause(50);
      // What fades or slides in as it comes into view is there at once.
      for (const a of document.getAnimations()) {
        if (a.playState === 'running' && a.effect.getComputedTiming().endTime < Infinity) a.finish();
      }
      state.size = JSON.stringify([root.clientWidth, root.scrollHeight]);
    })();
  }
  return state.size;
})
