// As much of the DOM as dom.ts h() uses.
export class El {
  constructor(tag) {
    Object.assign(this, { tag, className: "", attrs: {}, children: [], on: {} });
    this.classList = { add: (c) => (this.className += ` ${c}`), remove: (c) => (this.className = this.className.split(" ").filter((x) => x !== c).join(" ")) };
    this.style = { setProperty: (k, v) => (this.attrs[k] = v) };
  }
  setAttribute(k, v) { this.attrs[k] = v; }
  getAttribute(k) { return this.attrs[k] ?? null; }
  removeAttribute(k) { delete this.attrs[k]; }
  addEventListener(k, f) { this.on[k] = f; }
  focus() { El.focused = this; }
  append(...c) { this.children.push(...c); }
  get text() { return this.children.map((c) => (typeof c === "string" ? c : c.text)).join(""); }
  all(cls) { return this.children.flatMap((c) => (typeof c === "string" ? [] : [...(c.className.split(" ").includes(cls) ? [c] : []), ...c.all(cls)])); }
}
