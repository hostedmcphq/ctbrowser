// Sound in the page for the tab strip's audio icon (docs/superpowers/plans/2026-12-09-desktop-p1-ui.md,
// Task 3): media elements of the main frame playing with sound. Told to the app on a change only.
(() => {
  if (window.top !== window) return;
  let last = false;
  let timer = 0;
  const audible = () =>
    [...document.querySelectorAll("video, audio")].some((m) => !m.paused && !m.ended && !m.muted && m.volume > 0);
  const check = () => {
    clearTimeout(timer);
    timer = setTimeout(() => {
      const on = audible();
      if (on !== last) {
        last = on;
        window.__ctPost(JSON.stringify({ k: "audible", a: on }));
      }
    }, 300);
  };
  for (const name of ["play", "playing", "pause", "ended", "volumechange", "emptied"]) {
    document.addEventListener(name, check, true);
  }
})();
