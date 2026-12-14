// The home page journey. One world, set pieces along -z, a camera that flies between them as the
// page scrolls: the mark, the phone and its shield, the trackers, through the keyhole into the
// tunnel, out to the engine, past the vault, back to the mark.
import * as THREE from "three";
import { createWorld } from "./world";
import { createMark } from "./pieces/mark";
import { createPhone } from "./pieces/phone";
import { createAds, AD_COUNT } from "./pieces/ads";
import { createTrackers } from "./pieces/trackers";
import { createTunnel } from "./pieces/tunnel";
import { createEngine } from "./pieces/engine";
import { createVault } from "./pieces/vault";
import { clamp, smooth, lerp, easeOut, type V3 } from "./util";
import type { At } from "./where";
import type { Tier } from "./tier";

const P: V3 = [0, 0, -40], G: V3 = [0, 0, -82], E: V3 = [0, 0, -158], V: V3 = [0, 0, -198], Z: V3 = [0, 0, -238];

type Pose = { pos: V3; tgt: V3; sx: number };
/** Camera per chapter, given the chapter's own progress. sx: +1 subject right of the text, -1 left. */
const POSE: ((p: number) => Pose)[] = [
  (p) => ({ pos: [0, 0.25 + p * 0.6, 8.6 - p * 1.2], tgt: [0, 0, 0], sx: 1 }),
  (p) => ({ pos: [2.4 - p * 0.6, 0.9, P[2] + 7.6 - p * 0.6], tgt: [0, 0.1, P[2]], sx: 1 }),
  (p) => ({ pos: [0, 0.05, P[2] + 7.4 - p * 0.5], tgt: [0, 0.05, P[2]], sx: 1 }),
  (p) => ({ pos: [-2.8 + p * 0.8, 1.2, P[2] + 7.8], tgt: [0, 0.4, P[2]], sx: -1 }),
  (p) => ({ pos: [0, 0.11, G[2] - 10 - p * 34], tgt: [0, 0.11, G[2] - 60 - p * 34], sx: 1 }),
  (p) => ({ pos: [0.4 - p * 0.8, 0.8, E[2] + 11 - p * 1.5], tgt: [0, 0, E[2]], sx: 1 }),
  (p) => ({ pos: [1.6, 0.9 + p * 0.3, V[2] + 7.2], tgt: [0, 0.2, V[2]], sx: -1 }),
  () => ({ pos: [0, 0.2, Z[2] + 8.5], tgt: [0, 0, Z[2]], sx: 0 }),
];
// Waypoints for the longer flights, so the camera goes around things instead of through them.
const VIA: Record<number, { pos: V3[]; tgt: V3[] }> = {
  0: { pos: [[-4.5, 1.6, -4], [-3, 1.6, -24]], tgt: [[-1, 0.3, -18]] },
  3: { pos: [[-4.5, 1.8, -52], [0, 0.11, -68]], tgt: [[0, 0.11, G[2]]] },
  5: { pos: [[6, 2.2, -168], [5, 1.6, -186]], tgt: [[0, 0, -178]] },
  6: { pos: [[3, 1.2, -218]], tgt: [] },
};

const curve = (pts: V3[], f: number): V3 => {
  const v = new THREE.CatmullRomCurve3(pts.map((p) => new THREE.Vector3(...p)), false, "centripetal").getPoint(f);
  return [v.x, v.y, v.z];
};
const mix = (a: V3, b: V3, f: number): V3 => [lerp(a[0], b[0], f), lerp(a[1], b[1], f), lerp(a[2], b[2], f)];

export function createHome(canvas: HTMLCanvasElement, { tier, shots }: { tier: Tier; shots: string }) {
  const world = createWorld(canvas, { tier });
  const { scene, camera } = world;
  const lite = tier === "lite";

  const hero = createMark(); scene.add(hero.group);
  const phone = createPhone({ shots }); phone.group.position.set(...P); scene.add(phone.group);
  const ads = createAds({ lite }); phone.group.add(ads.group);
  const trackers = createTrackers(); trackers.group.position.set(...P); scene.add(trackers.group);
  const gate = createMark(); gate.group.position.set(...G); gate.group.scale.setScalar(1.6); scene.add(gate.group);
  const tunnel = createTunnel({ length: 64, lite }); tunnel.group.position.set(G[0], G[1], G[2] - 3); scene.add(tunnel.group);
  const engine = createEngine(); engine.group.position.set(...E); scene.add(engine.group);
  const vault = createVault({ lite, shots }); vault.group.position.set(...V); scene.add(vault.group);
  const end = createMark(); end.group.position.set(...Z); scene.add(end.group);

  const t0 = performance.now() / 1000;
  const state: { blocking: boolean; wipe: number | null } = { blocking: true, wipe: null };
  const pose = (i: number, p: number) => POSE[i](clamp(p));

  /** at: the step between chapters; p: each chapter's progress. */
  function frame(time: number, at: At, p: number[]) {
    const intro = easeOut((time - t0) / 2.4);
    let cam: Pose;
    if (at.i === at.j) cam = pose(at.i, p[at.i]);
    else {
      const a = pose(at.i, 1), b = pose(at.j, 0), via = VIA[at.i], f = at.f;
      cam = {
        pos: via ? curve([a.pos, ...via.pos, b.pos], f) : mix(a.pos, b.pos, f),
        tgt: via && via.tgt.length ? curve([a.tgt, ...via.tgt, b.tgt], f) : mix(a.tgt, b.tgt, f),
        sx: lerp(a.sx, b.sx, smooth(0.2, 0.8, f)),
      };
    }
    world.look(cam.pos, cam.tgt, cam.sx);
    const c = at.i + at.f; // where we are, as a float chapter

    // Hero mark: turns in and lights up when the page opens, then drifts.
    hero.group.rotation.set(0.05 + Math.sin(time * 0.3) * 0.02, -0.42 - (1 - intro) * 2.4 + Math.sin(time * 0.45) * 0.05, 0.04);
    hero.group.position.y = Math.sin(time * 0.6) * 0.04;
    hero.set(smooth(0.35, 1, intro) * 1.1, time);

    // Phone: turned toward the ads, then square for the proof, then aside for the trackers. Its
    // screen is not fogged, so it is hidden while far away (it would show through the hero's C).
    phone.group.visible = c > 0.35 && c < 3.9;
    const rotY = c < 1 ? 0.42 : c < 2 ? lerp(0.42, 0, c - 1) : c < 3 ? lerp(0, -0.35, c - 2) : -0.35;
    phone.group.rotation.set(0, rotY + Math.sin(time * 0.4) * 0.03, 0);
    phone.group.position.y = P[1] + Math.sin(time * 0.7) * 0.04;
    const adsShow = clamp(1 - Math.abs(c - 1.15) * 1.4);
    const blocked = ads.update({ progress: p[1], on: state.blocking, show: adsShow, time, camera, height: world.height });
    // The page behind the shield: clean as the ads are blocked; the proof chapter replays off and on.
    let wipe: number;
    if (c < 1.5) wipe = state.blocking ? clamp(blocked / AD_COUNT) : 0;
    else if (c < 2.5) wipe = state.wipe ?? 1 - smooth(0.05, 0.3, p[2]) + smooth(0.5, 0.85, p[2]);
    else wipe = 1;
    phone.setWipe(wipe);
    trackers.update({ progress: p[3], show: clamp(1 - Math.abs(c - 3.1) * 1.6), time, height: world.height });

    gate.group.rotation.set(0, Math.sin(time * 0.3) * 0.04 * (1 - smooth(3.2, 3.6, c)), 0);
    gate.set(1.1 + smooth(3.3, 3.8, c) * 0.6, time);
    gate.body.visible = camera.position.z > G[2] + 0.1;
    // The corridor and its end light fade out before the engine, which sits just past the end light.
    tunnel.update({ time, show: clamp((c - 3.2) * 3) * clamp((5.0 - c) * 2.5), twist: (p[4] ?? 0) * 1.2 });
    engine.update({ progress: p[5], time, show: clamp(1 - Math.abs(c - 5) * 1.2) });
    vault.update({ time, show: clamp(1 - Math.abs(c - 6) * 1.2) });
    end.group.rotation.set(0, Math.sin(time * 0.4) * 0.15, 0);
    end.set(0.9, time);

    // The keyhole flash as the camera passes through the gate.
    const dz = camera.position.z - (G[2] + 0.1);
    const flash = at.i === 3 && at.j === 4 ? Math.exp(-Math.pow(dz / 1.3, 2)) * 0.95 : 0;
    const dim = c > 6.6 ? clamp((c - 6.6) * 1.5) * 0.88 : 0; // the closing text sits over the last mark
    world.render(time, dim);
    return { blocked, flash };
  }

  return {
    frame, state,
    lowerQuality: () => world.lowerQuality(),
    dispose: () => world.dispose(),
  };
}
