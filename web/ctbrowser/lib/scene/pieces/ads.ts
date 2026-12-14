// The shield in front of the phone and the ads that hit it. The ads are the demo page's own
// (web/demo/img, copied to public/scene/): ten requests, the count the app showed on that page.
// With blocking on they break on the shield, the shield ripples saffron where they hit, and the page
// behind stays clean. With blocking off they go through and land on the page.
import * as THREE from "three";
import { rng, clamp, imageTexture, MUTED, SAFFRON } from "../util";
import { createSparks } from "./sparks";

const SC = new THREE.Vector3(0, 0, -1.5), SR = 2.5; // the shield is a patch of this sphere, in front of the screen

const shieldShader = {
  vertexShader: `
    varying vec2 vUv; varying vec3 vPos; varying vec3 vN; varying vec3 vView;
    void main(){ vUv = uv; vPos = position; vec4 mv = modelViewMatrix * vec4(position, 1.0); vView = normalize(-mv.xyz); vN = normalize(normalMatrix * normal); gl_Position = projectionMatrix * mv; }`,
  fragmentShader: `
    uniform float uOn; uniform vec4 uHits[10]; uniform vec3 uLine; uniform vec3 uHot; uniform float uTime;
    varying vec2 vUv; varying vec3 vPos; varying vec3 vN; varying vec3 vView;
    float hexd(vec2 p){ p = abs(p); return max(dot(p, vec2(0.5, 0.8660254)), p.x); }
    void main(){
      vec2 p = vUv * vec2(26.0, 30.0);
      vec2 r = vec2(1.0, 1.7320508), h = r * 0.5;
      vec2 a = mod(p, r) - h, b = mod(p - h, r) - h;
      vec2 g = dot(a, a) < dot(b, b) ? a : b;
      float line = smoothstep(0.43, 0.5, hexd(g));
      float edge = smoothstep(0.0, 0.18, min(vUv.x, 1.0 - vUv.x)) * smoothstep(0.0, 0.18, min(vUv.y, 1.0 - vUv.y));
      float fres = pow(1.0 - abs(dot(normalize(vN), normalize(vView))), 2.0);
      float rip = 0.0;
      for (int i = 0; i < 10; i++) {
        vec4 hh = uHits[i];
        if (hh.w < 0.0 || hh.w > 1.0) continue;
        float d = distance(vPos, hh.xyz);
        rip += exp(-pow((d - hh.w * 0.9) * 9.0, 2.0)) * (1.0 - hh.w) * 0.7 + exp(-d * 10.0) * (1.0 - hh.w) * 1.2 * step(hh.w, 0.3);
      }
      float scan = 0.5 + 0.5 * sin(vUv.y * 40.0 - uTime * 2.0);
      vec3 col = uLine * line * (0.07 + 0.03 * scan) + uLine * fres * 0.12 + uHot * rip * (0.25 + line * 0.75);
      gl_FragColor = vec4(col * edge * uOn, 1.0);
    }`,
};

const ADS = [
  { url: "/scene/ads728x90.svg", w: 1.1, h: (1.1 * 90) / 728, colors: [0xffe14d, 0xe8002d] },
  { url: "/scene/promo-300x250-win.svg", w: 0.55, h: (0.55 * 250) / 300, colors: [0x2b0fd6, 0xff3d8b, 0x39ff6a] },
  { url: "/scene/adsbanner-loans.svg", w: 0.8, h: 0.25, colors: [0x0b0b0b, 0xffd400] },
];
export const AD_COUNT = 10;
const SHARDS = 22, SPARKS = 18;

export type AdsUpdate = { progress: number; on: boolean; show: number; time: number; camera: THREE.Camera; height: number };

export function createAds({ lite = false } = {}) {
  const N = AD_COUNT, shardsPer = lite ? 12 : SHARDS;
  const group = new THREE.Group();
  const uniforms = {
    uOn: { value: 1 }, uTime: { value: 0 },
    uHits: { value: Array.from({ length: N }, () => new THREE.Vector4(0, 0, 0, -1)) },
    uLine: { value: new THREE.Color(MUTED) }, uHot: { value: new THREE.Color(SAFFRON).multiplyScalar(1.4) },
  };
  const shield = new THREE.Mesh(
    new THREE.SphereGeometry(SR, 96, 64, Math.PI / 2 - 0.78, 1.56, Math.PI / 2 - 0.95, 1.9),
    new THREE.ShaderMaterial({ ...shieldShader, uniforms, transparent: true, depthWrite: false, blending: THREE.AdditiveBlending, side: THREE.DoubleSide }),
  );
  shield.position.copy(SC);
  group.add(shield);

  const R = rng(311);
  const shardGeo = new THREE.BufferGeometry().setFromPoints([new THREE.Vector3(-0.5, -0.35, 0), new THREE.Vector3(0.55, -0.25, 0.05), new THREE.Vector3(-0.05, 0.55, -0.05)]);
  shardGeo.computeVertexNormals();
  const shards = new THREE.InstancedMesh(shardGeo, new THREE.MeshStandardMaterial({ side: THREE.DoubleSide, roughness: 0.5, metalness: 0.1 }), N * shardsPer);
  shards.frustumCulled = false;
  group.add(shards);
  const sparks = createSparks(N * SPARKS);
  group.add(sparks.points);

  const ads = Array.from({ length: N }, (_, k) => {
    const pixel = k === 6; // the one tracker on the demo page: a 1 × 1 pixel
    const def = ADS[k % 3];
    const mesh = new THREE.Mesh(
      pixel ? new THREE.PlaneGeometry(0.07, 0.07) : new THREE.PlaneGeometry(def.w, def.h),
      pixel ? new THREE.MeshBasicMaterial({ color: 0xe7eaef }) : new THREE.MeshBasicMaterial({ map: imageTexture(def.url), side: THREE.DoubleSide, transparent: true }),
    );
    mesh.visible = false;
    group.add(mesh);
    // A point on the shield patch, and the way in: from the open, left side of the screen and the front.
    const phi = Math.PI / 2 + (R() - 0.65) * 1.1, th = Math.PI / 2 + (R() - 0.5) * 1.3;
    const n = new THREE.Vector3(-Math.cos(phi) * Math.sin(th), Math.cos(th), Math.sin(phi) * Math.sin(th));
    const hit = SC.clone().addScaledVector(n, SR);
    const from = hit.clone().addScaledVector(n, 9).add(new THREE.Vector3(-3 - R() * 4, (R() - 0.5) * 3, 0));
    const land = new THREE.Vector3((R() - 0.5) * 1.1, (R() - 0.5) * 2.4, 0.1); // where it lands on the screen when let through
    const colors = pixel ? [0xe7eaef] : def.colors;
    for (let q = 0; q < shardsPer; q++) shards.setColorAt(k * shardsPer + q, new THREE.Color(colors[q % colors.length]));
    const shardV = Array.from({ length: shardsPer }, () => ({
      v: n.clone().multiplyScalar(0.8 + R() * 1.4).add(new THREE.Vector3(R() - 0.5, R() - 0.5, R() - 0.5).multiplyScalar(2.4)),
      axis: new THREE.Vector3(R() - 0.5, R() - 0.5, R() - 0.5).normalize(),
      spin: 4 + R() * 10,
      s: (pixel ? 0.02 : 0.05) + R() * (pixel ? 0.02 : 0.09),
    }));
    const sparkV = Array.from({ length: SPARKS }, () => n.clone().multiplyScalar(1 + R() * 2).add(new THREE.Vector3(R() - 0.5, R() - 0.5, R() - 0.5).multiplyScalar(3)));
    return { mesh, n, hit, from, land, shardV, sparkV, t: 0.2 + k * 0.056, roll: (R() - 0.5) * 1.2 };
  });
  shards.instanceColor!.needsUpdate = true;

  const m = new THREE.Matrix4(), q = new THREE.Quaternion(), v = new THREE.Vector3(), sc = new THREE.Vector3(), tiny = new THREE.Vector3(1e-5, 1e-5, 1e-5);
  const camQ = new THREE.Quaternion(), parentQ = new THREE.Quaternion();

  return {
    group,
    /**
     * progress: how far the ads have come, 0..1 (a chapter's progress or a looping clock); on:
     * blocking on; show: 0..1 how much of all this is visible. Returns how many ads are blocked.
     */
    update({ progress, on, show, time, camera, height }: AdsUpdate): number {
      uniforms.uTime.value = time;
      uniforms.uOn.value = on ? show : 0;
      group.visible = show > 0.01;
      group.getWorldQuaternion(parentQ);
      camera.getWorldQuaternion(camQ);
      const face = parentQ.invert().multiply(camQ); // faces the camera in the group's space
      let blocked = 0;
      ads.forEach((ad, k) => {
        const e = (progress - (ad.t - 0.2)) / 0.2; // flight 0..1
        const a = (progress - ad.t) / 0.14;        // after the hit 0..1
        const flying = show > 0.5 && e > 0 && e < 1;
        ad.mesh.visible = flying || (!on && show > 0.5 && e >= 1);
        if (ad.mesh.visible) {
          const ee = clamp(e) * clamp(e);
          if (on || e < 1) ad.mesh.position.copy(ad.from).lerp(on ? ad.hit : ad.land, ee);
          else ad.mesh.position.copy(ad.land);
          ad.mesh.quaternion.copy(face);
          ad.mesh.rotateZ(ad.roll * (1 - ee));
          ad.mesh.rotateY(0.6 * (1 - ee));
          ad.mesh.scale.setScalar(!on && e >= 1 ? 0.9 : 1);
        }
        const burst = on && show > 0.5 && a >= 0 && a < 1;
        if (on && progress >= ad.t) blocked++;
        uniforms.uHits.value[k].set(ad.hit.x - shield.position.x, ad.hit.y - shield.position.y, ad.hit.z - shield.position.z, burst ? a : -1);
        ad.shardV.forEach((s, i) => {
          if (burst) {
            v.copy(ad.hit).addScaledVector(s.v, a * 1.1);
            v.y -= a * a * 0.6;
            q.setFromAxisAngle(s.axis, s.spin * a).premultiply(face);
            m.compose(v, q, sc.setScalar(s.s * (1 - a * 0.85)));
          } else m.compose(v.set(0, 0, 0), q.identity(), tiny);
          shards.setMatrixAt(k * shardsPer + i, m);
        });
        ad.sparkV.forEach((sv, i) => {
          const idx = k * SPARKS + i, b = a * 1.8;
          if (burst && b < 1) sparks.set(idx, ad.hit.x + sv.x * b * 0.8, ad.hit.y + sv.y * b * 0.8, ad.hit.z + sv.z * b * 0.8, 1 - b, 0.05 + (1 - b) * 0.06);
          else sparks.hide(idx);
        });
      });
      shards.instanceMatrix.needsUpdate = true;
      sparks.commit(height);
      return blocked;
    },
  };
}
