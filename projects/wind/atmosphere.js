import * as THREE from 'three';
import {sphereLines} from './globe-geometry.js';

// A still sky, independent of the forecast and of the globe's rotation.
export function sky() {
  const canvas = Object.assign(document.createElement('canvas'), {width: 2304, height: 1440});
  const ctx = canvas.getContext('2d');
  const wash = ctx.createRadialGradient(1220, 630, 0, 1220, 630, 1220);
  wash.addColorStop(0, '#0b233c');
  wash.addColorStop(.68, '#060f1c');
  wash.addColorStop(1, '#040912');
  ctx.fillStyle = wash;
  ctx.fillRect(0, 0, canvas.width, canvas.height);
  for (let i = 0; i < 2400; i++) {
    const size = Math.random() ** 5;
    ctx.fillStyle = `rgba(174,211,255,${.12 + size * Math.random() * .6})`;
    ctx.beginPath();
    ctx.arc(Math.random() * canvas.width, Math.random() * canvas.height, .58 + size * .95, 0, Math.PI * 2);
    ctx.fill();
  }
  return new THREE.CanvasTexture(canvas);
}

const surfaceShader = /* glsl */ `
  uniform sampler2D uMap, uWind, uPalette;
  uniform vec4 uGrid;
  uniform vec2 uGridSize;
  uniform float uMaxSpeed, uOpacity;
  varying vec2 vUv;
  varying vec3 vNormal, vView;
  void main() {
    float facing = clamp(dot(normalize(vNormal), normalize(vView)), 0., 1.);
    float light = clamp(.52 - .32 * vNormal.x + .43 * vNormal.y, 0., 1.);
    float relief = texture2D(uMap, vUv).r;
    float land = smoothstep(.1, .5, relief);
    vec3 color = mix(vec3(.017, .066, .122),
                     vec3(.11, .195, .263) * clamp(1. + 4.2 * (relief - .805), .32, 2.4), land);
    color *= .68 + light * .64;

    // Underpaint the ribbons with the same field and scale. This keeps broad
    // flows legible between individual streaks, even at low particle counts.
    vec2 ll = (vUv - .5) * vec2(360., 180.);
    if (uOpacity > 0.) {
      vec2 wind = texture2D(uWind, ((ll - uGrid.xy) / uGrid.zw + .5) / uGridSize).rg;
      float speed = clamp(length(wind) / uMaxSpeed, 0., 1.);
      vec3 tint = texture2D(uPalette, vec2(speed, .5)).rgb;
      color += tint * (.04 + .17 * smoothstep(.02, .7, speed)) * uOpacity;
    }

    // Fifteen-degree graticule. Keep the line weight constant on zoom.
    vec2 grid = ll / 15.;
    vec2 d = abs(fract(grid + .5) - .5) / max(fwidth(grid), vec2(.00001));
    float line = 1. - smoothstep(0., 1.05, min(d.x, d.y));
    color += vec3(.043, .065, .085) * line * smoothstep(.07, .35, facing);

    color *= mix(.44, 1., smoothstep(0., .7, facing));
    vec3 air = mix(vec3(.13, .44, .83), vec3(.47, .9, 1.), light);
    color += air * (.25 + .75 * light) * (.34 * pow(1. - facing, 3.) + .7 * pow(1. - facing, 14.));
    gl_FragColor = vec4(color, 1.);
  }
`;

export function addEarth(scene, renderer, coarse, field, invalidate) {
  const width = coarse ? 2048 : 4096;
  const map = Object.assign(document.createElement('canvas'), {width, height: width / 2});
  const paint = map.getContext('2d', {alpha: false});
  const texture = new THREE.CanvasTexture(map);
  texture.anisotropy = Math.min(8, renderer.capabilities.getMaxAnisotropy());
  const {uWind, uGrid, uGridSize, uMaxSpeed, uPalette, uOpacity} = field;
  scene.add(new THREE.Mesh(new THREE.SphereGeometry(1, 192, 128), new THREE.ShaderMaterial({
    uniforms: {uMap: {value: texture}, uWind, uGrid, uGridSize, uMaxSpeed, uPalette, uOpacity},
    vertexShader: /* glsl */ `
      varying vec2 vUv;
      varying vec3 vNormal, vView;
      void main() {
        vUv = uv;
        vNormal = normalMatrix * normal;
        vec4 p = modelViewMatrix * vec4(position, 1.);
        vView = -p.xyz;
        gl_Position = projectionMatrix * p;
      }`,
    fragmentShader: surfaceShader,
  })));

  // Continue the lit limb outside the disc, by the distance each ray misses Earth.
  const rim = new THREE.Mesh(new THREE.SphereGeometry(1.32, 96, 64), new THREE.ShaderMaterial({
    side: THREE.BackSide, transparent: true, depthWrite: false, blending: THREE.AdditiveBlending,
    vertexShader: /* glsl */ `
      varying vec3 vView;
      void main() {
        vec4 p = modelViewMatrix * vec4(position, 1.);
        vView = p.xyz;
        gl_Position = projectionMatrix * p;
      }`,
    fragmentShader: /* glsl */ `
      varying vec3 vView;
      void main() {
        vec3 eye = normalize(vView);
        float h = max(0., length(eye.xy) * length(cameraPosition) - 1.);
        float light = clamp(.52 + dot(normalize(eye.xy), vec2(-.32, .43)), 0., 1.);
        float glow = .54 * exp(-h * 124.) + .23 * exp(-h * 24.) + .085 * exp(-h * 9.);
        gl_FragColor = vec4(vec3(.21, .63, 1.) * glow * (.28 + .72 * light), 1.);
      }`,
  }));
  rim.renderOrder = 1;
  scene.add(rim);

  const {d3, topojson} = window;

  // Coasts and borders draw over the trails, so land stays legible under fast wind.
  function lines(mesh, color, opacity) {
    const outline = new THREE.LineSegments(sphereLines(mesh.coordinates, 1.001),
      new THREE.LineBasicMaterial({color, transparent: true, opacity, depthWrite: false}));
    outline.renderOrder = 3.5;
    scene.add(outline);
    invalidate();
  }
  function drawBorders(data) {
    lines(topojson.mesh(data, data.objects.countries, (a, b) => a !== b), 0xa9c2d4, .34);
  }

  function drawLand(data) {
    paint.fillStyle = '#cdcdcd';
    paint.beginPath();
    d3.geoPath(d3.geoEquirectangular().translate([width / 2, width / 4]).scale(width / (2 * Math.PI)), paint)(
      topojson.feature(data, data.objects.land));
    paint.fill();
    paint.clip();
    texture.needsUpdate = true;
    lines(topojson.mesh(data, data.objects.land), 0xc4e6f5, .62);
    const relief = new Image();
    relief.onload = () => {
      paint.drawImage(relief, 0, 0, width, width / 2);
      texture.needsUpdate = true;
      invalidate();
    };
    relief.src = new URL('data/relief.webp', import.meta.url);
  }

  // Cache successful layers and in-flight requests. If geography was offline,
  // Retry can restore it without adding a second set of borders to the scene.
  const layers = new Map();
  function load(name, draw) {
    if (!layers.has(name)) {
      layers.set(name, d3.json(new URL(`data/${name}-110m.json`, import.meta.url)).then(data => {
        draw(data);
        return data;
      }).catch(() => {
        layers.delete(name);
        return null;
      }));
    }
    return layers.get(name);
  }
  return () => {
    load('land', drawLand);
    return load('countries', drawBorders);
  };
}
