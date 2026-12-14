// Points of light with their own size and fade, for blocks and cuts. Positions are set every frame
// from progress, so a burst plays backwards when the page scrolls back.
import * as THREE from "three";

export function createSparks(count: number, color: THREE.ColorRepresentation = 0xf5b301, boost = 2.2) {
  const pos = new Float32Array(count * 3), alpha = new Float32Array(count), size = new Float32Array(count);
  const geo = new THREE.BufferGeometry();
  geo.setAttribute("position", new THREE.BufferAttribute(pos, 3));
  geo.setAttribute("aAlpha", new THREE.BufferAttribute(alpha, 1));
  geo.setAttribute("aSize", new THREE.BufferAttribute(size, 1));
  const mat = new THREE.ShaderMaterial({
    uniforms: { uColor: { value: new THREE.Color(color).multiplyScalar(boost) }, uScale: { value: 300 } },
    vertexShader: `
      attribute float aAlpha; attribute float aSize; varying float vA;
      uniform float uScale;
      void main(){ vA = aAlpha; vec4 mv = modelViewMatrix * vec4(position, 1.0); gl_PointSize = aSize * uScale / -mv.z; gl_Position = projectionMatrix * mv; }`,
    fragmentShader: `
      uniform vec3 uColor; varying float vA;
      void main(){ float d = length(gl_PointCoord - 0.5); float a = smoothstep(0.5, 0.0, d); a *= a; if (vA * a < 0.003) discard; gl_FragColor = vec4(uColor * a * vA, a * vA); }`,
    transparent: true, depthWrite: false, blending: THREE.AdditiveBlending,
  });
  const points = new THREE.Points(geo, mat);
  points.frustumCulled = false;
  return {
    points,
    set(i: number, x: number, y: number, z: number, a: number, s: number) { pos[i * 3] = x; pos[i * 3 + 1] = y; pos[i * 3 + 2] = z; alpha[i] = a; size[i] = s; },
    hide(i: number) { alpha[i] = 0; },
    /** height: the canvas height in device pixels, about 1 / (2 tan(fov / 2)) per unit at distance 1. */
    commit(height: number) {
      mat.uniforms.uScale.value = height * 1.6;
      geo.attributes.position.needsUpdate = true;
      geo.attributes.aAlpha.needsUpdate = true;
      geo.attributes.aSize.needsUpdate = true;
    },
  };
}
