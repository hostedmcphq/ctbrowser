// Trackers around the phone: each one pulls data out along a beam until the beam is cut. The names
// are the trackers on the demo page (web/demo), plus fbclid, the tracking parameter in links.
import * as THREE from "three";
import { clamp, rng, glowTexture, lightSprite, labelSprite, ALERT } from "../util";
import { createSparks } from "./sparks";

export const TRACKER_NAMES = ["gtag.js", "beacon.js", "pixel.gif", "stats.gif", "?fbclid="];
const SOURCE = new THREE.Vector3(0, 1.3, 0.12); // the top of the phone, where the page is
const UP = new THREE.Vector3(0, 1, 0);

function segment(mesh: THREE.Mesh, a: THREE.Vector3, b: THREE.Vector3) {
  const d = b.clone().sub(a), len = d.length();
  mesh.visible = len > 1e-3;
  mesh.position.copy(a).addScaledVector(d, 0.5);
  mesh.scale.set(1, Math.max(len, 1e-4), 1);
  mesh.quaternion.setFromUnitVectors(UP, d.normalize());
}

export function createTrackers() {
  const group = new THREE.Group();
  const R = rng(1234);
  const beamGeo = new THREE.CylinderGeometry(0.008, 0.008, 1, 6, 1, true);
  const sparks = createSparks(TRACKER_NAMES.length * 24);
  group.add(sparks.points);
  const items = TRACKER_NAMES.map((name, j) => {
    const az = Math.PI * (0.15 + j * 0.17) + (R() - 0.5) * 0.15;
    const node = new THREE.Vector3(Math.cos(az) * 2.9, 0.6 + (R() - 0.3) * 2.2, -0.4 - Math.sin(az) * 1.6);
    if (j % 2) node.x *= -1;
    const shell = new THREE.Mesh(new THREE.IcosahedronGeometry(0.2, 1), new THREE.MeshStandardMaterial({ color: 0x5b6472, metalness: 0.5, roughness: 0.35, flatShading: true, transparent: true, wireframe: true }));
    const core = new THREE.Mesh(new THREE.SphereGeometry(0.11, 20, 14), new THREE.MeshBasicMaterial({ color: new THREE.Color(ALERT).multiplyScalar(1.5), transparent: true }));
    const label = labelSprite(name, { color: "#e7eaef", size: 36 });
    label.position.set(0.3, 0, 0);
    const aura = lightSprite(glowTexture(), ALERT, 0.9);
    aura.material.opacity = 0.5;
    const orb = new THREE.Group();
    orb.add(shell, core, label, aura);
    orb.position.copy(node);
    const beamMat = new THREE.MeshBasicMaterial({ color: new THREE.Color(ALERT).multiplyScalar(0.9), transparent: true, opacity: 0.7, depthWrite: false });
    const a = new THREE.Mesh(beamGeo, beamMat), b = new THREE.Mesh(beamGeo, beamMat);
    const pulses = Array.from({ length: 3 }, () => {
      const p = new THREE.Mesh(new THREE.SphereGeometry(0.028, 8, 6), new THREE.MeshBasicMaterial({ color: new THREE.Color(ALERT).multiplyScalar(1.8), transparent: true }));
      group.add(p);
      return p;
    });
    const flash = lightSprite(glowTexture(), 0xffffff, 0.8);
    group.add(orb, a, b, flash);
    const sv = Array.from({ length: 24 }, () => new THREE.Vector3(R() - 0.5, R() - 0.5, R() - 0.5).normalize().multiplyScalar(0.5 + R() * 1.4));
    return { node, orb, shell, core, label, a, b, beamMat, pulses, flash, sv, t: 0.2 + j * 0.12, drift: new THREE.Vector3(R() - 0.5, -1, R() - 0.5).normalize() };
  });

  const mid = new THREE.Vector3(), aEnd = new THREE.Vector3(), bStart = new THREE.Vector3(), nodeNow = new THREE.Vector3();
  const grey = new THREE.Color(0x3a4452), hot = new THREE.Color(ALERT).multiplyScalar(1.5);
  return {
    group,
    /** progress: 0..1, each beam is cut at its own point. Returns how many are cut. */
    update({ progress, show, time, height }: { progress: number; show: number; time: number; height: number }): number {
      group.visible = show > 0.01;
      let cut = 0;
      items.forEach((it, j) => {
        const a = clamp((progress - it.t) / 0.12);
        if (progress >= it.t) cut++;
        nodeNow.copy(it.node).addScaledVector(it.drift, a * a * 0.9);
        it.orb.position.copy(nodeNow);
        it.orb.rotation.y = time * 0.4 + j;
        it.orb.rotation.x = time * 0.25;
        it.core.material.color.copy(hot).lerp(grey, a);
        it.shell.material.opacity = it.core.material.opacity = show * (1 - a * 0.75);
        it.label.material.opacity = show * (1 - a * 0.6);
        mid.copy(SOURCE).lerp(it.node, 0.55);
        aEnd.copy(mid).lerp(SOURCE, a);
        bStart.copy(mid).lerp(nodeNow, a);
        segment(it.a, SOURCE, aEnd);
        segment(it.b, bStart, nodeNow);
        it.beamMat.opacity = 0.7 * show * (1 - a);
        it.pulses.forEach((p, k) => {
          const u = (time * 0.45 + k / 3 + j * 0.13) % 1;
          p.position.copy(SOURCE).lerp(it.node, u);
          p.visible = show > 0.01 && progress < it.t;
          p.material.opacity = show * Math.sin(u * Math.PI);
        });
        const f = a > 0 && a < 1 ? 1 - a : 0;
        it.flash.position.copy(mid);
        it.flash.material.opacity = f * show;
        it.flash.scale.setScalar(0.3 + a * 1.4);
        it.sv.forEach((v, i) => {
          const idx = j * 24 + i;
          if (a > 0 && a < 1 && show > 0.5) sparks.set(idx, mid.x + v.x * a, mid.y + v.y * a - a * a * 0.3, mid.z + v.z * a, 1 - a, 0.04 + (1 - a) * 0.05);
          else sparks.hide(idx);
        });
      });
      sparks.commit(height);
      return cut;
    },
  };
}
