import * as THREE from 'three';
import {geoToVector} from './globe-geometry.js';
import {traceWind} from './streamline.js';

// The line and running lights are one screen-width ribbon. Project its tangent
// before offsetting the two sides so it stays crisp from orbit to close-up.
export class WindPath extends THREE.Mesh {
  constructor() {
    super(new THREE.BufferGeometry(), new THREE.ShaderMaterial({
      transparent: true, depthWrite: false, side: THREE.DoubleSide, forceSinglePass: true,
      uniforms: {viewport: {value: new THREE.Vector2()}, time: {value: 0}, lengthInSteps: {value: 0}},
      vertexShader: /* glsl */ `
        uniform vec2 viewport;
        attribute vec3 tangent;
        varying float edge, stepIndex, facing;
        void main() {
          vec4 p = projectionMatrix * modelViewMatrix * vec4(position, 1.);
          vec4 t = projectionMatrix * modelViewMatrix * vec4(tangent, 0.);
          vec2 dir = normalize((t.xy * p.w - p.xy * t.w) * viewport);
          edge = uv.y;
          stepIndex = uv.x;
          facing = dot(normalize(position), normalize(cameraPosition - position));
          p.xy += vec2(-dir.y, dir.x) * edge * 2. / viewport * p.w;
          gl_Position = p;
        }`,
      fragmentShader: /* glsl */ `
        uniform float time, lengthInSteps;
        varying float edge, stepIndex, facing;
        void main() {
          float fade = smoothstep(0., .18, facing) * smoothstep(0., min(32., lengthInSteps * .24),
                        min(stepIndex, lengthInSteps - stepIndex));
          float phase = fract(stepIndex / 48. - time * .8);
          float bead = exp(-pow(abs(phase - .5) * 13., 2.));
          float core = 1. - smoothstep(.55, 1.65, abs(edge) - 1.65 * bead);
          float halo = exp(-.065 * edge * edge);
          gl_FragColor = vec4(mix(vec3(.015, .06, .14), vec3(1.), core),
                              fade * max(.72 * halo, core));
        }`,
    }));
    this.renderOrder = 4;
    this.frustumCulled = false;
    this.visible = false;
  }

  setPoint(grid, point) {
    const path = grid && point ? traceWind(grid, point) : [];
    this.downstream = path.slice(path.indexOf(point));
    this.visible = path.length > 1;
    if (!this.visible) return;
    const positions = [], tangents = [], uv = [], index = [];
    const vertices = path.map(p => geoToVector(...p, 1.004));
    const end = vertices.length - 1;
    vertices.forEach((v, i) => {
      const t = new THREE.Vector3().subVectors(vertices[Math.min(i + 1, end)], vertices[Math.max(i - 1, 0)]);
      positions.push(...v, ...v);
      tangents.push(...t, ...t);
      uv.push(i, -8, i, 8);
      const n = i * 2;
      if (i < end) index.push(n, n + 1, n + 2, n + 2, n + 1, n + 3);
    });
    this.geometry.dispose();
    this.geometry = new THREE.BufferGeometry();
    this.geometry.setIndex(index);
    this.geometry.setAttribute('position', new THREE.Float32BufferAttribute(positions, 3));
    this.geometry.setAttribute('tangent', new THREE.Float32BufferAttribute(tangents, 3));
    this.geometry.setAttribute('uv', new THREE.Float32BufferAttribute(uv, 2));
    this.material.uniforms.lengthInSteps.value = end;
  }
}
