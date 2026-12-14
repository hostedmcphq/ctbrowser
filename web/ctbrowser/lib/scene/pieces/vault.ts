// "Private by default": the phone under a glass dome, with history, bookmarks and settings circling
// inside it. Requests from outside slide off the dome.
import * as THREE from "three";
import { RoundedBoxGeometry } from "three/addons/geometries/RoundedBoxGeometry.js";
import { canvasTexture, lerp, rng, MUTED } from "../util";
import { createPhone } from "./phone";

const domeShader = {
  vertexShader: `varying vec3 vN; varying vec3 vView; void main(){ vec4 mv = modelViewMatrix * vec4(position, 1.0); vView = normalize(-mv.xyz); vN = normalize(normalMatrix * normal); gl_Position = projectionMatrix * mv; }`,
  fragmentShader: `uniform vec3 uColor; uniform float uShow; varying vec3 vN; varying vec3 vView;
    void main(){ float f = pow(1.0 - abs(dot(normalize(vN), normalize(vView))), 3.0); gl_FragColor = vec4(uColor * (0.01 + f * 0.2) * uShow, 1.0); }`,
};

type Icon = "history" | "bookmark" | "settings";

/** The app's own three icons, drawn as strokes on a field tile. */
function icon(kind: Icon) {
  return canvasTexture(`icon:${kind}`, 256, 256, (g) => {
    g.fillStyle = "#1a212c"; g.fillRect(0, 0, 256, 256);
    g.strokeStyle = "#e7eaef"; g.lineWidth = 14; g.lineCap = "round"; g.lineJoin = "round";
    if (kind === "history") {
      g.beginPath(); g.arc(128, 128, 64, 0, Math.PI * 2); g.stroke();
      g.beginPath(); g.moveTo(128, 88); g.lineTo(128, 132); g.lineTo(158, 150); g.stroke();
    }
    if (kind === "bookmark") {
      g.beginPath(); g.moveTo(88, 60); g.lineTo(168, 60); g.lineTo(168, 196); g.lineTo(128, 164); g.lineTo(88, 196); g.closePath(); g.stroke();
    }
    if (kind === "settings") {
      g.beginPath(); g.arc(128, 128, 30, 0, Math.PI * 2); g.stroke();
      for (let i = 0; i < 8; i++) {
        const a = (i * Math.PI) / 4;
        g.beginPath(); g.moveTo(128 + Math.cos(a) * 52, 128 + Math.sin(a) * 52); g.lineTo(128 + Math.cos(a) * 74, 128 + Math.sin(a) * 74); g.stroke();
      }
    }
  });
}

export function createVault({ lite = false, shots }: { lite?: boolean; shots: string }) {
  const group = new THREE.Group();
  const phone = createPhone({ shots });
  phone.setWipe(1);
  phone.group.scale.setScalar(0.62);
  group.add(phone.group);
  const uniforms = { uColor: { value: new THREE.Color(0xe7eaef) }, uShow: { value: 1 } };
  const dome = new THREE.Mesh(new THREE.SphereGeometry(2.3, 64, 48), new THREE.ShaderMaterial({ ...domeShader, uniforms, transparent: true, depthWrite: false, blending: THREE.AdditiveBlending }));
  group.add(dome);
  const side = () => new THREE.MeshStandardMaterial({ color: 0x1a212c, metalness: 0.5, roughness: 0.4 });
  const tiles = (["history", "bookmark", "settings"] as const).map((k, i) => {
    const t = new THREE.Mesh(new RoundedBoxGeometry(0.46, 0.46, 0.06, 4, 0.08), [side(), side(), side(), side(), new THREE.MeshBasicMaterial({ map: icon(k) }), side()]);
    group.add(t);
    return { t, phase: (i / 3) * Math.PI * 2 };
  });
  // Requests from outside: they come in, meet the dome and slide off along it.
  const R = rng(5), n = lite ? 16 : 32;
  const streaks = new THREE.InstancedMesh(new THREE.BoxGeometry(0.018, 0.018, 0.35), new THREE.MeshBasicMaterial({ color: MUTED, transparent: true, opacity: 0.7 }), n);
  streaks.frustumCulled = false;
  group.add(streaks);
  const lanes = Array.from({ length: n }, () => {
    const dir = new THREE.Vector3(R() - 0.5, R() - 0.5, R() * 0.6 + 0.2).normalize();
    const tang = new THREE.Vector3(R() - 0.5, R() - 0.5, R() - 0.5).normalize().projectOnPlane(dir).normalize();
    return { dir, axis: tang.cross(dir).normalize(), off: R(), speed: 0.12 + R() * 0.1 };
  });
  const m = new THREE.Matrix4(), v = new THREE.Vector3(), q = new THREE.Quaternion(), s = new THREE.Vector3(), Z = new THREE.Vector3(0, 0, 1), d = new THREE.Vector3(), prev = new THREE.Vector3();
  const pos = (l: (typeof lanes)[number], u: number, out: THREE.Vector3) => {
    if (u < 0.5) return out.copy(l.dir).multiplyScalar(lerp(5.2, 2.36, u / 0.5));
    const t = (u - 0.5) / 0.5; // along the dome, away from where it met it
    return out.copy(l.dir).applyAxisAngle(l.axis, t * 1.4).multiplyScalar(2.36 + t * 1.5);
  };
  return {
    group,
    update({ time, show }: { time: number; show: number }) {
      group.visible = show > 0.01;
      uniforms.uShow.value = show;
      tiles.forEach(({ t, phase }, i) => {
        const a = time * 0.35 + phase;
        t.position.set(Math.cos(a) * 1.45, Math.sin(time * 0.5 + i) * 0.35 + 0.2, Math.sin(a) * 1.45);
        t.lookAt(t.position.x * 3, t.position.y, t.position.z * 3);
      });
      phone.group.rotation.y = Math.sin(time * 0.3) * 0.25;
      lanes.forEach((l, i) => {
        const u = (time * l.speed + l.off) % 1;
        pos(l, u, v);
        pos(l, Math.min(0.999, u + 0.01), prev);
        d.subVectors(prev, v).normalize();
        q.setFromUnitVectors(Z, d);
        const k = Math.sin(u * Math.PI) * show + 1e-4;
        m.compose(v, q, s.set(k, k, k));
        streaks.setMatrixAt(i, m);
      });
      streaks.instanceMatrix.needsUpdate = true;
    },
  };
}
