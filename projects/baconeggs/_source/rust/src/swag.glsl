// What the raccoons bring. uPart is the stuff it's made of, as numbered in
// swag.rs. vL is the thing itself before it's carried anywhere.
uniform float uPart, uDusk;
uniform vec2 uToast; // how done the marshmallow is
uniform sampler2D uPaint;
in vec3 vW, vN, vL;
in vec2 vUv;

float under(float e, float v) { return 1. - cut(e, v); }

void main() {
  if (uDusk >= 1.) discard;
  vec3 n = normalize(vN), v = normalize(uCam - vW);
  if (!gl_FrontFacing) n = -n;
  vec3 L = uFirePos + vec3(0., 0.5, 0.) - vW;
  float d = length(L);
  L /= d;
  float stroke = texture(uPaint, vL.xy*vec2(1.7, 1.3) + 0.3*vL.z).r - 0.5;
  float fine = texture(uPaint, vL.xy*vec2(4.1, 3.3) + 0.37 + 0.6*vL.z).r - 0.5;
  float j = stroke*0.10 + fine*0.07;
  vec3 base = rgb(0x6b4630);
  float ink = 0., own = 0., gloss = 0.3;

  if (uPart < 0.5) {                                               // bark, and bare wood where it's peeled
    base = mix(rgb(0x5a3a2a), rgb(0x84593c), cut(0.02, stroke + 0.4*fine));
    base = mix(base, rgb(0xd9b07c), cut(0.22, stroke + 0.3*sin(vL.y*9.)));
  } else if (uPart < 1.5) {                                        // a cone: pale lips on dark scales
    float lip = length(vUv*2. - 1.);
    base = mix(rgb(0x6e4226), rgb(0x97603a), cut(0.0, stroke));
    base = mix(base, rgb(0xd29c62), cut(0.50, vUv.x + j)*cut(0.52, lip + j));
    base = mix(base, rgb(0x3c2018), under(0.30, vUv.x + j));
  } else if (uPart < 2.5) {                                        // a strawberry, seeds and all
    base = mix(rgb(0xd81f2c), rgb(0xf4453a), cut(0.06, stroke + 0.3*n.y));
    base = mix(base, rgb(0xffb98a), cut(0.86, vUv.y + j));
    vec2 g = vec2(vUv.x*13., vUv.y*8.5);
    g.x += 0.5*mod(floor(g.y), 2.);
    vec2 f = fract(g) - 0.5;
    float seed = length(f*vec2(1.0, 0.62)), px = length(fwidth(g));
    float here = step(0.10, vUv.y)*step(vUv.y, 0.84)*(1. - smoothstep(0.5, 1.1, px));
    base = mix(base, rgb(0xffe08a), (1. - smoothstep(0.13, 0.13 + px, seed))*here);
    ink = (1. - smoothstep(0.05, 0.05 + px, abs(seed - 0.20)))*here*0.35*step(0., f.y);
    gloss = 1.;
  } else if (uPart < 3.5) {
    base = mix(rgb(0x3f7a2c), rgb(0x6fae3e), cut(0.03, stroke + 0.3*n.y));
  } else if (uPart < 4.5) {                                        // petals, a little lilac in the cup
    base = mix(rgb(0xfff8ee), rgb(0xd9c8ea), under(0.34, vUv.x + 1.5*j));
    own = 0.10;
  } else if (uPart < 5.5) {
    float dot_ = length(fract(vL.xz*88.) - 0.5);
    base = mix(rgb(0xf6ac1e), rgb(0xd97912), cut(0.36, dot_));
  } else if (uPart < 6.5) {                                        // tin, with a sky in it
    float glint = dot(reflect(-v, n), vec3(0.2, 0.75, 0.6));
    base = mix(rgb(0x6c7286), rgb(0xaab1c4), cut(0.05 + j, glint));
    base = mix(base, rgb(0xf7f6ff), cut(0.62 + j, glint));
    gloss = 1.6;
  } else if (uPart < 7.5) {                                        // a red cap and white warts
    if (vUv.y < 0.30) {
      base = mix(rgb(0xf3e4cc), rgb(0xc9a98e), under(0.16, abs(fract(vUv.x*34.) - 0.5)));
    } else {
      base = mix(rgb(0xc81e26), rgb(0xea3f2e), cut(0.05, stroke));
      vec2 q = vL.xz;
      float wart = 1.;
      for (int i = 0; i < 9; i++) {
        float a = float(i)*2.399963, r = 0.040*sqrt(float(i)*2.1);
        wart = min(wart, length(q - r*vec2(cos(a), sin(a))) - (0.026 - 0.0012*float(i)));
      }
      base = mix(base, rgb(0xfff6e6), under(0., wart + 0.06*j));
      gloss = 1.;
    }
  } else if (uPart < 8.5) {
    base = mix(rgb(0xf6e9d2), rgb(0xdcc4a6), cut(0.05, stroke));
  } else if (uPart < 9.5) {                                        // an acorn's cap, tiled
    float up = vUv.y;
    vec2 g = vec2(vUv.x*20., up*10.);
    g.x += 0.5*mod(floor(g.y), 2.);
    vec2 f = fract(g) - vec2(0.5, 0.);
    float tile = length(f*vec2(1., 0.8)), px = length(fwidth(g));
    base = mix(rgb(0x8a5a34), rgb(0xb98350), cut(0.02, stroke));
    if (up > 0.25 && up < 1.5) ink = (1. - smoothstep(0.06, 0.06 + px, abs(tile - 0.56)))*0.55*(1. - smoothstep(0.5, 1.2, px));
    if (vUv.x > 2.) base = rgb(0x6a4228);
  } else if (uPart < 10.5) {                                       // marshmallow: white, gold, and too late
    float side = smoothstep(-0.5, 0.9, dot(n, L)) + 1.3*j;
    float gold = clamp(uToast.x, 0., 1.), char_ = clamp(uToast.x - 1., 0., 1.);
    base = mix(rgb(0xfff4ec), rgb(0xffdcd6), cut(0.10, stroke));
    base = mix(base, rgb(0xf0b766), cut(1.02 - 1.05*gold, side));
    base = mix(base, rgb(0xc2732c), cut(1.35 - 0.95*gold, side + 0.9*fine));
    base = mix(base, rgb(0x2a1714), cut(1.05 - 1.15*char_, 0.5*side + 0.5 + 1.6*fine)*step(0.01, char_));
    float burning = smoothstep(0.03, 0.12, char_)*(1. - smoothstep(0.75, 0.98, char_));
    base = mix(base, rgb(0xff8a1e), burning*cut(0.05, fine + 0.18*sin(uTime*23. + vL.y*40.)));
    own = burning*0.9;
    gloss = 0.5;
  } else {
    base = rgb(0xd8c6a8);
  }

  base *= 1. + 0.10*cut(0.18, -fine)*(1. - own) - 0.10*cut(0.20, fine)*(1. - own);
  float moon = walkShadow(vW, n)*castShadow(vW, n);
  float key = smoothstep(0.30, 0.34, dot(n, uKeyDir) + 0.9*j)*moon;
  vec3 col = base*mix(vec3(0.060, 0.050, 0.130), vec3(0.185, 0.170, 0.320), key);
  float reach = clamp(1.36 - d/4.8, 0., 1.);
  col += base*vec3(0.045, 0.055, 0.095)*(1. - smoothstep(0., 0.45, reach));
  float g = reach*(0.14 + 0.95*clamp(dot(n, L)*0.85 + 0.17, 0., 1.))*uFire + 0.8*j + 0.5*handLight(vW);
  col = daylight(warmed(col, base, g), base, key);
  col = mix(col, base*mix(vec3(0.5), vec3(1.25, 1.02, 0.80), reach), own);
  col = mix(col, base*0.22, ink);
  float sp = dot(n, normalize(L + v)) + 0.3*j;
  col = mix(col, rgb(0xffe3b0)*max(reach, 0.3), cut(0.955, sp)*min(gloss, 1.)*0.7*uFire);
  float rim = cut(0.62, 1. - max(dot(n, v), 0.) + j)*smoothstep(0., 0.5, dot(n.xz, L.xz))*(1. - own);
  col = mix(col, rgb(0xff8a34)*uFire*reach, rim*0.5);
  o = fadeGuest(col, uDusk);
  oG = vec4(own*vec3(0.5, 0.2, 0.04)*reach, 0.);
}
