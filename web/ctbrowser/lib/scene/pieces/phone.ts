// A phone running CTBrowser. Its screen shows two real screenshots of the app (blocking off and on,
// public/shots/<lang>/) and a saffron scan line where one turns into the other.
import * as THREE from "three";
import { RoundedBoxGeometry } from "three/addons/geometries/RoundedBoxGeometry.js";
import { imageTexture } from "../util";

const W = 1.5, H = (W * 1492) / 720;

const screenShader = {
  vertexShader: `varying vec2 vUv; void main(){ vUv = uv; gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0); }`,
  fragmentShader: `
    uniform sampler2D uA; uniform sampler2D uB; uniform float uWipe; uniform vec3 uScan; uniform float uBright; uniform float uAspect;
    varying vec2 vUv;
    float box(vec2 p, vec2 b, float r){ vec2 q = abs(p) - b + r; return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - r; }
    void main(){
      vec2 p = (vUv - 0.5) * vec2(1.0, uAspect);
      if (box(p, vec2(0.5, 0.5 * uAspect), 0.07) > 0.0) discard;   // rounded screen corners
      float edge = 1.0 - uWipe;                                     // the clean page comes down from the top
      vec3 a = texture2D(uA, vUv).rgb, b = texture2D(uB, vUv).rgb;
      vec3 col = mix(a, b, step(edge, vUv.y)) * uBright;
      float on = step(0.003, uWipe) * step(uWipe, 0.997);
      float d = abs(vUv.y - edge);
      col += uScan * (exp(-d * 160.0) * 2.4 + exp(-d * 22.0) * 0.1) * on;
      gl_FragColor = vec4(col, 1.0);
      #include <colorspace_fragment>
    }`,
};

export type Phone = ReturnType<typeof createPhone>;

/** shots: /shots/en or /shots/id; off and on: the two screenshots. */
export function createPhone({ shots, off = "ads", on = "clean" }: { shots: string; off?: string; on?: string }) {
  const group = new THREE.Group();
  const body = new THREE.Mesh(
    new RoundedBoxGeometry(W + 0.13, H + 0.24, 0.17, 6, 0.2),
    new THREE.MeshPhysicalMaterial({ color: 0x1b2330, metalness: 0.8, roughness: 0.28, clearcoat: 0.8, clearcoatRoughness: 0.15 }),
  );
  group.add(body);
  const uniforms = {
    uA: { value: imageTexture(`${shots}/${off}.webp`) },
    uB: { value: imageTexture(`${shots}/${on}.webp`) },
    uWipe: { value: 0 },
    uScan: { value: new THREE.Color(0xf5b301) },
    uBright: { value: 0.62 },
    uAspect: { value: H / W },
  };
  const screen = new THREE.Mesh(new THREE.PlaneGeometry(W, H), new THREE.ShaderMaterial({ ...screenShader, uniforms }));
  screen.position.z = 0.0865;
  group.add(screen);
  return {
    group, screen, width: W, height: H,
    setWipe(w: number) { uniforms.uWipe.value = w; },
    setBright(b: number) { uniforms.uBright.value = b; },
  };
}
