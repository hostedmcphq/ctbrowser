// Generic cosmetic filters (docs/09 §3.5): collects class and id names on the page and asks the
// core which generic hide rules apply. Host-specific CSS and scriptlets come earlier, from the
// per-host document-start script (HostScripts.kt). Names go to the app through the `ctGeneric`
// WebMessageListener; the CSS comes back through window.__ctGenericCss (docs/06 §8.3).
(function () {
  // Runs at document start before the host script, so `generichide` is checked once the DOM is ready.
  if (window.__ctGeneric || window.top !== window || typeof ctGeneric === 'undefined') return;
  window.__ctGeneric = true;
  var seen = new Set(), classes = [], ids = [], timer = 0, quietTimer = 0, style = null, observer = null;

  function collect(el) {
    if (el.id && !seen.has('#' + el.id)) { seen.add('#' + el.id); ids.push(el.id); }
    var list = el.classList;
    if (!list) return;
    for (var i = 0; i < list.length; i++) {
      var c = list[i];
      if (!seen.has('.' + c)) { seen.add('.' + c); classes.push(c); }
    }
  }

  function flush() {
    timer = 0;
    if (!classes.length && !ids.length) return;
    var c = classes.splice(0, 500), d = ids.splice(0, 500);
    ctGeneric.postMessage(JSON.stringify({ href: location.href, classes: c, ids: d }));
    if (classes.length || ids.length) timer = setTimeout(flush, 120);
  }

  function schedule() {
    if (!timer) timer = setTimeout(flush, 120);
    // Stop watching after 30 s without new names: long-lived pages stop paying for it.
    clearTimeout(quietTimer);
    quietTimer = setTimeout(function () { if (observer) observer.disconnect(); }, 30000);
  }

  function start() {
    if (window.__ctGenericHide) return;
    document.querySelectorAll('[id],[class]').forEach(collect);
    observer = new MutationObserver(function (records) {
      for (var r = 0; r < records.length; r++) {
        var added = records[r].addedNodes;
        for (var n = 0; n < added.length; n++) {
          var node = added[n];
          if (node.nodeType !== 1) continue;
          collect(node);
          if (node.querySelectorAll) node.querySelectorAll('[id],[class]').forEach(collect);
        }
      }
      if (classes.length || ids.length) schedule();
    });
    observer.observe(document.documentElement, { childList: true, subtree: true });
    schedule();
  }

  ctGeneric.onmessage = function (e) { window.__ctGenericCss(e.data); };
  window.__ctGenericCss = function (css) {
    if (!css) return;
    if (!style) { style = document.createElement('style'); (document.head || document.documentElement).appendChild(style); }
    style.textContent += css;
  };

  function ready() {
    if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', start, { once: true });
    else start();
  }

  ready();
})();
