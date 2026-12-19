// Procedural cosmetic rules (`:has-text`, `:upward`, `:remove()` …) for one page.
// `R` holds adblock-rust's ProceduralOrActionFilter JSON strings; host_script() puts it first.
// Written for CTBrowser (docs/superpowers/specs/2026-12-19-five-features-design.md §3).
if (window.__ctProc) return;
window.__ctProc = 1;
var rules = [];
R.forEach(function (r) {
  try { rules.push(JSON.parse(r)); } catch (e) {}
});
if (!rules.length) return;

// "/re/flags" is a regular expression; anything else is plain text.
function pattern(s) {
  var m = /^\/(.+)\/([imsu]*)$/.exec(s);
  if (m) {
    try { var re = new RegExp(m[1], m[2]); return function (t) { return re.test(t); }; } catch (e) {}
  }
  return function (t) { return t.indexOf(s) !== -1; };
}

function unquote(s) {
  s = s.trim();
  return s.length > 1 && s[0] === '"' && s[s.length - 1] === '"' ? s.slice(1, -1) : s;
}

// `name="value"` where either side may be /re/; the value is optional.
function attrTest(arg) {
  var at = 0;
  if (arg.trim()[0] === "/") {
    var close = arg.indexOf("/", arg.indexOf("/") + 1);
    while (close > 0 && arg[close - 1] === "\\") close = arg.indexOf("/", close + 1);
    at = close > 0 ? close + 1 : 0;
  }
  var eq = arg.indexOf("=", at);
  var name = pattern(unquote(eq < 0 ? arg : arg.slice(0, eq)));
  var value = eq < 0 ? null : pattern(unquote(arg.slice(eq + 1)));
  return function (el) {
    for (var i = 0; i < el.attributes.length; i++) {
      var a = el.attributes[i];
      if (name(a.name) && (!value || value(a.value))) return true;
    }
    return false;
  };
}

function cssTest(arg, pseudo) {
  var colon = arg.indexOf(":");
  if (colon < 0) return function () { return false; };
  var prop = arg.slice(0, colon).trim();
  var value = pattern(unquote(arg.slice(colon + 1)));
  return function (el) {
    return value(getComputedStyle(el, pseudo).getPropertyValue(prop).trim());
  };
}

function all(list) {
  var out = [];
  for (var i = 0; i < list.length; i++) out.push(list[i]);
  return out;
}

// One operator over the current elements; `null` stands for the whole document.
function step(nodes, op) {
  var arg = op.arg || "";
  var t = op.type;
  if (t === "css-selector") {
    if (nodes === null) return all(document.querySelectorAll(arg));
    var c = arg.trim()[0];
    var out = [];
    nodes.forEach(function (n) {
      if (c === ">") {
        out = out.concat(all(n.querySelectorAll(":scope " + arg)));
      } else if (c === "+" || c === "~") {
        var sel = arg.trim().slice(1).trim();
        for (var s = n.nextElementSibling; s; s = s.nextElementSibling) {
          if (s.matches(sel)) out.push(s);
          if (c === "+") break;
        }
      } else if (/^\s/.test(arg)) {
        out = out.concat(all(n.querySelectorAll(":scope " + arg)));
      } else if (n.matches(arg)) {
        out.push(n);
      }
    });
    return out;
  }
  if (t === "matches-path") {
    return pattern(arg)(location.pathname + location.search) ? nodes : [];
  }
  if (t === "xpath") {
    var found = [];
    (nodes === null ? [document] : nodes).forEach(function (n) {
      var r = document.evaluate(arg, n, null, XPathResult.ORDERED_NODE_SNAPSHOT_TYPE, null);
      for (var i = 0; i < r.snapshotLength; i++) {
        var x = r.snapshotItem(i);
        if (x.nodeType === 1) found.push(x);
      }
    });
    return found;
  }
  if (nodes === null) nodes = all(document.querySelectorAll("body *"));
  var test;
  if (t === "has-text") {
    var text = pattern(arg);
    test = function (el) { return text(el.textContent); };
  } else if (t === "min-text-length") {
    var min = parseInt(arg, 10) || 0;
    test = function (el) { return el.textContent.length >= min; };
  } else if (t === "matches-attr") {
    test = attrTest(arg);
  } else if (t === "matches-css") {
    test = cssTest(arg, null);
  } else if (t === "matches-css-before") {
    test = cssTest(arg, "::before");
  } else if (t === "matches-css-after") {
    test = cssTest(arg, "::after");
  } else if (t === "upward") {
    var up = [];
    var count = /^\d+$/.test(arg.trim()) ? parseInt(arg, 10) : 0;
    nodes.forEach(function (n) {
      var p = n;
      if (count > 0) {
        for (var i = 0; i < count && p; i++) p = p.parentElement;
      } else {
        p = n.parentElement && n.parentElement.closest(arg);
      }
      if (p && up.indexOf(p) < 0) up.push(p);
    });
    return up;
  } else if (t === "has" || t === "not") {
    // From each element, the nested operators must find something (has) or nothing (not).
    var sub = op.sub || [];
    var found = function (el) {
      var n = [el];
      for (var i = 0; i < sub.length && n.length; i++) n = step(n, sub[i]);
      return n.length > 0;
    };
    test = t === "has" ? found : function (el) { return !found(el); };
  } else {
    return [];
  }
  return nodes.filter(test);
}

function remover(arg) {
  var test = pattern(arg);
  return /^\/.+\/[imsu]*$/.test(arg) ? test : function (name) { return name === arg; };
}

function act(rule, el) {
  var a = rule.action;
  if (!a) {
    if (el.style.getPropertyValue("display") !== "none" || el.style.getPropertyPriority("display") !== "important") {
      el.style.setProperty("display", "none", "important");
    }
  } else if (a.type === "remove") {
    el.remove();
  } else if (a.type === "style") {
    if (!rule.done.has(el)) {
      rule.done.add(el);
      el.style.cssText += ";" + a.arg;
    }
  } else if (a.type === "remove-attr") {
    var attr = remover(a.arg);
    all(el.attributes).forEach(function (x) { if (attr(x.name)) el.removeAttribute(x.name); });
  } else if (a.type === "remove-class") {
    var cls = remover(a.arg);
    all(el.classList).forEach(function (x) { if (cls(x)) el.classList.remove(x); });
  }
}

function run() {
  rules.forEach(function (rule) {
    try {
      if (!rule.done) rule.done = new WeakSet();
      var nodes = null;
      for (var i = 0; i < rule.selector.length; i++) {
        nodes = step(nodes, rule.selector[i]);
        if (nodes !== null && !nodes.length) return;
      }
      if (nodes) nodes.forEach(function (el) { act(rule, el); });
    } catch (e) {}
  });
}

// Pages that add content later: one pass per 300 ms at most, ten times the last pass's cost
// when that is more (2 s at most), and none while the tab is hidden: it runs once shown.
var queued = false;
var pending = false;
var delay = 300;
function pass() {
  var start = Date.now();
  run();
  delay = Math.min(2000, Math.max(300, (Date.now() - start) * 10));
}
function later() {
  if (document.hidden) { pending = true; return; }
  if (queued) return;
  queued = true;
  setTimeout(function () {
    queued = false;
    if (document.hidden) { pending = true; return; }
    pass();
  }, delay);
}
document.addEventListener("visibilitychange", function () {
  if (!document.hidden && pending) { pending = false; later(); }
});
new MutationObserver(later).observe(document.documentElement, { childList: true, subtree: true });
if (document.readyState === "loading") {
  document.addEventListener("DOMContentLoaded", run);
} else {
  run();
}
