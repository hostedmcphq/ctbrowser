(function (through) {
  'use strict';
  var M = window.HTMLMediaElement, V = window.HTMLVideoElement;
  if (!M) return;
  // through: the sites let through (menu › Show everything on this site), which the core names. The
  // page's own address counts, not a frame's. Only `===` sees a name: a page may have changed any
  // function, and those names are none of its business.
  function letThrough() {
    var above = location.ancestorOrigins, host = '';
    try { host = new URL(above && above.length ? above[above.length - 1] : location.href).hostname; } catch (e) { return false; }
    for (; host; host = host.indexOf('.') < 0 ? '' : host.slice(host.indexOf('.') + 1)) {
      for (var i = 0; i < through.length; i++) if (host === through[i]) return true;
    }
    return false;
  }
  if (letThrough()) return;
  var P = M.prototype, play = P.play, load = P.load, attach = Element.prototype.attachShadow, address = URL.createObjectURL;
  var now = performance.now.bind(performance), up = window.parent, chromium = 'InputDeviceCapabilities' in window;
  // What takes a tap itself: a video inside or under it does not.
  var CLICKS = 'a[href],button,input,select,textarea,label,summary,[role=button]';
  // What the frames of a page tell each other. In quotes: a page that parses every message gets a text.
  var TAP = '"ctbrowser tap"', ASK = '"ctbrowser tap?"', YES = '"ctbrowser tap!"';
  // free: the person asked for it, the page has it back. was: the page's own `preload`.
  // late: load() came before the tap. early: how often an address was loading before it was held.
  // wish: it would have started by itself, true: by its own `autoplay`.
  // ours: whether the browser's play button on it is ours. There once, it does not come again.
  var free = new WeakSet(), was = new WeakMap(), late = new WeakSet(), early = new WeakMap();
  var wish = new WeakMap(), ours = new WeakMap(), seen = new WeakSet();
  // Players that fetch for themselves do so once their media source opens. made: sources by address,
  // until an element shows them. shows: the element of a source. waits: the open source of an
  // element, whose player has not heard of it yet.
  var sources = [], made = new Map(), shows = new WeakMap(), waits = new WeakMap();
  // meant: the last touch or key asked the page for something. A finger that swipes or only stops a
  // scroll does not, nor a mouse that marks text or pulls a scroll bar, nor a key that scrolls,
  // writes or copies: else a feed would start what is in view.
  // from: where the finger came down, if that may become a tap. pulled: when the mouse let go of text
  // or bar: a click follows. pressed: the first one the page wanted to play since the last press.
  // acting: the last key without Ctrl and the like; it counts for as long as the page handles it.
  // busy: what was tapped takes taps itself. met: the taps that met a video.
  // taken: what was tapped when that tap has started a video already. On iOS the click comes later.
  // curtain: the loading screen the last tap was for.
  var last = -1e9, scrolled = -1e9, pulled = -1e9, meant = true, begun = false, from = null, taken = null;
  var pressed = null, acting = null, busy = false, met = new WeakSet(), curtain = null;
  // What a tap brings back: sounds, and videos that are not on the page. inside: the frames to tell.
  var sounds = new Set(), apart = new Set(), inside = new Set();
  // For the week's summary (Ad blocking): what was held, each once, and how many the app has not heard of.
  var counted = new WeakSet(), more = 0;

  // To the app: the address of a held image that was tapped, or how many things more were held (`+3`).
  function say(s) {
    var here = window.ctImage || (window.webkit && webkit.messageHandlers && webkit.messageHandlers.ctImage);
    if (window.__ctPost) window.__ctPost(JSON.stringify({ k: 'image', s: s }));
    else if (here) here.postMessage(s);
  }
  function count(el) {
    if (up !== window || counted.has(el)) return;
    counted.add(el);
    if (!more++) setTimeout(function () { say('+' + more); more = 0; }, 1000);
  }
  // A component may keep its field to itself: then only the component is seen.
  function writes(el) { return el.isContentEditable || /^(INPUT|TEXTAREA)$|-/.test(el.tagName); }
  function visible(el) { return !el.checkVisibility || el.checkVisibility({ checkOpacity: true, checkVisibilityCSS: true }); }
  // A scroll bar lies between the content of an element and its border.
  function bar(el, e) {
    var page = el === document.documentElement, r = el.getBoundingClientRect(), w = el.clientWidth, h = el.clientHeight;
    return w > 0 && (
      ((page ? innerWidth : el.offsetWidth - 2 * el.clientLeft) - w > 5 && e.clientX - (page ? 0 : r.left + el.clientLeft) >= w) ||
      ((page ? innerHeight : el.offsetHeight - 2 * el.clientTop) - h > 5 && e.clientY - (page ? 0 : r.top + el.clientTop) >= h));
  }
  function active() { var a = navigator.userActivation; return !!a && a.isActive; }
  function pressing(keys) { return !!(acting && acting.eventPhase) && keys.test(acting.key); }
  // Space scrolls and plays: what the page does with a character right away is meant in any case.
  function lately() { return pressing(/^.$/) || now() - last < 5000 || (meant && active()); }
  // Within seconds of a tap. Sounds go by the browser's rule: one tap on the page, or any key.
  function tapped(el) { return lately() || (!(el instanceof V) && (begun || pressing(/./))); }
  // A frame from another site hears of no tap outside it, yet the page's button may drive its player.
  function tell() {
    last = now();
    inside.forEach(function (w) { if (w.closed) inside.delete(w); else w.postMessage(TAP, '*'); });
  }
  ['scroll', 'pointerdown', 'pointerup', 'keydown', 'keypress', 'keyup', 'click'].forEach(function (type) {
    addEventListener(type, function (e) {
      if (!e.isTrusted) return;
      if (type === 'scroll') { if (e.target === document) scrolled = now(); return; }
      var path = e.composedPath(), on = path[0], mouse = e.pointerType === 'mouse';
      if (type === 'click' && e.target === taken) { e.stopImmediatePropagation(); e.preventDefault(); }
      if (type !== 'pointerup') taken = null;
      if (type === 'pointerdown') {
        from = !e.button && (mouse ? !bar(on, e) : now() - scrolled > 100) ? e : null;
        meant = false;
        pressed = null;
        // One that nobody sees would take the tap with its play button.
        if (!visible(on)) bare(on);
      }
      if (type === 'pointerup') {
        meant = !!from && Math.abs(e.clientX - from.clientX) + Math.abs(e.clientY - from.clientY) <= 20;
        if (mouse && !meant) pulled = now();
      }
      var plain = !(e.ctrlKey || e.metaKey || e.altKey);
      if (type === 'keydown') meant = plain && (writes(on) ? /^Enter$/ : /^(Enter|\S)$/).test(e.key);
      if (/^key/.test(type) && plain) acting = e;
      if (type === 'click') meant = now() - pulled > 300;
      if (!meant || type === 'pointerdown' || type === 'keyup') return;
      if (now() - last > 1000) tell();
      begun = true;
      // A game waits for its sounds before it lets anyone play. One with a button of its own has time.
      sounds.forEach(function (el) { if (!wish.has(el) && !boxed(el)) give(el); });
      sounds.clear();
      // A click from the keyboard comes without a touch.
      if (type !== 'pointerup' && (type !== 'click' || e.detail)) return;
      var takes = busy = path.some(function (n) { return n.matches && n.matches(CLICKS); });
      setTimeout(function () { if (!met.has(e)) beside(on, takes); }, 500);
    }, true);
  });
  addEventListener('message', function (e) {
    if (e.data !== TAP && e.data !== ASK && e.data !== YES) return;
    var by = e.source;
    e.stopImmediatePropagation();
    if (e.data === ASK) {
      // Only a frame of this page: the page around this one would learn of the taps in here.
      if (!by || by.parent !== window) return;
      inside.add(by);
      if (lately()) by.postMessage(YES, '*');
      return;
    }
    if (up === window || by !== up) return;
    tell();
    // A tap opened this frame: what starts by itself in here is what the person wants to see.
    if (e.data === YES) document.querySelectorAll('video').forEach(function (el) { if (wish.has(el)) begin(el); });
  }, true);

  // A call's stream comes anyway.
  function calls(el) { return !!window.MediaStream && el.srcObject instanceof MediaStream; }
  function asked(el) {
    if (!free.has(el) && (tapped(el) || calls(el))) give(el);
    return free.has(el);
  }
  // A load puts the speed back to normal.
  function anew(el, run) {
    var speed = el.playbackRate;
    run();
    el.playbackRate = speed;
  }
  function give(el) {
    var source = waits.get(el);
    free.add(el);
    // First the source the page has now, then loading ahead: else the one before is fetched too.
    if (late.delete(el)) anew(el, function () { load.call(el); });
    if (was.has(el)) {
      if (was.get(el) === null) el.removeAttribute('preload'); else el.setAttribute('preload', was.get(el));
      was.delete(el);
    }
    if (wish.get(el)) el.setAttribute('autoplay', '');
    if (waits.delete(el)) setTimeout(function () {
      if (source.readyState === 'open') source.dispatchEvent(new Event('sourceopen'));
    });
    keep(el, 15);
  }
  // Known to nobody but its own handlers, WebKit forgets one halfway: it keeps those alive that load
  // since their address came, not those that load later on. So it is held here until it has its data.
  function keep(el, times) {
    if (times && !el.isConnected && el.readyState < (el.getAttribute('preload') === 'metadata' ? 1 : 4)) setTimeout(keep, 2e4, el, times - 1);
  }
  function begin(el) {
    give(el);
    var p = play.call(el);
    if (p) p.catch(function () {});
    plays(el);
  }
  // Once it plays it looks as the page made it.
  function plays(el) {
    if (el.paused) return;
    wish.delete(el);
    bare(el);
  }
  function bare(el) { if (ours.get(el)) { ours.set(el, false); el.controls = false; } }
  function isSource(o) { return sources.some(function (S) { return o instanceof S; }); }
  function addressOf(el) { return el.src || (el.querySelector('source[src]') || el).src; }
  function full(el) { return !!(el.srcObject || addressOf(el)); }
  function held(el) { return was.has(el) || waits.has(el) || late.has(el); }
  function waiting(el) { return held(el) || wish.has(el); }
  function boxed(el) { return el.getClientRects().length > 0; }
  function hold(el) {
    var url = addressOf(el), source = isSource(el.srcObject) ? el.srcObject : made.get(url), http = /^http/.test(url);
    if (source) { shows.set(source, el); made.delete(url); }
    if (calls(el)) { if (wish.has(el)) begin(el); else if (held(el)) give(el); return; }
    if (!(source || url) || free.has(el) || tapped(el)) return;
    if (!(el instanceof V)) sounds.add(el);
    else if (el.isConnected) apart.delete(el);
    else apart.add(el);
    // By the attribute: WebKit calls a film it has prepared `auto` whatever the page says.
    var preload = el.getAttribute('preload'), loads = (el.autoplay || preload !== 'none') && (el.networkState === 1 || el.networkState === 2);
    if (el.autoplay) { wish.set(el, true); el.removeAttribute('autoplay'); }
    // The page has no button for what starts by itself, so it gets the browser's. Not for other
    // silent films a script starts: those mostly sit in a player with a button.
    if ((wish.get(el) || (wish.has(el) && el.loop)) && el instanceof V && el.isConnected && !el.controls && !ours.has(el) && !el.closest(CLICKS)) {
      ours.set(el, true);
      el.controls = true;
    }
    // What the page has already, as a file from the person, costs nothing.
    if (preload !== 'none' && (source || http)) { was.set(el, preload); el.setAttribute('preload', 'none'); }
    if ((source || http) && waiting(el)) count(el);
    // WebKit loads what the parser adds before a script can hear of it: from the start again, now
    // without loading ahead. Three times per address, so that no page goes around in circles.
    var again = early.get(el);
    if (!again || again.url !== url) early.set(el, again = { url: url, times: 0 });
    if (loads && !source && http && again.times++ < 3) restart(el);
  }
  function restart(el) {
    var src = el.getAttribute('src');
    el.setAttribute('preload', 'none');
    anew(el, function () { el.setAttribute('src', src || '#'); });
    if (src === null) el.removeAttribute('src');
  }
  // A new address within a tap is one the person asked for, on a held element too.
  function renewed(el) {
    if (!calls(el) && waiting(el) && tapped(el) && (early.get(el) || 0).url !== addressOf(el)) give(el); else hold(el);
  }
  function opened(e) {
    var el = shows.get(this);
    if (!el || free.has(el) || tapped(el)) return;
    e.stopImmediatePropagation();
    waits.set(el, this);
  }
  // A play nobody called for: the player's own button or a media key, else a missed autoplay.
  function started(e) {
    var el = e.target, again = late.has(el);
    if (!(el instanceof M)) return;
    if (ours.get(el) && !visible(el)) {
      // The button of a video that nobody sees lay over the one in sight.
      var r = el.getBoundingClientRect(), other = at(this, r.left + r.width / 2, r.top + r.height / 2);
      if (other && other !== el) {
        taken = el;
        bare(el);
        el.pause();
        if (/^http/.test(addressOf(el))) restart(el);
        if (waiting(other)) begin(other);
        return;
      }
    }
    if (!asked(el)) {
      if (el.autoplay) { hold(el); return el.pause(); }
      give(el);
    }
    if (ours.get(el)) taken = el;
    plays(el);
    if (again) play.call(el);
  }
  function over(el, x, y) {
    var r = el.getBoundingClientRect();
    return x >= r.left && x <= r.right && y >= r.top && y <= r.bottom;
  }
  // Cut off there by a box around it, as the next slide of a carousel is beside it.
  function cut(el, x, y) {
    var place = getComputedStyle(el).position, s;
    while (place !== 'fixed' && (el = el.assignedSlot || el.parentNode || el.host) && el !== document.body) {
      if (el.nodeType !== 1) continue;
      s = getComputedStyle(el);
      if (place === 'absolute' && s.position === 'static') continue;
      if (s.overflow !== 'visible' && !over(el, x, y)) return true;
      place = s.position;
    }
    return false;
  }
  // The video at a point. A tap is for one of them: one that can be seen, and of those the one on top.
  function at(root, x, y) {
    var stack = root.elementsFromPoint(x, y), all = [].filter.call(root.querySelectorAll('video,audio'), function (el) {
      return full(el) && over(el, x, y) && (stack.includes(el) || !cut(el, x, y));
    });
    if (all.some(visible)) all = all.filter(visible);
    return stack.find(function (n) { return all.includes(n); }) || all.pop();
  }
  // A tap on a video, also on what lies over it. A player may take it only once it has data, so that
  // comes back at once. One that would have started by itself starts, unless the page did something
  // with the tap itself: its click comes up to a third of a second after the finger, and many pages
  // wait for a second click first.
  function touched(e) {
    var root = this, x = e.clientX, y = e.clientY, on = e.target, mouse = e.pointerType === 'mouse', takes = busy, first = pressed;
    if (!e.isTrusted || !meant) return;
    var el = at(root, x, y);
    // What the page wanted to play as the finger came down may start: that was a tap.
    if (first && root === document && !over(first, x, y)) begin(first);
    if (!el) return;
    met.add(e);
    // Chromium's own controls take no click on the picture before there is data.
    var muted = el.muted, starts = wish.has(el) || el === first || (chromium && mouse && !takes && on === el && el.controls && !el.readyState);
    // Under a link or a button that tap is theirs: its own button starts a player by play().
    if (held(el) && !ours.get(el) && !(takes && wish.get(el))) give(el);
    if (el instanceof V && starts) setTimeout(function () {
      if (!el.paused) return;
      // A button that changed its sound was meant for it all the same.
      if (takes ? el !== first && el.muted === muted : root.elementFromPoint(x, y) !== on) return;
      if (!takes) taken = on;
      begin(el);
    }, mouse ? 400 : 500);
  }
  // A loading screen: it stays in place, covers the window, lets nothing through and has nothing to
  // tap on it.
  function covers(n) {
    if (n.nodeType !== 1 || n.querySelector(CLICKS)) return false;
    var s = getComputedStyle(n), r = n.getBoundingClientRect();
    return s.position === 'fixed' && r.width > innerWidth - 20 && r.height > innerHeight - 1 &&
      (s.backgroundImage !== 'none' || !/rgba|\//.test(s.backgroundColor));
  }
  // A tap that meets no video may still be for one: the page hides it until it has data ("Loading"),
  // measures it first or paints it on a canvas, or a button next to it waits for its data.
  function beside(on, takes) {
    var before = curtain, found = [];
    curtain = null;
    if (!on.isConnected) return;
    for (var n = on; n; n = n.parentNode || n.host) {
      if (!takes && covers(n)) curtain = n;
      var near = [].filter.call(n.querySelectorAll('video'), full), rest = near.filter(waiting);
      if (!near.length || (curtain && !rest.length)) continue;
      // A loading screen that is still there waits for more than the first one.
      if (curtain) found = curtain === before ? rest : rest.slice(0, 1);
      // Next to it is what lies on one screen with it, more or less.
      else if ((n.host || n).scrollHeight > innerHeight * 1.5) break;
      // The one video a button can be for; a button that is switched off waits for them all.
      else if (takes) { if (near.length === 1 || on.closest(':disabled')) found = rest.filter(function (el) { return !wish.has(el); }); }
      else if (!near.some(boxed)) found = rest.slice(0, 1);
      break;
    }
    // Of those on no page: all that only tell their size, and of the others one with each tap.
    var one = found.length > 0, again = curtain && curtain === before;
    if (!takes) apart.forEach(function (el) {
      if (!el.isConnected) {
        if (wish.has(el) || !/^(null|metadata)$/.test(was.get(el))) {
          if (one && !again) return;
          one = true;
        }
        found.push(el);
      }
      apart.delete(el);
    });
    found.forEach(back);
  }
  function back(el) {
    if (!wish.has(el)) give(el);
    // Not one with sound, which would come from a place that nobody sees.
    else if (el.muted) { if (wish.get(el) && el.isConnected) resume(el); else begin(el); }
  }
  // Its own autoplay starts it once it has data. WebKit before iOS 27 does not go on for an autoplay
  // that comes back: it loads what the page's preload allows and stops, so a film that the page
  // shows once it has data never comes. Loading anew starts it as the page made it.
  function resume(el) {
    give(el);
    if (!chromium && !el.readyState && el.networkState === 1) anew(el, function () { load.call(el); });
  }
  function added(n) {
    if (n.nodeType !== 1) return;
    if (n instanceof M) hold(n);
    else if (n.parentNode instanceof M) hold(n.parentNode);
    else if (n.firstElementChild) n.querySelectorAll('video,audio').forEach(hold);
    if (n.shadowRoot) watch(n.shadowRoot);
  }
  function watch(root) {
    if (seen.has(root)) return;
    seen.add(root);
    root.querySelectorAll('video,audio').forEach(hold);
    root.addEventListener('play', started, true);
    root.addEventListener('pointerup', touched, true);
    images(root);
    new MutationObserver(function (records) {
      records.forEach(function (r) {
        var el = r.target;
        if (r.type === 'childList') r.addedNodes.forEach(added);
        else if (!(el instanceof M)) return;
        // It had `controls` before: this is the page's doing, so from now on they are the page's.
        else if (r.attributeName === 'controls') { if (r.oldValue !== null) ours.set(el, false); }
        else if (r.attributeName === 'src') renewed(el);
        else hold(el);
      });
    }).observe(root, { childList: true, subtree: true, attributeOldValue: true, attributeFilter: ['autoplay', 'controls', 'preload', 'src'] });
  }

  P.play = function () {
    if (asked(this)) {
      var p = play.apply(this, arguments);
      plays(this);
      return p;
    }
    // Without sound the browser would have let it.
    if (this.muted && this instanceof V && !wish.has(this)) wish.set(this, false);
    if (this.muted || active()) pressed = pressed || this;
    hold(this);
    // Not at once: a page that tries again and again would get no further.
    return new Promise(function (_, no) {
      setTimeout(function () { no(new DOMException('play() needs a tap while the data saver is on.', 'NotAllowedError')); }, 50);
    });
  };
  // The engines fetch an address on load() in spite of preload=none, so that waits for the tap.
  P.load = function () {
    hold(this);
    late.delete(this);
    if (asked(this) || !/^http/.test(addressOf(this))) return load.apply(this, arguments);
    late.add(this);
  };
  // An element off the page is held from here: nothing else tells of it.
  ['src', 'srcObject', 'preload', 'autoplay'].forEach(function (name) {
    var d = Object.getOwnPropertyDescriptor(P, name), source = name.slice(0, 3) === 'src';
    if (d && d.set) Object.defineProperty(P, name, {
      configurable: true, enumerable: d.enumerable, get: d.get,
      set: function (value) {
        d.set.call(this, value);
        if (!source) return hold(this);
        // A new source loads by itself: a load() from before it must not come again.
        late.delete(this);
        renewed(this);
      }
    });
  });
  // Tells `run` of everything the page makes with a constructor of the browser.
  function makes(name, run) {
    var C = window[name];
    if (C) window[name] = new Proxy(C, {
      construct: function (target, args, as) {
        var it = Reflect.construct(target, args, as);
        run(it);
        return it;
      }
    });
    return C;
  }
  // `new Audio(address)` loads ahead at once.
  makes('Audio', hold);
  ['MediaSource', 'ManagedMediaSource'].forEach(function (name) {
    var S = makes(name, function (source) { source.addEventListener('sourceopen', opened); });
    if (S) sources.push(S);
  });
  URL.createObjectURL = function (o) {
    var url = address.apply(this, arguments);
    if (isSource(o)) made.set(url, o);
    return url;
  };
  if (attach) Element.prototype.attachShadow = function () {
    var root = attach.apply(this, arguments);
    watch(root);
    return root;
  };
  // images.js: the boxes for held images. build.rs puts it here.
  watch(document);
  if (up !== window) up.postMessage(ASK, '*');
})([]);
