// The catch. vL is the fish before it bends (nose +x, back +y). On the body
// vUv runs from nose to tail and from belly (-1) to back (1); on a fin it
// runs across the rays and then out along them.
uniform int uKind;
uniform float uPart, uDusk, uSear, uSeed, uLen;
uniform vec3 uBack, uSide, uBelly, uMark, uFin;
uniform vec3 uStare; // lids, dizziness, pupil size
uniform vec4 uGaze;  // left pupil, right pupil
uniform sampler2D uPaint;
in vec3 vW, vN, vL;
in vec2 vUv;

// Opposite of cut: painted wherever v is less than e.
float under(float e, float v) { return 1. - cut(e, v); }
// Anything drawn per cell takes its edge width from the smooth coordinate.
float blot(vec2 s, float r, vec2 p) { float w = length(fwidth(p))*0.55 + 1e-5; return 1. - smoothstep(-w, w, s.x - r); }
vec2 spots(vec2 p, float scale, float seed) {
  vec2 g = p*scale, id = floor(g);
  vec3 h = hash3(id + seed*7.);
  return vec2(length(fract(g) - 0.5 - 0.44*(h.xy - 0.5))/scale, h.z);
}

void main() {
  if (uDusk >= 1.) discard;
  vec3 n = normalize(vN), v = normalize(uCam - vW);
  if (!gl_FrontFacing) n = -n;
  vec3 L = uFirePos + vec3(0., 0.5, 0.) - vW;
  float d = length(L);
  L /= d;
  float stroke = texture(uPaint, vL.xy*vec2(0.8, 1.5) + 0.2*vL.z).r - 0.5;
  float fine = texture(uPaint, vL.xy*vec2(2.1, 2.9) + 0.37).r - 0.5;
  float j = stroke*0.10 + fine*0.07;
  vec3 base = uSide;
  float ink = 0., own = 0., gloss = 1.;
  vec2 q = vL.xy;

  if (uPart < 0.5) {
    float t = vUv.x, h = vUv.y;
    base = mix(base, uBelly, cut(0.30 + j, -h));
    base = mix(base, uBack, cut(0.44 + j, h));
    vec2 flat2 = vec2(vL.x, vL.y + 0.35*abs(vL.z));
    float flank = cut(0.30, t)*(1. - cut(0.93, t));
    if (uKind == 0) {                                              // trout: a rose stripe, and freckles
      base = mix(base, uMark, 0.85*under(0.19, abs(h - 0.06) + j)*cut(0.10, t));
      vec2 s = spots(flat2, 15., uSeed);
      base = mix(base, rgb(0x2b2419), blot(s, 0.013 + 0.008*s.y, flat2)*cut(0.02, h)*step(s.y, 0.86));
    } else if (uKind == 1) {                                       // koi: big torn patches
      float patch_ = snoise(vec3(flat2*2.6, uSeed)) + 0.35*snoise(vec3(flat2*6., uSeed + 3.));
      base = mix(base, uMark, cut(0.14 + j, patch_)*cut(-0.45, h));
      float sumi = snoise(vec3(flat2*4.2, uSeed + 11.)) + j;
      base = mix(base, rgb(0x2a2230), cut(0.50, sumi)*cut(-0.10, h)*step(0.5, fract(uSeed*0.37)));
    } else if (uKind == 2) {                                       // bluegill: soft bars and a dark ear
      float bar = abs(fract(t*7.5 + 0.10*sin(h*3. + uSeed)) - 0.5);
      base = mix(base, uMark, 0.55*under(0.13, bar + j)*cut(-0.35, h)*flank);
      base = mix(base, uMark*0.45, under(0.035, length((vec2(t, h) - vec2(0.335, 0.20))*vec2(1., 0.28))));
      base = mix(base, rgb(0x3fb7dc), 0.8*under(0.035, abs(h + 0.34 - 0.9*(t - 0.1)))*(1. - cut(0.28, t)));
    } else if (uKind == 3) {                                       // pufferfish: leopard blots
      vec2 s = spots(flat2, 9.5, uSeed);
      base = mix(base, uMark, blot(s, 0.030 + 0.014*s.y - 0.1*j, flat2)*cut(-0.04 + j, h));
    } else if (uKind == 4) {                                       // catfish: mud and moonlight
      float mud = snoise(vec3(flat2*5.5, uSeed)) + 1.4*j;
      base = mix(base, uMark, 0.65*cut(0.22, mud)*cut(-0.20, h));
      base = mix(base, mix(uSide, uBelly, 0.5), 0.5*cut(0.46, -mud)*cut(-0.20, h));
    } else if (uKind == 5) {                                       // goldfish
      float patch_ = snoise(vec3(flat2*3.1, uSeed)) + 0.3*snoise(vec3(flat2*8., uSeed));
      base = mix(base, uMark, 0.9*cut(0.16 + j, patch_)*cut(-0.30, h));
    } else {                                                       // clownfish: three white bands, outlined
      float wave = 0.012*sin(h*4. + uSeed) + 0.10*j;
      float b0 = abs(t - 0.315 - 0.04*(1. - h*h) + wave) - 0.046;
      float b1 = abs(t - 0.575 - 0.03*(1. - h*h) + wave) - 0.050;
      float b2 = abs(t - 0.875 + wave) - 0.026;
      float band = min(b0, min(b1, b2));
      base = mix(base, rgb(0x1a1018), under(0.017, band));
      base = mix(base, uMark, under(0., band));
    }
    // overlapping scales, only where the brush has any ink left
    if (uKind != 3 && uKind != 4) {
      vec2 p = vec2(-vL.x, vL.y)*vec2(17., 21.);
      p.y += 0.5*mod(floor(p.x), 2.);
      vec2 f = fract(p) - vec2(0., 0.5);
      float edge = abs(length(f*vec2(0.95, 1.05)) - 0.72);
      float px = length(fwidth(vL.xy))*19.;
      base = mix(base, base*vec3(0.66, 0.56, 0.60), 0.62*(1. - smoothstep(0.045, 0.045 + px + 1e-4, edge))*flank*cut(-0.10, fine)*(1. - smoothstep(0.25, 0.6, px)));
      base = mix(base, base*1.22 + 0.03, 0.55*cut(0.16, fine)*flank);
    }
    // the gill cover, and the lateral line
    vec2 g = vec2(t - 0.245, h*0.235);
    float gill = hair(length(g*vec2(1., 1.) + vec2(0.085, 0.)), 0.125, 0.0052)*step(-0.02, g.x + 0.085);
    ink = max(ink, 0.85*gill*cut(-0.74, h)*(1. - cut(0.66, h)));
    base = mix(base, rgb(0xff8f78), 0.55*under(0.036, length(vec2(t - 0.15, (h + 0.34)*0.20)) - 0.1*j));
    // Time in the pan leaves its mark on whichever side was down.
    float bars = abs(fract((vL.x + 0.5*vL.y)*5.2 + 0.2) - 0.5) + 0.9*j;
    float toast = uSear*cut(-0.62, h)*(1. - cut(0.60, h))*cut(0.34, t)*(1. - cut(0.86, t));
    base = mix(base, base*vec3(0.80, 0.50, 0.28), 0.75*toast*cut(0.56 - 0.50*uSear, stroke + 0.5*fine + 0.28));
    base = mix(base, rgb(0x54260f), 0.85*toast*under(0.16*uSear - 0.02, bars));
  } else if (uPart < 2.5) {
    float ray = abs(fract(vUv.x*(uPart < 1.5 ? 11. : 7.)) - 0.5);
    float px = fwidth(vUv.x)*11.;
    base = mix(uFin, uFin*vec3(1.25, 1.18, 1.1) + 0.02, cut(0.42 + j, vUv.y));
    base = mix(base, uFin*vec3(0.56, 0.44, 0.48), 0.75*(1. - smoothstep(0.07, 0.07 + px + 1e-4, ray))*cut(0.10, vUv.y)*(1. - smoothstep(0.3, 0.7, px)));
    if (uKind == 6) base = mix(base, rgb(0x1a1018), cut(0.80 + 0.5*j, vUv.y));
    if (uKind == 5) base = mix(base, rgb(0xfff4dc), 0.72*cut(0.74 + 1.5*j, vUv.y));
    if (uKind == 0) {
      vec2 s = spots(vL.xy, 17., uSeed + 5.);
      base = mix(base, rgb(0x2b2419), blot(s, 0.010, vL.xy)*step(s.y, 0.6));
    }
    // the fire shows through the thin part of a fin
    own = 0.16*smoothstep(0.1, 1., vUv.y);
    gloss = 0.45;
  } else if (uPart < 3.5) {
    // Plain round eyes, much too big for it.
    vec2 e = vUv;
    vec2 look = vL.z < 0. ? uGaze.zw : uGaze.xy;
    float r = length(e);
    base = mix(uBack*0.55, rgb(0xfffdf4), under(0.90, r));
    vec2 p = e - look*0.72;
    float pupil = 0.44*uStare.z;
    float dark = under(pupil, length(p));
    vec3 disc_ = mix(base, rgb(0x120a14), dark);
    disc_ = mix(disc_, rgb(0xffffff), under(0.13*uStare.z, length(p - vec2(0.13, 0.17)*uStare.z*1.1)));
    if (uStare.y > 0.5) {
      float a = atan(e.y, e.x) + uTime*7.*sign(vL.z);
      float coil = abs(fract(r*2.5 - a/6.2831853) - 0.5);
      disc_ = mix(base, rgb(0x120a14), under(0.15, coil)*under(0.84, r));
    }
    // the lids close from above and below
    float lid = under(1.05*uStare.x, abs(e.y + 0.1));
    base = mix(uBack, disc_, lid);
    ink = max(ink, (1. - smoothstep(0.05, 0.3, uStare.x))*under(0.08, abs(e.y + 0.1 - 0.16*(1. - e.x*e.x)))*under(0.95, r));
    own = 0.72;
    gloss = 0.;
  } else if (uPart < 4.5) {
    base = vUv.x > 1. ? rgb(0x3a0d16) : mix(uSide, rgb(0xff8c7a), 0.66);
    if (vUv.x > 1.) { gloss = 0.; own = 0.5; }
  } else {
    base = mix(uBack, uBelly, cut(0.55, vUv.y)*(uKind == 3 ? 1. : 0.25));
    gloss = 0.3;
  }

  base *= 1. + 0.10*cut(0.18, -fine)*(1. - own) - 0.10*cut(0.20, fine)*(1. - own);
  float key = cut(0.30, dot(n, uKeyDir) + 0.10*stroke)*walkShadow(vW, n)*castShadow(vW, n);
  vec3 col = base*mix(vec3(0.17, 0.15, 0.25), vec3(0.52, 0.48, 0.62), key);
  float reach = clamp(1.72 - d/4.6, 0., 1.);
  float g = reach*(0.20 + 0.84*max(dot(n, L), 0.))*uFire + 0.54*handLight(vW) + 0.08*stroke;
  col = daylight(warmed(col, base, g), base, key);
  col = mix(col, base*(0.38 + 0.62*max(reach, uDay)), own);
  col = mix(col, rgb(0x1a0d18), ink);

  // Wet all over: hard white highlights from the key light, gold from the fire.
  vec3 nn = normalize(n + 0.10*vec3(fine, stroke, -fine));
  float moon = cut(0.945, dot(nn, normalize(uKeyDir + v)));
  float flame = cut(0.930, dot(nn, normalize(L + v)) + 0.03*stroke);
  col = mix(col, rgb(0xffcf80)*uFire, 0.75*flame*gloss*reach);
  col = mix(col, rgb(0xf6fbff), 0.82*moon*gloss*mix(0.55, 1., key));
  float rim = cut(0.66, 1. - max(dot(n, v), 0.) + 0.10*stroke)*smoothstep(0., 0.45, dot(n, L));
  col = mix(col, rgb(0xff9a48)*uFire, 0.60*rim*reach*(1. - own));
  o = fadeGuest(col, uDusk);
  oG = vec4(0.);
}
