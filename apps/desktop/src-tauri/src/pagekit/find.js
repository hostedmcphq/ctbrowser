// Find in page (docs/superpowers/plans/2026-12-09-desktop-features.md, Task 3): one function the
// app evaluates in the page with an action (search, next, previous, clear) and the query; it
// answers {total, index}. Matches are found in the visible text, also across elements
// ("al<b>pha</b>"), lower-cased, at most 1000. They are painted with the CSS Custom Highlight API
// (the yellow and orange of find bars, readable on most pages), else the current one is selected.
(action, query) => {
  const KEY = Symbol.for("ctbrowser.find");
  const state = window[KEY] || (window[KEY] = { ranges: [], index: 0, sheet: null });
  const painted = typeof CSS !== "undefined" && !!CSS.highlights && typeof Highlight === "function";
  const result = () => ({ total: state.ranges.length, index: state.ranges.length ? state.index : 0 });
  const unpaint = () => {
    if (painted) {
      CSS.highlights.delete("ct-find");
      CSS.highlights.delete("ct-find-current");
    } else {
      const sel = window.getSelection();
      if (sel) sel.removeAllRanges();
    }
  };
  const paint = () => {
    const current = state.ranges[state.index];
    if (!painted) {
      const sel = window.getSelection();
      if (sel) {
        sel.removeAllRanges();
        if (current) sel.addRange(current);
      }
      return;
    }
    if (!state.sheet) {
      try {
        const sheet = new CSSStyleSheet();
        sheet.replaceSync(
          "::highlight(ct-find){background-color:#ffe866;color:inherit}" +
            "::highlight(ct-find-current){background-color:#ff9c3a;color:inherit}",
        );
        document.adoptedStyleSheets = [...document.adoptedStyleSheets, sheet];
        state.sheet = sheet;
      } catch (e) {
        // A page that froze adoptedStyleSheets keeps the browser's own highlight colour.
      }
    }
    CSS.highlights.set("ct-find", new Highlight(...state.ranges));
    if (current) CSS.highlights.set("ct-find-current", new Highlight(current));
    else CSS.highlights.delete("ct-find-current");
    const target = current && (current.startContainer.parentElement || null);
    if (target) target.scrollIntoView({ block: "center", inline: "nearest" });
  };
  if (action === "clear") {
    state.ranges = [];
    state.index = 0;
    unpaint();
    return result();
  }
  if (action === "search") {
    state.ranges = [];
    state.index = 0;
    const q = String(query || "").toLowerCase();
    const body = document.body;
    if (q && body) {
      const skip = new Set(["SCRIPT", "STYLE", "NOSCRIPT", "TEMPLATE"]);
      const walker = document.createTreeWalker(body, NodeFilter.SHOW_TEXT, {
        acceptNode(node) {
          const parent = node.parentElement;
          if (!parent || !node.data || skip.has(parent.tagName)) return NodeFilter.FILTER_REJECT;
          if (parent.checkVisibility && !parent.checkVisibility()) return NodeFilter.FILTER_REJECT;
          return NodeFilter.FILTER_ACCEPT;
        },
      });
      const nodes = [];
      let text = "";
      for (let node = walker.nextNode(); node; node = walker.nextNode()) {
        nodes.push([node, text.length]);
        text += node.data;
      }
      // Lower-casing keeps offsets when the length does not change; otherwise match as written.
      const lower = text.toLowerCase();
      const hay = lower.length === text.length ? lower : text;
      const locate = (pos) => {
        let lo = 0;
        let hi = nodes.length - 1;
        while (lo < hi) {
          const mid = (lo + hi + 1) >> 1;
          if (nodes[mid][1] <= pos) lo = mid;
          else hi = mid - 1;
        }
        return [nodes[lo][0], pos - nodes[lo][1]];
      };
      let at = hay.indexOf(q);
      while (at !== -1 && state.ranges.length < 1000) {
        const [startNode, startOffset] = locate(at);
        const [endNode, endOffset] = locate(at + q.length - 1);
        const range = document.createRange();
        range.setStart(startNode, startOffset);
        range.setEnd(endNode, endOffset + 1);
        state.ranges.push(range);
        at = hay.indexOf(q, at + q.length);
      }
    }
    if (!state.ranges.length) unpaint();
  } else if (action === "next" || action === "previous") {
    const n = state.ranges.length;
    if (n) state.index = (state.index + (action === "next" ? 1 : n - 1)) % n;
  }
  if (state.ranges.length) paint();
  return result();
}
