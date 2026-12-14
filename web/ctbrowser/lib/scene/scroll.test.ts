// node --test lib/scene/  (Node 26 runs TypeScript as is)
import { test } from "node:test";
import assert from "node:assert/strict";
import { where } from "./where.ts";
import { pickTier } from "./tier.ts";

// Three chapters of 1000 px each, a 800 px window; the middle of the window is what counts.
const tops = [0, 1000, 2000];
const hs = [1000, 1000, 1000];
const VH = 800;
const at = (y: number) => where(tops, hs, y, VH, {});

test("in the middle of a chapter the scene holds that chapter", () => {
  const w = at(2500 - VH / 2);
  assert.deepEqual(w.at, { i: 2, j: 2, f: 0 });
  assert.equal(w.active, 2);
  assert.equal(w.p[2], 0.5);
  assert.equal(w.p[0], 1);
});

test("near a border the scene is between two chapters", () => {
  const w = at(1000 - VH / 2 - 40); // 40 px before the border, inside half a step (0.225 × 800 px)
  assert.equal(w.at.i, 0);
  assert.equal(w.at.j, 1);
  assert.ok(w.at.f > 0 && w.at.f < 0.5, `f ${w.at.f}`);
  const after = at(1000 - VH / 2 + 40);
  assert.equal(after.at.i, 0);
  assert.equal(after.at.j, 1);
  assert.ok(after.at.f > 0.5 && after.at.f < 1, `f ${after.at.f}`);
});

test("scrolling back gives the same state as scrolling forward", () => {
  for (const y of [0, 333, 777, 1234, 1900]) assert.deepEqual(at(y), at(y));
  const forward = [100, 600, 1200].map(at);
  const back = [1200, 600, 100].map(at).reverse();
  assert.deepEqual(forward, back);
});

test("a longer step makes the flight start earlier", () => {
  const y = 1000 - VH / 2 - 300; // 300 px before the border
  assert.equal(where(tops, hs, y, VH, {}).at.j, 0);
  assert.equal(where(tops, hs, y, VH, { 0: 1.0 }).at.j, 1);
});

const env = { forced: null, reduce: false, saveData: false, webgl2: true, width: 1440, cores: 8, memory: 8 };

test("tiers", () => {
  assert.equal(pickTier(env), "full");
  assert.equal(pickTier({ ...env, forced: "lite" }), "lite");
  assert.equal(pickTier({ ...env, forced: "nonsense" }), "full");
  assert.equal(pickTier({ ...env, reduce: true }), "poster");
  assert.equal(pickTier({ ...env, saveData: true }), "poster");
  assert.equal(pickTier({ ...env, webgl2: false }), "poster");
  assert.equal(pickTier({ ...env, width: 390 }), "lite");
  assert.equal(pickTier({ ...env, cores: 4 }), "lite");
  assert.equal(pickTier({ ...env, memory: 2 }), "lite");
});
