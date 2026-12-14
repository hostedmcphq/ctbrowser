// The page's icon for the tab strip and lists (docs/superpowers/plans/2026-12-09-desktop-p1-ui.md,
// Task 2): fetched here, in the page's own connection (Secure DNS, the page's cookie rules), and
// posted to the app as a data URL. Main frame of web pages only; the app checks the bytes.
(() => {
  if (window.top !== window || !/^https?:$/.test(location.protocol)) return;
  const pick = () => {
    let best = null;
    let bestSize = 0;
    for (const link of document.querySelectorAll('link[rel~="icon" i], link[rel="shortcut icon" i], link[rel~="apple-touch-icon" i]')) {
      if (!link.href) continue;
      const size = parseInt((link.getAttribute("sizes") || "").split(/[x\s]/i)[0], 10) || 16;
      // The largest up to 64 px, else the smallest above.
      const better = best === null || (size <= 64 ? size > bestSize || bestSize > 64 : bestSize > 64 && size < bestSize);
      if (better) {
        best = link.href;
        bestSize = size;
      }
    }
    return best || new URL("/favicon.ico", location.href).href;
  };
  const send = async () => {
    try {
      const answer = await fetch(pick(), { credentials: "same-origin" });
      if (!answer.ok || answer.type === "opaque") return;
      const blob = await answer.blob();
      if (blob.size === 0 || blob.size > 65536) return;
      const data = await new Promise((resolve, reject) => {
        const reader = new FileReader();
        reader.onload = () => resolve(reader.result);
        reader.onerror = reject;
        reader.readAsDataURL(blob);
      });
      window.__ctPost(JSON.stringify({ k: "favicon", d: String(data) }));
    } catch (e) {
      // No icon: the tab keeps the site's letter.
    }
  };
  if (document.readyState === "complete") send();
  else addEventListener("load", send, { once: true });
})();
