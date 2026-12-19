// The core's procedural runner (rust/src/app/procedural.js), which desktop, Android and iOS pages
// run: it waits while the tab is hidden and slows down when a pass is costly.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

const source = readFileSync(new URL("../../../../rust/src/app/procedural.js", import.meta.url), "utf8");

/** A page with one :has-text rule; every pass reads `body *` once. */
function page({ cost = 0 } = {}) {
  const env = { passes: 0, timers: [], listeners: {}, observer: null };
  const document = {
    hidden: false,
    readyState: "complete",
    documentElement: {},
    querySelectorAll() {
      env.passes++;
      const until = Date.now() + cost;
      while (Date.now() < until) { /* a costly page */ }
      return [];
    },
    addEventListener(type, fn) { env.listeners[type] = fn; },
  };
  class MutationObserver {
    constructor(cb) { env.observer = cb; }
    observe() {}
  }
  const setTimeout = (fn, ms) => env.timers.push({ fn, ms });
  const run = new Function("R", "window", "document", "MutationObserver", "setTimeout", "location", source);
  run([JSON.stringify({ selector: [{ type: "has-text", arg: "Sponsored" }], action: null })],
    {}, document, MutationObserver, setTimeout, { pathname: "/", search: "" });
  env.document = document;
  env.fire = () => { const t = env.timers.shift(); t.fn(); };
  return env;
}

test("a mutation runs one pass after 300 ms", () => {
  const p = page();
  assert.equal(p.passes, 1, "the first pass at load");
  p.observer();
  p.observer();
  assert.equal(p.timers.length, 1, "one pass for a burst");
  assert.equal(p.timers[0].ms, 300);
  p.fire();
  assert.equal(p.passes, 2);
});

test("a hidden tab waits and catches up when shown", () => {
  const p = page();
  p.document.hidden = true;
  p.observer();
  assert.equal(p.timers.length, 0, "nothing scheduled while hidden");
  p.document.hidden = false;
  p.listeners.visibilitychange();
  assert.equal(p.timers.length, 1);
  p.fire();
  assert.equal(p.passes, 2);
  p.listeners.visibilitychange();
  assert.equal(p.timers.length, 0, "shown again with nothing new: no pass");
});

test("a costly pass spaces the next ones out", () => {
  const p = page({ cost: 60 });
  p.observer();
  p.fire();
  p.observer();
  assert.ok(p.timers[0].ms >= 600, `next pass after ${p.timers[0].ms} ms`);
  assert.ok(p.timers[0].ms <= 2000);
});
