// The renderer every page shares: a studio environment for reflections, bloom for the lights that
// matter (the keyhole, a block, a cut), a quiet vignette and grain, and a camera that can put its
// subject left or right of the text without moving the subject.
import * as THREE from "three";
import { EffectComposer } from "three/addons/postprocessing/EffectComposer.js";
import { RenderPass } from "three/addons/postprocessing/RenderPass.js";
import { UnrealBloomPass } from "three/addons/postprocessing/UnrealBloomPass.js";
import { ShaderPass } from "three/addons/postprocessing/ShaderPass.js";
import { OutputPass } from "three/addons/postprocessing/OutputPass.js";
import { PAPER, type V3 } from "./util";
import type { Tier } from "./tier";

/** A dark studio with long softboxes and one saffron kicker: the reflections of a product shot. */
function studio(renderer: THREE.WebGLRenderer) {
  const env = new THREE.Scene();
  env.background = new THREE.Color(0x04070b);
  const box = (w: number, h: number, color: number, k: number, pos: V3, rot: V3) => {
    const m = new THREE.Mesh(new THREE.PlaneGeometry(w, h), new THREE.MeshBasicMaterial({ color: new THREE.Color(color).multiplyScalar(k), side: THREE.DoubleSide }));
    m.position.set(...pos); m.rotation.set(...rot); env.add(m);
  };
  box(9, 1.1, 0xffffff, 4, [0, 5, 1], [Math.PI / 2, 0, 0]);
  box(1.0, 7, 0xdfe6ef, 2.6, [-6, 0.5, 1.5], [0, Math.PI / 2, 0]);
  box(0.8, 6, 0xf5b301, 2.2, [6, -0.5, 2], [0, -Math.PI / 2, 0]);
  box(14, 9, 0x16253d, 0.7, [0, 0, -9], [0, 0, 0]);
  box(14, 2, 0x0e141d, 1, [0, -5, 0], [-Math.PI / 2, 0, 0]);
  const pm = new THREE.PMREMGenerator(renderer);
  const tex = pm.fromScene(env, 0.02).texture;
  pm.dispose();
  return tex;
}

const FinishShader = {
  uniforms: { tDiffuse: { value: null }, uTime: { value: 0 }, uDim: { value: 0 }, uPaper: { value: new THREE.Color(PAPER) } },
  vertexShader: `varying vec2 vUv; void main(){ vUv = uv; gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0); }`,
  fragmentShader: `
    uniform sampler2D tDiffuse; uniform float uTime; uniform float uDim; uniform vec3 uPaper; varying vec2 vUv;
    float hash(vec2 p){ return fract(sin(dot(p, vec2(12.9898, 78.233))) * 43758.5453); }
    void main(){
      vec4 c = texture2D(tDiffuse, vUv);
      vec2 d = (vUv - 0.5) * vec2(1.15, 1.0);
      c.rgb *= mix(0.62, 1.0, smoothstep(0.82, 0.18, length(d)));   // vignette: the eye goes to the middle
      c.rgb = mix(c.rgb, uPaper, uDim);                              // text blocks push the scene back
      c.rgb += (hash(vUv * 1200.0 + fract(uTime)) - 0.5) * 0.006;    // grain: hides banding in the bloom
      gl_FragColor = c;
    }`,
};

export type World = ReturnType<typeof createWorld>;

export function createWorld(canvas: HTMLCanvasElement, { tier }: { tier: Tier }) {
  const lite = tier === "lite";
  const renderer = new THREE.WebGLRenderer({ canvas, antialias: false, powerPreference: "high-performance" });
  let maxDpr = lite ? 1.25 : 1.75;
  const dpr = () => Math.min(devicePixelRatio, maxDpr);
  renderer.setPixelRatio(dpr());
  renderer.toneMapping = THREE.NeutralToneMapping;
  renderer.toneMappingExposure = 1.05;

  const scene = new THREE.Scene();
  scene.background = new THREE.Color(PAPER);
  scene.fog = new THREE.Fog(PAPER, 14, 46);
  scene.environment = studio(renderer);
  scene.environmentIntensity = 1.25;
  scene.add(new THREE.HemisphereLight(0xe7eaef, PAPER, 0.25));
  const rim = new THREE.DirectionalLight(0xe7eaef, 1.6);
  rim.position.set(-4, 6, -4);
  scene.add(rim);

  const camera = new THREE.PerspectiveCamera(34, 1, 0.05, 160);
  const composer = new EffectComposer(renderer);
  composer.addPass(new RenderPass(scene, camera));
  const bloom = new UnrealBloomPass(new THREE.Vector2(256, 256), 0.5, 0.35, 0.85);
  composer.addPass(bloom);
  const finish = new ShaderPass(FinishShader);
  composer.addPass(finish);
  composer.addPass(new OutputPass());

  let w = 1, h = 1;
  const view = { shiftX: 0, shiftY: 0 };

  const world = {
    renderer, scene, camera, tier, lite,
    portrait: false,
    /** The canvas height in device pixels: point sprites size themselves from it. */
    get height() { return h * dpr(); },
    resize() {
      w = canvas.clientWidth || innerWidth;
      h = canvas.clientHeight || innerHeight;
      world.portrait = w / h < 0.85;
      renderer.setPixelRatio(dpr());
      renderer.setSize(w, h, false);
      composer.setPixelRatio(dpr());
      composer.setSize(w, h);
      bloom.resolution.set(w * (lite ? 0.35 : 0.5), h * (lite ? 0.35 : 0.5));
      camera.aspect = w / h;
      camera.fov = world.portrait ? 48 : 34;
      applyShift();
    },
    /**
     * Places the camera. sx moves the picture, not the camera: +1 puts the subject right of
     * centre. On a phone the subject goes to the top of the screen and the camera steps back.
     */
    look(pos: V3, tgt: V3, sx = 0) {
      if (world.portrait) {
        const k = 1.32;
        camera.position.set(tgt[0] + (pos[0] - tgt[0]) * k, tgt[1] + (pos[1] - tgt[1]) * k, tgt[2] + (pos[2] - tgt[2]) * k);
        shift(0, 0.2);
      } else {
        camera.position.set(pos[0], pos[1], pos[2]);
        shift(sx * 0.22, 0);
      }
      camera.lookAt(tgt[0], tgt[1], tgt[2]);
    },
    /** dim 0..1 pushes the scene back toward the paper colour, behind text. */
    render(time: number, dim = 0) {
      finish.uniforms.uTime.value = time;
      finish.uniforms.uDim.value = dim;
      composer.render();
    },
    /** Frames came slowly: fewer pixels. */
    lowerQuality() { maxDpr = 1; world.resize(); },
    dispose() {
      removeEventListener("resize", onResize);
      composer.dispose();
      renderer.dispose();
    },
  };

  function shift(x: number, y: number) {
    if (Math.abs(view.shiftX - x) < 1e-4 && Math.abs(view.shiftY - y) < 1e-4) return;
    view.shiftX = x; view.shiftY = y;
    applyShift();
  }
  function applyShift() {
    if (view.shiftX || view.shiftY) camera.setViewOffset(w, h, -view.shiftX * w, view.shiftY * h, w, h);
    else camera.clearViewOffset();
    camera.updateProjectionMatrix();
  }
  const onResize = () => world.resize();
  addEventListener("resize", onResize);
  world.resize();
  return world;
}
