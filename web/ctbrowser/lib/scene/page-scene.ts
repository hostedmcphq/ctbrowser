// The topic pages' scenes: one set piece each, alive with the clock in the hero and moved by the
// scroll after it, then pushed back behind the text blocks.
import { createWorld, type World } from "./world";
import { createMark } from "./pieces/mark";
import { createPhone } from "./pieces/phone";
import { createAds, AD_COUNT } from "./pieces/ads";
import { createTunnel } from "./pieces/tunnel";
import { createVault } from "./pieces/vault";
import { createTabs } from "./pieces/tabs";
import { createDevices } from "./pieces/devices";
import { clamp, smooth, lerp, easeOut } from "./util";
import type { Tier } from "./tier";

type Frame = (time: number, hero: number, page: number) => { flash?: number; dim?: number };
type Opts = { tier: Tier; shots: string; lite: boolean; t0: number };

/** Ad blocker: the phone behind its shield, ads arriving in a loop and breaking on it. */
function adBlocker(world: World, { shots, lite }: Opts): Frame {
  const phone = createPhone({ shots });
  const ads = createAds({ lite });
  phone.group.add(ads.group);
  world.scene.add(phone.group);
  return (time, hero, page) => {
    const loop = (time * 0.11) % 1.3; // ten ads, then a pause with the clean page
    // The ads stop once the text starts: their sparks would glow through the headings.
    const show = 1 - smooth(0.3, 0.8, hero);
    const blocked = ads.update({ progress: loop, on: true, show, time, camera: world.camera, height: world.height });
    phone.setWipe(clamp(blocked / AD_COUNT));
    phone.group.rotation.set(0, 0.42 - hero * 0.3 + Math.sin(time * 0.4) * 0.03, 0);
    phone.group.position.y = Math.sin(time * 0.7) * 0.04;
    world.look([2.2 - page * 1.2, 0.8, 7.4 - hero * 0.8], [0, 0.1, 0], 1);
    return {};
  };
}

/** Security: the keyhole, and the camera through it into the corridor as the page scrolls. */
function security(world: World, { lite }: Opts): Frame {
  const gate = createMark();
  gate.group.scale.setScalar(1.6);
  world.scene.add(gate.group);
  const tunnel = createTunnel({ length: 64, lite });
  tunnel.group.position.z = -3;
  world.scene.add(tunnel.group);
  return (time, hero, page) => {
    const into = smooth(0.15, 1, hero); // 0: facing the keyhole, 1: through it
    const z = lerp(8.5, -6, into) - page * 34;
    world.look([0, 0.11, z], [0, 0.11, z - 20], 1 - into);
    gate.group.rotation.set(0, Math.sin(time * 0.3) * 0.05 * (1 - into), 0);
    gate.set(1.1 + into * 0.6, time);
    gate.body.visible = z > 0.1;
    tunnel.update({ time, show: clamp(into * 3 + 0.3), twist: page * 2 });
    const flash = Math.exp(-Math.pow((z - 0.1) / 1.3, 2)) * 0.9;
    // The corridor is dark lines only, so it can stay closer behind the text than a lit screen.
    return { flash, dim: smooth(0.35, 0.9, hero) * 0.72 };
  };
}

/** Privacy: the vault. */
function privacy(world: World, { shots, lite }: Opts): Frame {
  const vault = createVault({ lite, shots });
  world.scene.add(vault.group);
  return (time, hero, page) => {
    vault.update({ time, show: 1 });
    const a = 0.25 + page * 1.6;
    world.look([Math.sin(a) * 7.4, 0.9 + hero * 0.4, Math.cos(a) * 7.4], [0, 0.2, 0], 1);
    return {};
  };
}

/** Features: tab cards that settle into the grid when the page opens. */
function features(world: World, { shots, t0 }: Opts): Frame {
  const tabs = createTabs({ shots });
  world.scene.add(tabs.group);
  return (time, hero, page) => {
    const settle = Math.max(easeOut((time - t0) / 3.2) * 0.85, hero);
    tabs.update({ time, show: 1, progress: settle });
    tabs.group.rotation.y += page * 0.5;
    world.look([0.6, 0.4, 12.5 - hero * 1.5], [0, 0.6, 0], 1);
    return {};
  };
}

/** Download: a laptop and a phone on a dark mirror. */
function download(world: World, { shots }: Opts): Frame {
  const devices = createDevices({ shots });
  world.scene.add(devices.group);
  return (time, hero, page) => {
    devices.update({ time, show: 1, progress: page });
    world.look([0.8, 1.6 + hero * 0.6, 10 - hero], [0.6, 0, 0.4], 1);
    return {};
  };
}

const SCENES: Record<string, (w: World, o: Opts) => Frame> = { "ad-blocker": adBlocker, security, "private-browsing": privacy, features, download };

export function createPage(canvas: HTMLCanvasElement, { kind, tier, shots }: { kind: string; tier: Tier; shots: string }) {
  const world = createWorld(canvas, { tier });
  const make = SCENES[kind];
  if (!make) throw new Error(`no scene for ${kind}`);
  const frame = make(world, { tier, shots, lite: tier === "lite", t0: performance.now() / 1000 });
  return {
    /** hero: 0..1 through the hero; page: 0..1 through the whole page. */
    frame(time: number, hero: number, page: number) {
      const r = frame(time, hero, page);
      // The mix happens before the sRGB output: 0.95 leaves a faint ghost of the set piece behind the text.
      world.render(time, r.dim ?? smooth(0.35, 0.9, hero) * 0.95);
      return { flash: r.flash ?? 0 };
    },
    lowerQuality: () => world.lowerQuality(),
    dispose: () => world.dispose(),
  };
}

