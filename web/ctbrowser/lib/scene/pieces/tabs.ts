// The tab grid of the app, in 3D: tab cards that fly in from a loose cloud and settle into the grid,
// the way the tab switcher shows them. The pages are the app's own screenshots.
import * as THREE from "three";
import { RoundedBoxGeometry } from "three/addons/geometries/RoundedBoxGeometry.js";
import { rng, clamp, smooth, imageTexture } from "../util";

export function createTabs({ shots }: { shots: string }) {
  const pics = [`${shots}/clean.webp`, `${shots}/shield.webp`, `${shots}/ads.webp`, `${shots}/clean.webp`, "/scene/desktop-root.webp", `${shots}/clean.webp`, `${shots}/shield.webp`, "/scene/desktop-privacy.webp", `${shots}/clean.webp`];
  const group = new THREE.Group();
  const R = rng(9);
  const cardW = 1.15, cardH = 1.15 * 1.45;
  const cardGeo = new RoundedBoxGeometry(cardW + 0.08, cardH + 0.32, 0.05, 4, 0.06);
  const frame = new THREE.MeshPhysicalMaterial({ color: 0x1a212c, metalness: 0.6, roughness: 0.35, clearcoat: 0.6 });
  // Phone shots show their top part, the part the tab switcher shows; desktop shots show whole.
  const fullGeo = new THREE.PlaneGeometry(cardW, cardH);
  const topGeo = new THREE.PlaneGeometry(cardW, cardH);
  const uv = topGeo.attributes.uv as THREE.BufferAttribute;
  for (let i = 0; i < uv.count; i++) uv.setY(i, 0.38 + uv.getY(i) * 0.62);
  const barGeo = new THREE.PlaneGeometry(cardW, 0.18);
  const cards = pics.map((pic, i) => {
    const g = new THREE.Group();
    g.add(new THREE.Mesh(cardGeo, frame));
    const face = new THREE.Mesh(pic.includes("desktop") ? fullGeo : topGeo, new THREE.MeshBasicMaterial({ map: imageTexture(pic), color: new THREE.Color(0.62, 0.62, 0.62) }));
    face.position.set(0, -0.1, 0.03);
    g.add(face);
    // The selected tab's bar is saffron, as in the app.
    const bar = new THREE.Mesh(barGeo, new THREE.MeshBasicMaterial({ color: i === 4 ? 0xf5b301 : 0x252d38 }));
    bar.position.set(0, cardH / 2 + 0.02, 0.03);
    g.add(bar);
    group.add(g);
    const col = i % 3, row = Math.floor(i / 3);
    return {
      g,
      grid: new THREE.Vector3((col - 1) * 1.45, (1 - row) * 2.05, 0),
      cloud: new THREE.Vector3((R() - 0.5) * 9, (R() - 0.5) * 6, -2 - R() * 6),
      spin: new THREE.Euler((R() - 0.5) * 1.6, (R() - 0.5) * 2.4, (R() - 0.5) * 1.2),
      delay: R() * 0.25,
    };
  });
  const v = new THREE.Vector3();
  return {
    group,
    update({ time, show, progress }: { time: number; show: number; progress: number }) {
      group.visible = show > 0.01;
      cards.forEach((c, i) => {
        const t = smooth(c.delay, c.delay + 0.55, progress);
        v.copy(c.cloud).lerp(c.grid, t);
        v.y += Math.sin(time * 0.8 + i) * 0.05 * (1 - t * 0.6);
        c.g.position.copy(v);
        c.g.rotation.set(c.spin.x * (1 - t), c.spin.y * (1 - t) + Math.sin(time * 0.3 + i) * 0.03, c.spin.z * (1 - t));
      });
      group.rotation.y = -0.35 + clamp(progress) * 0.25 + Math.sin(time * 0.2) * 0.04;
      group.rotation.x = 0.08;
    },
  };
}
