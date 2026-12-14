// A page that asks before it is left (a form being filled: beforeunload). Told to the app once per
// document, so Tabs kept in memory never drops its webview (P4 Task 6). Main frame only.
(() => {
  if (window.top !== window) return;
  let told = false;
  const tell = () => {
    if (told) return;
    told = true;
    window.__ctPost(JSON.stringify({ k: "guard" }));
  };
  const add = window.addEventListener;
  window.addEventListener = function (type, ...rest) {
    if (type === "beforeunload") tell();
    return add.call(this, type, ...rest);
  };
  let o = window;
  while (o && !Object.getOwnPropertyDescriptor(o, "onbeforeunload")) o = Object.getPrototypeOf(o);
  const d = o && Object.getOwnPropertyDescriptor(o, "onbeforeunload");
  if (d && d.set && d.configurable) {
    Object.defineProperty(o, "onbeforeunload", {
      ...d,
      set(v) {
        if (v) tell();
        d.set.call(this, v);
      },
    });
  }
})();
