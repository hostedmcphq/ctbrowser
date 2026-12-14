// "Small, because the system already has the engine": a large lattice for the page engine already on
// the device (Android System WebView), and the small CTBrowser mark that docks into it and lights it.
import * as THREE from "three";
import { clamp, easeOut, glowTexture, lightSprite, labelSprite, MUTED } from "../util";
import { createMark } from "./mark";

export function createEngine({ engineName = "Android System WebView" } = {}) {
  const group = new THREE.Group();
  const ico = new THREE.IcosahedronGeometry(3.2, 3);
  const latticeMat = new THREE.LineBasicMaterial({ color: MUTED, transparent: true, opacity: 0.28 });
  const lattice = new THREE.LineSegments(new THREE.WireframeGeometry(ico), latticeMat);
  const nodes = new THREE.Points(ico, new THREE.PointsMaterial({ color: 0xe7eaef, size: 0.05, transparent: true, opacity: 0.7 }));
  const inner = new THREE.LineSegments(new THREE.WireframeGeometry(new THREE.IcosahedronGeometry(1.9, 1)), new THREE.LineBasicMaterial({ color: MUTED, transparent: true, opacity: 0.18 }));
  group.add(lattice, nodes, inner);
  // The core light stays small: at full it is a warm centre, not a screen of saffron (mockup g5).
  const core = lightSprite(glowTexture(), 0xffffff, 2);
  group.add(core);
  const small = createMark({ light: false });
  small.group.scale.setScalar(0.32);
  group.add(small.group);
  const label = labelSprite(engineName, { color: "#9aa3b0", size: 30 }, [3.4, 0.64]);
  label.position.set(-1.6, -3.7, 0);
  group.add(label);
  const name = labelSprite("CTBrowser", { color: "#e7eaef", size: 30 }, [3.4, 0.64]);
  group.add(name);
  const from = new THREE.Vector3(5.5, 2.4, 6), to = new THREE.Vector3(0, 0, 0), off = new THREE.Vector3(0.6, 0.25, 0);
  return {
    group,
    update({ progress, time, show }: { progress: number; time: number; show: number }) {
      group.visible = show > 0.01;
      lattice.rotation.y = nodes.rotation.y = time * 0.06;
      inner.rotation.y = -time * 0.1;
      inner.rotation.x = time * 0.05;
      const d = easeOut(clamp((progress - 0.1) / 0.55));
      small.group.position.copy(from).lerp(to, d);
      small.group.rotation.set(0.2 * (1 - d), -0.9 * (1 - d) + Math.sin(time * 0.5) * 0.05, 0);
      const lit = clamp((progress - 0.55) / 0.25);
      small.set(0.5 + lit * 0.5, time);
      core.material.opacity = lit * 0.16 * show;
      core.scale.setScalar(1.4 + lit * 1.2);
      latticeMat.opacity = (0.22 + lit * 0.2) * show;
      name.position.copy(small.group.position).add(off);
      name.material.opacity = show * (1 - lit * 0.6);
      label.material.opacity = show;
    },
  };
}
