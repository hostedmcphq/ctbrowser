// The browser's own menu for a link, an image or selected text (docs/superpowers/plans/
// 2026-12-09-desktop-p2-page.md, Task 2). The page's own menu and editable fields keep theirs.
(() => {
  if (window.top !== window) return;
  const editable = (el) =>
    !!el && !!el.closest && !!el.closest("input, textarea, select, [contenteditable]:not([contenteditable='false'])");
  const selected = (e) => {
    const sel = getSelection();
    if (!sel || sel.isCollapsed || sel.rangeCount === 0) return "";
    for (let i = 0; i < sel.rangeCount; i++) {
      for (const r of sel.getRangeAt(i).getClientRects()) {
        if (e.clientX >= r.left && e.clientX <= r.right && e.clientY >= r.top && e.clientY <= r.bottom) {
          return sel.toString().trim();
        }
      }
    }
    return "";
  };
  window.addEventListener("contextmenu", (e) => {
    if (e.defaultPrevented) return;
    const target = e.target instanceof Element ? e.target : e.target && e.target.parentElement;
    if (!target || editable(target)) return;
    const link = target.closest("a[href]");
    const img = target.closest("img");
    const m = { k: "menu", x: e.clientX, y: e.clientY };
    if (link) {
      m.h = link.href;
      const t = (link.innerText || "").trim();
      if (t) m.t = t.slice(0, 300);
    }
    if (img && (img.currentSrc || img.src)) {
      m.s = img.currentSrc || img.src;
      m.w = !img.naturalWidth;
    }
    if (!link && !img) {
      const q = selected(e);
      if (q) m.q = q.slice(0, 1000);
    }
    if (!m.h && !m.s && !m.q) return;
    e.preventDefault();
    window.__ctPost(JSON.stringify(m));
  });
})();
