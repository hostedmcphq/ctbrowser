// Every platform CTBrowser is made for, side by side: a laptop with the desktop app (a real
// screenshot, public/scene/desktop-root.webp) and a phone with the Android app, on a dark mirror.
import * as THREE from "three";
import { RoundedBoxGeometry } from "three/addons/geometries/RoundedBoxGeometry.js";
import { imageTexture } from "../util";
import { createPhone } from "./phone";

const metal = () => new THREE.MeshPhysicalMaterial({ color: 0x1b2330, metalness: 0.85, roughness: 0.3, clearcoat: 0.6, clearcoatRoughness: 0.2 });

function laptop() {
  const g = new THREE.Group();
  const W = 4.2, H = (W * 800) / 1280;
  const base = new THREE.Mesh(new RoundedBoxGeometry(W + 0.5, 0.12, 3.0, 4, 0.06), metal());
  base.position.set(0, 0, 1.5);
  g.add(base);
  const pad = new THREE.Mesh(new THREE.PlaneGeometry(1.4, 0.9), new THREE.MeshStandardMaterial({ color: 0x252d38, metalness: 0.6, roughness: 0.4 }));
  pad.rotation.x = -Math.PI / 2;
  pad.position.set(0, 0.062, 2.35);
  g.add(pad);
  const lid = new THREE.Group();
  lid.position.set(0, 0.06, 0.02);
  g.add(lid);
  const shell = new THREE.Mesh(new RoundedBoxGeometry(W + 0.5, H + 0.42, 0.1, 4, 0.06), metal());
  shell.position.set(0, (H + 0.42) / 2, 0);
  lid.add(shell);
  const screen = new THREE.Mesh(new THREE.PlaneGeometry(W, H), new THREE.MeshBasicMaterial({ map: imageTexture("/scene/desktop-root.webp"), color: new THREE.Color(0.62, 0.62, 0.62) }));
  screen.position.set(0, (H + 0.42) / 2 + 0.03, 0.051);
  lid.add(screen);
  lid.rotation.x = -0.18;
  return { g, lid };
}

export function createDevices({ shots }: { shots: string }) {
  const group = new THREE.Group();
  const lap = laptop();
  lap.g.position.set(-1.2, -1.2, 0);
  lap.g.rotation.y = 0.28;
  group.add(lap.g);
  const phone = createPhone({ shots });
  phone.setWipe(1);
  phone.group.scale.setScalar(0.85);
  phone.group.position.set(2.8, 0.05, 1.4);
  phone.group.rotation.set(0, -0.35, 0.02);
  group.add(phone.group);
  const floor = new THREE.Mesh(new THREE.CircleGeometry(7, 96), new THREE.MeshPhysicalMaterial({ color: 0x0e141d, metalness: 0.9, roughness: 0.35 }));
  floor.rotation.x = -Math.PI / 2;
  floor.position.y = -1.27;
  group.add(floor);
  return {
    group,
    update({ time, show, progress = 0 }: { time: number; show: number; progress?: number }) {
      group.visible = show > 0.01;
      group.rotation.y = Math.sin(time * 0.15) * 0.12 - progress * 0.5;
      lap.lid.rotation.x = -0.18 - Math.sin(time * 0.4) * 0.01;
      phone.group.position.y = 0.05 + Math.sin(time * 0.7) * 0.06;
    },
  };
}
