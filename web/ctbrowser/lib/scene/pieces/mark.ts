// The CTBrowser mark in 3D: a navy C with a mirror clearcoat, and a saffron keyhole that gives light.
import * as THREE from "three";
import { C_D, KEY_D, SAFFRON, shapes, place, glowTexture, lightSprite } from "../util";

let geo: { c: THREE.ExtrudeGeometry; keys: THREE.ExtrudeGeometry[] } | null = null;
function geometry() {
  if (geo) return geo;
  const depthC = 9, depthK = 6;
  geo = {
    c: place(new THREE.ExtrudeGeometry(shapes(C_D), { depth: depthC, bevelEnabled: true, bevelThickness: 1.8, bevelSize: 1.2, bevelSegments: 8, curveSegments: 120 }), depthC),
    keys: KEY_D.map((d) => place(new THREE.ExtrudeGeometry(shapes(d), { depth: depthK, bevelEnabled: true, bevelThickness: 0.8, bevelSize: 0.5, bevelSegments: 4, curveSegments: 64 }), depthK)),
  };
  return geo;
}

export const markMaterial = () => new THREE.MeshPhysicalMaterial({ color: 0x1a2c4a, metalness: 0.9, roughness: 0.22, clearcoat: 1, clearcoatRoughness: 0.05 });

export type Mark = ReturnType<typeof createMark>;

export function createMark({ light = true } = {}) {
  const g = geometry();
  const group = new THREE.Group();
  const body = new THREE.Group();
  group.add(body);
  body.add(new THREE.Mesh(g.c, markMaterial()));
  const kMat = new THREE.MeshStandardMaterial({ color: SAFFRON, emissive: SAFFRON, emissiveIntensity: 1.5, roughness: 0.4, metalness: 0.05 });
  for (const k of g.keys) body.add(new THREE.Mesh(k, kMat));
  // The light comes out of the C: a halo behind the keyhole, and a lamp that lights the C's inner wall.
  const halo = lightSprite(glowTexture(), 0xffffff, 3.4);
  halo.position.set(0, 0.07, -0.14);
  body.add(halo);
  const lamp = light ? new THREE.PointLight(SAFFRON, 7, 5, 1.6) : null;
  if (lamp) { lamp.position.set(0, 0.07, 0.05); body.add(lamp); }

  return {
    group, body,
    /** glow 0..1+: how lit the keyhole is. */
    set(glow: number, time = 0) {
      kMat.emissiveIntensity = 0.08 + glow * 0.62;
      halo.material.opacity = Math.min(1, glow * 0.22);
      halo.scale.setScalar(1.7 + glow * 0.45 + Math.sin(time * 1.3) * 0.04 * glow);
      if (lamp) lamp.intensity = glow * 2.4;
    },
  };
}
