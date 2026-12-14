// Element picker for "Block element" (docs/decisions/2026-12-07-setelan-via.md §5.1). Injected
// only when the person asks for it. The app evaluates it as (source)(post, token): `post` sends
// {token, selector, count} to the app's panel; the app drives it through window.__ctPicker.
(function (post, token) {
  'use strict';
  if (window.__ctPicker) window.__ctPicker.stop();
  var root = document.documentElement;
  var box = document.createElement('div');
  box.setAttribute('aria-hidden', 'true');
  box.style.cssText = 'position:fixed;z-index:2147483647;pointer-events:none;box-sizing:border-box;' +
    'border:2px solid #f5b301;background:rgba(245,179,1,.2);border-radius:2px;display:none;';
  root.appendChild(box);
  var path = [], at = -1, hidden = [];
  var events = ['click', 'mousedown', 'mouseup', 'pointerdown', 'pointerup'];

  // Names a site generates (hashes, counters, CSS-in-JS prefixes) change between visits.
  function stable(name) {
    if (!/^[A-Za-z][\w-]{0,39}$/.test(name) || /\d{3,}/.test(name)) return false;
    if (/^(css|sc|jsx|emotion|svelte|astro)-/i.test(name)) return false;
    var runs = name.split(/[-_]/);
    for (var i = 0; i < runs.length; i++) {
      if (runs[i].length >= 5 && /\d/.test(runs[i]) && /[a-z]/i.test(runs[i])) return false;
    }
    return true;
  }
  function esc(s) {
    return window.CSS && CSS.escape ? CSS.escape(s) : s.replace(/[^\w-]/g, '\\$&');
  }
  // One step of the path: #id when it looks stable, else the tag with up to two stable classes,
  // else the tag and its place among siblings of that tag.
  function step(el) {
    if (el.id && stable(el.id)) return { s: '#' + esc(el.id), id: true };
    var s = el.localName, cls = 0;
    for (var i = 0; i < el.classList.length && cls < 2; i++) {
      if (stable(el.classList[i])) { s += '.' + esc(el.classList[i]); cls++; }
    }
    if (!cls && el.parentElement) {
      var n = 0, k = 0;
      for (var c = el.parentElement.firstElementChild; c; c = c.nextElementSibling) {
        if (c.localName === el.localName) { n++; if (c === el) k = n; }
      }
      if (n > 1) s += ':nth-of-type(' + k + ')';
    }
    return { s: s, id: false };
  }
  // At most four steps, fewer once the selector names this element alone.
  function selector(el) {
    var parts = [];
    for (var cur = el, depth = 0; cur && cur !== root && cur !== document.body && depth < 4;
      cur = cur.parentElement, depth++) {
      var st = step(cur);
      parts.unshift(st.s);
      if (st.id) break;
      if (document.querySelectorAll(parts.join(' > ')).length === 1) break;
    }
    return parts.join(' > ');
  }
  function place() {
    var el = path[at];
    if (!el) { box.style.display = 'none'; return; }
    var r = el.getBoundingClientRect();
    box.style.display = 'block';
    box.style.left = r.left + 'px';
    box.style.top = r.top + 'px';
    box.style.width = r.width + 'px';
    box.style.height = r.height + 'px';
  }
  function show() {
    place();
    var sel = selector(path[at]), count = 0;
    try { count = document.querySelectorAll(sel).length; } catch (e) {}
    post({ token: token, selector: sel, count: count });
  }
  // While picking, taps choose an element instead of reaching the page.
  function pick(e) {
    e.preventDefault();
    e.stopPropagation();
    e.stopImmediatePropagation();
    if (e.type !== 'click') return;
    var el = document.elementFromPoint(e.clientX, e.clientY);
    if (!el || el === root || el === document.body || el === box) return;
    path = [el];
    at = 0;
    show();
  }
  function larger() {
    var el = path[at];
    if (!el) return;
    if (at + 1 >= path.length) {
      var up = el.parentElement;
      if (!up || up === root || up === document.body) return;
      path.push(up);
    }
    at++;
    show();
  }
  function smaller() {
    if (at > 0) { at--; show(); }
  }
  function stop() {
    events.forEach(function (t) { window.removeEventListener(t, pick, true); });
    window.removeEventListener('scroll', place, true);
    box.remove();
  }
  // Hides every match at once; the rule hides them from the next load on.
  function hide() {
    var el = path[at];
    if (el) {
      var all = document.querySelectorAll(selector(el));
      for (var i = 0; i < all.length; i++) {
        var s = all[i].style;
        hidden.push([all[i], s.getPropertyValue('display'), s.getPropertyPriority('display')]);
        s.setProperty('display', 'none', 'important');
      }
    }
    stop();
  }
  function undo() {
    hidden.forEach(function (h) {
      if (h[1]) h[0].style.setProperty('display', h[1], h[2]);
      else h[0].style.removeProperty('display');
    });
    hidden = [];
  }
  events.forEach(function (t) { window.addEventListener(t, pick, true); });
  window.addEventListener('scroll', place, true);
  window.__ctPicker = { larger: larger, smaller: smaller, hide: hide, undo: undo, stop: stop, selector: selector };
})
