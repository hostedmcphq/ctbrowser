// Behind the keyhole: a corridor of C rings lit by saffron strips, lookups travelling through it
// sealed (secure DNS), and light at the far end.
import * as THREE from "three";
import { C_D, shapes, place, rng, glowTexture, lightSprite, SAFFRON } from "../util";
import { markMaterial } from "./mark";

export function createTunnel({ length = 56, gap = 2.0, lite = false } = {}) {
  const group = new THREE.Group();
  const ringGeo = place(new THREE.ExtrudeGeometry(shapes(C_D), { depth: 2.2, bevelEnabled: true, bevelThickness: 0.5, bevelSize: 0.35, bevelSegments: 3, curveSegments: 72 }), 2.2);
  const mat = markMaterial();
  const n = Math.floor(length / gap);
  const rings: THREE.Mesh[] = [];
  for (let i = 0; i < n; i++) {
    const r = new THREE.Mesh(ringGeo, mat);
    r.position.z = -i * gap;
    r.scale.setScalar(2.4);
    r.rotation.z = i * 0.21;
    group.add(r);
    rings.push(r);
  }
  // Light strips on every fourth ring: the corridor's own lighting, in brand saffron.
  const stripMat = new THREE.MeshBasicMaterial({ color: new THREE.Color(SAFFRON).multiplyScalar(1.6) });
  for (let i = 2; i < n; i += 4) {
    const t = new THREE.Mesh(new THREE.TorusGeometry(1.75, 0.012, 6, 120, Math.PI * 1.45), stripMat);
    t.position.z = -i * gap - 0.05;
    t.rotation.z = i * 0.21 + 0.95;
    group.add(t);
  }
  const end = lightSprite(glowTexture(), 0xffffff, 9);
  end.position.set(0, 0.1, -n * gap - 2);
  group.add(end);

  // Sealed lookups: short bright streaks running down the corridor.
  const R = rng(77), m = lite ? 24 : 48;
  const packets = new THREE.InstancedMesh(new THREE.BoxGeometry(0.02, 0.02, 0.5), new THREE.MeshBasicMaterial({ color: 0xe7eaef }), m);
  packets.frustumCulled = false;
  group.add(packets);
  const lanes = Array.from({ length: m }, () => ({ a: R() * Math.PI * 2, r: 0.75 + R() * 0.65, speed: 0.06 + R() * 0.08, off: R() }));
  const mx = new THREE.Matrix4(), v = new THREE.Vector3(), q = new THREE.Quaternion(), s = new THREE.Vector3(1, 1, 1);

  return {
    group, length: n * gap,
    update({ time, show, twist = 0 }: { time: number; show: number; twist?: number }) {
      group.visible = show > 0.01;
      end.material.opacity = show;
      rings.forEach((r, i) => { r.rotation.z = i * 0.21 + twist + Math.sin(time * 0.2 + i * 0.3) * 0.04; });
      lanes.forEach((l, i) => {
        const u = (time * l.speed + l.off) % 1;
        v.set(Math.cos(l.a + u * 2) * l.r, Math.sin(l.a + u * 2) * l.r, -u * n * gap);
        mx.compose(v, q, s.setScalar(Math.sin(u * Math.PI) * show + 1e-4));
        packets.setMatrixAt(i, mx);
      });
      packets.instanceMatrix.needsUpdate = true;
    },
  };
}
