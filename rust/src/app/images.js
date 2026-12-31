// Boxes for the images that the data saver holds (docs/superpowers/specs/2026-12-31-image-boxes-design.md).
// A piece of video.js, in the page itself and not in its frames: build.rs puts it there. `images(root)`
// watches a document or a shadow root.
var images = up !== window ? function () {} : (function () {
  // Per image: the address that waits, what the page's `style` said, and the size it is drawn at.
  var boxes = new WeakMap(), asked = new WeakMap(), roots = [], plain = false;
  // An arrow for a tap that loads the image, a picture where the tap belongs to a link or a button.
  var ARROW = 'M12 4v11m-5-5 5 5 5-5M5 20h14', PICTURE = 'M4 5h16v14H4zM4 16l5-5 4 4 3-3 4 4';

  function address(el) { return el.currentSrc || el.src; }
  function free(el) {
    for (; el; el = el.parentElement || el.getRootNode().host) if (el.matches(CLICKS)) return false;
    return true;
  }
  function put(el, name, value) {
    var was = boxes.get(el).was;
    if (!(name in was)) was[name] = [el.style.getPropertyValue(name), el.style.getPropertyPriority(name)];
    el.style.setProperty(name, value, 'important');
  }
  function text(s) {
    return s.replace(/[\0-\x1f\ufffe\uffff]/g, ' ').replace(/&/g, '&amp;').replace(/</g, '&lt;');
  }
  // `w` and `h`: the size on the page, once it is known.
  function draw(el, w, h) {
    var box = boxes.get(el), W = +el.getAttribute('width') || 0, H = +el.getAttribute('height') || 0, inside = '';
    if (!(W > 0 && H > 0)) { W = 96; H = 64; }
    if (plain) {
      put(el, 'background', 'rgba(127,127,127,.16)');
      put(el, 'aspect-ratio', W + '/' + H);
      return;
    }
    if (w >= 40 && h >= 40) {
      var words = w >= 96 && h >= 72 && el.alt ? Array.from(el.alt).slice(0, 160).join('') : '';
      inside = '<foreignObject width="' + w + '" height="' + h + '"><div xmlns="http://www.w3.org/1999/xhtml" dir="auto" style="box-sizing:border-box;height:100%;display:flex;flex-direction:column;align-items:center;justify-content:center;gap:4px;padding:4px 8px;text-align:center;font:14px/1.35 system-ui,sans-serif;color:'
        + text(getComputedStyle(el.parentElement || el).color)
        + '"><svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" style="flex:none" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="'
        + (free(el) && !box.on ? ARROW : PICTURE) + '"/></svg>'
        + (words && '<span style="display:-webkit-box;-webkit-box-orient:vertical;-webkit-line-clamp:' + (h < 120 ? 1 : 3) + ';overflow:hidden;overflow-wrap:anywhere">' + text(words) + '</span>')
        + '</div></foreignObject>';
    }
    var svg = '<svg xmlns="http://www.w3.org/2000/svg" width="' + W + '" height="' + H + '"' + (w && h ? ' viewBox="0 0 ' + w + ' ' + h + '" preserveAspectRatio="none"' : '')
      + '><rect width="100%" height="100%" fill="#7f7f7f" fill-opacity=".16"/>' + inside + '</svg>';
    try { put(el, 'content', 'url("data:image/svg+xml,' + encodeURIComponent(svg) + '")'); } catch (e) { /* half a character in the description */ }
  }
  // Drawn at its real size near the window, and again when that size changes.
  var sizes = new ResizeObserver(function (seen) {
    seen.forEach(function (s) {
      var el = s.target, box = boxes.get(el), w = Math.round(s.contentRect.width), h = Math.round(s.contentRect.height);
      if (!box) return sizes.unobserve(el);
      if (!w || !h || (box.w === w && box.h === h)) return;
      box.w = w; box.h = h;
      draw(el, w, h);
      // Many pages show an image only once it is there.
      if (getComputedStyle(el).opacity === '0') put(el, 'opacity', '1');
    });
  });
  var near = new IntersectionObserver(function (seen) {
    seen.forEach(function (s) {
      if (!s.isIntersecting) return;
      near.unobserve(s.target);
      if (boxes.has(s.target)) sizes.observe(s.target);
    });
  }, { rootMargin: '50%' });

  function clear(el) {
    var box = boxes.get(el);
    if (!box) return;
    boxes.delete(el);
    near.unobserve(el);
    sizes.unobserve(el);
    for (var name in box.was) el.style.setProperty(name, box.was[name][0], box.was[name][1]);
    if (!box.styled && !el.getAttribute('style')) el.removeAttribute('style');
  }
  function failed(e) {
    var el = e.target;
    if (!(el instanceof HTMLImageElement)) return;
    var url = address(el), box = boxes.get(el);
    // It was let through and did not come, or a filter list blocks it: the page may know.
    if (!/^https?:/.test(url) || asked.get(el) === url) return clear(el);
    if (el.getAttribute('width') <= 2 && el.getAttribute('width') !== null) return;
    // To the page the image is still on its way: many take a broken one out.
    e.stopImmediatePropagation();
    if (box) { box.url = url; box.on = false; return draw(el, box.w, box.h); }
    boxes.set(el, { url: url, was: {}, styled: el.hasAttribute('style'), on: false, w: 0, h: 0 });
    draw(el);
    near.observe(el);
  }
  function came(e) { clear(e.target); }

  // Sets the image's address again, all of it in this moment: WebKit's list is off no longer.
  function start(el) {
    var box = boxes.get(el), name = el.hasAttribute('src') ? 'src' : 'srcset';
    asked.set(el, box.url);
    box.on = true;
    draw(el, box.w, box.h);
    el.loading = 'eager';
    el.setAttribute(name, el.getAttribute(name));
  }
  function ask(url) {
    var here = window.webkit && webkit.messageHandlers && webkit.messageHandlers.ctImage;
    if (window.__ctPost) window.__ctPost(JSON.stringify({ k: 'image', s: url }));
    else (window.ctImage || here).postMessage(url);
  }
  function each(run) {
    roots = roots.filter(function (r) { return r.deref(); });
    roots.forEach(function (r) {
      r.deref().querySelectorAll('img').forEach(function (el) { if (boxes.has(el)) run(el, boxes.get(el)); });
    });
  }
  addEventListener('click', function (e) {
    var el = e.composedPath()[0], box = boxes.get(el);
    if (!box || !e.isTrusted || e.button || e.ctrlKey || e.metaKey || e.shiftKey || e.altKey || !free(el)) return;
    e.preventDefault();
    e.stopImmediatePropagation();
    if (!box.on) ask(box.url);
  }, true);
  // The app let an address through, or all of them ('*').
  addEventListener('ct-image', function (e) {
    each(function (el, box) { if (e.detail === '*' || e.detail === box.url) start(el); });
  });
  document.addEventListener('securitypolicyviolation', function (e) {
    if (plain || e.blockedURI !== 'data' || e.effectiveDirective !== 'img-src') return;
    plain = true;
    each(function (el) { put(el, 'content', 'normal'); draw(el); });
  });
  return function (root) {
    roots.push(new WeakRef(root));
    root.addEventListener('error', failed, true);
    root.addEventListener('load', came, true);
  };
})();
