//! GLSL ES 3.0 sources. Everything is shaded in linear space; the composite pass encodes sRGB.
//! Scene shaders write two targets: colour, and a glow layer that feeds the bloom (fire, sparks).

pub const HEAD: &str = "#version 300 es\nprecision highp float;\nprecision highp int;\n";

pub const COMMON: &str = r#"
vec3 s2l(vec3 c){ return pow(c, vec3(2.2)); }
vec3 mod289(vec3 x){return x-floor(x*(1.0/289.0))*289.0;}
vec4 mod289(vec4 x){return x-floor(x*(1.0/289.0))*289.0;}
vec4 permute(vec4 x){return mod289(((x*34.0)+10.0)*x);}
vec4 taylorInvSqrt(vec4 r){return 1.79284291400159-0.85373472095314*r;}
float snoise(vec3 v){
  const vec2 C=vec2(1.0/6.0,1.0/3.0); const vec4 D=vec4(0.0,0.5,1.0,2.0);
  vec3 i=floor(v+dot(v,C.yyy)); vec3 x0=v-i+dot(i,C.xxx);
  vec3 g=step(x0.yzx,x0.xyz); vec3 l=1.0-g; vec3 i1=min(g.xyz,l.zxy); vec3 i2=max(g.xyz,l.zxy);
  vec3 x1=x0-i1+C.xxx; vec3 x2=x0-i2+C.yyy; vec3 x3=x0-D.yyy;
  i=mod289(i);
  vec4 p=permute(permute(permute(i.z+vec4(0.0,i1.z,i2.z,1.0))+i.y+vec4(0.0,i1.y,i2.y,1.0))+i.x+vec4(0.0,i1.x,i2.x,1.0));
  float n_=0.142857142857; vec3 ns=n_*D.wyz-D.xzx;
  vec4 j=p-49.0*floor(p*ns.z*ns.z); vec4 x_=floor(j*ns.z); vec4 y_=floor(j-7.0*x_);
  vec4 x=x_*ns.x+ns.yyyy; vec4 y=y_*ns.x+ns.yyyy; vec4 h=1.0-abs(x)-abs(y);
  vec4 b0=vec4(x.xy,y.xy); vec4 b1=vec4(x.zw,y.zw);
  vec4 s0=floor(b0)*2.0+1.0; vec4 s1=floor(b1)*2.0+1.0; vec4 sh=-step(h,vec4(0.0));
  vec4 a0=b0.xzyw+s0.xzyw*sh.xxyy; vec4 a1=b1.xzyw+s1.xzyw*sh.zzww;
  vec3 p0=vec3(a0.xy,h.x); vec3 p1=vec3(a0.zw,h.y); vec3 p2=vec3(a1.xy,h.z); vec3 p3=vec3(a1.zw,h.w);
  vec4 norm=taylorInvSqrt(vec4(dot(p0,p0),dot(p1,p1),dot(p2,p2),dot(p3,p3)));
  p0*=norm.x; p1*=norm.y; p2*=norm.z; p3*=norm.w;
  vec4 m=max(0.5-vec4(dot(x0,x0),dot(x1,x1),dot(x2,x2),dot(x3,x3)),0.0); m=m*m;
  return 105.0*dot(m*m,vec4(dot(p0,x0),dot(p1,x1),dot(p2,x2),dot(p3,x3)));
}
float fbm(vec3 p){ float a=0.5, s=0.0; for(int i=0;i<4;i++){ s+=a*snoise(p); p=p*2.03+vec3(1.7,9.2,3.1); a*=0.5; } return s; }
vec3 hash3(vec2 p){
  vec3 q = vec3(dot(p,vec2(127.1,311.7)), dot(p,vec2(269.5,183.3)), dot(p,vec2(419.2,371.9)));
  return fract(sin(q)*43758.5453);
}
"#;

/// Everything that flexes. uDeform = (kind, size, amount, phase):
/// 1 a rasher (half length, curl), which also sags in the middle by uWob.x and droops at its left end by uWob.y;
/// 2 a dome that leans by uWob the higher up it goes (height);
/// 3 a boot that bends at the toes and the ankle by uWob (phase 1: its laces, which swing by uFlop);
/// 4 something long, modelled straight along z, bent along the curve in uLimb (how fat);
/// 5 a hand whose fingers curl (0 open, 1 shut);
/// 6 fur that stands on end (how far).
/// 7 camper's fingers (opening, handedness, negative for warmth or positive for tarp grip).
/// 8 a fractured log (seconds, ash).
/// 9 toast hand (board or utensil, lifted crust, thumb on crust).
/// 10 the camper's smile (strength), 11 her hair (swing).
/// 12 walking trousers (shin and thigh lengths, knee rotation in uLimb).
/// 13 the owl's wing (height of the arch).
/// 14 a fish (curve of its front half, of its back half, how far it has swelled up). uWob swings a fin out from the
///    hinge at uFlop, or opens the mouth there.
/// 0 is rigid.
const DEFORM: &str = r#"
layout(location=0) in vec3 aPos; layout(location=1) in vec3 aNrm; layout(location=2) in vec2 aUv;
layout(location=3) in vec3 aOpen; layout(location=4) in vec3 aOpenN;
layout(location=5) in vec3 aRelease; layout(location=6) in vec3 aReleaseN;
layout(location=7) in vec3 aGuide; layout(location=8) in vec3 aGuideN;
layout(location=9) in vec3 aTouch; layout(location=10) in vec3 aTouchN;
uniform mat4 uShard[48]; // charcoal::COUNT, only indexed by the broken log mesh
uniform vec4 uDeform; uniform float uTime; uniform vec2 uWob; uniform vec3 uFlop;
uniform mat3 uLimb; uniform vec3 uLimbUp;                  // where a limb starts, what it bends toward, where it ends
vec2 spun(vec2 v, float a){ float c = cos(a), s = sin(a); return vec2(c*v.x - s*v.y, s*v.x + c*v.y); }
void wrist(inout vec3 p, inout vec3 n, vec3 pivot, vec3 axis){
  float k = smoothstep(-0.1,0.15,dot(p-pivot,axis));
  p = mix(p, pivot + uLimb*(p-pivot), k);
  n = normalize(mix(n, uLimb*n, k));
}
void deform(inout vec3 p, inout vec3 n){
  if (uDeform.x > 13.5) {
    // Each half of the spine is an arc, so both ends can whip up, or one each way.
    float side = p.z < 0. ? -1. : 1.;
    vec3 hinge = uFlop*vec3(1., 1., side);
    if (uWob.x != 0.) { p.xz = spun(p.xz - hinge.xz, -side*uWob.x) + hinge.xz; n.xz = spun(n.xz, -side*uWob.x); }
    if (uWob.y != 0.) p.yz = hinge.yz*vec2(1., 0.) + (p.yz - hinge.yz*vec2(1., 0.))*vec2(uWob.y, 0.55 + 0.45*uWob.y);
    p.yz *= 1. + uDeform.w*exp(-7.*p.x*p.x);
    float k = p.x > 0. ? uDeform.y : uDeform.z, a = k*p.x;
    vec2 T = vec2(cos(a), sin(a)), N = vec2(-T.y, T.x);
    vec2 spine = abs(k) < 1e-3 ? vec2(p.x, 0.) : vec2(T.y, 1. - T.x)/k;
    p.xz = spine + N*p.z;
    n.xz = T*n.x + N*n.z;
  } else if (uDeform.x > 12.5) {
    // Bend the flight feathers from the wrist and flatten them at the tip.
    float t = p.x/1.45;
    p.y += uDeform.y*4.*t*(1.-t);
    n.x -= n.y*uDeform.y*4.*(1.-2.*t)/1.45;
  } else if (uDeform.x > 11.5) {
    // The original trouser tube spans y=1.56..3.81 above the turned
    // hem. Extend it into the coat and skin it across the moving knee.
    float shin = uDeform.y, thigh = uDeform.z;
    float t = max(0., (p.y - 1.56)/2.25);
    p.y += t * (shin + thigh + 0.32 - 3.81);
    // Tuck the top ring inside the jacket even at full extension.
    p.xz *= 1. + 0.25 * smoothstep(shin, shin+thigh-1.1, p.y) - 0.61 * smoothstep(shin+thigh-1., shin+thigh+0.16, p.y);
    float weight = smoothstep(shin-0.50, shin+0.50, p.y);
    vec3 knee = vec3(0., shin, 0.);
    p = mix(p, knee + uLimb*(p-knee), weight);
    n = normalize(mix(n, uLimb*n, weight));
  } else if (uDeform.x > 10.5) {
    float swing = uDeform.y*smoothstep(.32, 1.64, -p.y);
    p.xy = spun(p.xy, swing);
    n.xy = spun(n.xy, swing);
  } else if (uDeform.x > 9.5) {
    p += aOpen*uDeform.y + aRelease*uDeform.z;
    n = normalize(n + aOpenN*uDeform.y + aReleaseN*uDeform.z);
  } else if (uDeform.x > 8.5) {
    // Support and guide are mutually exclusive. The last two weights
    // move the fingertips from beside the crust to beneath it.
    float board = max(0.,uDeform.y), guide = max(0.,-uDeform.y);
    p += aOpen*board + aGuide*guide + aRelease*uDeform.z + aTouch*uDeform.w;
    n = normalize(n + aOpenN*board + aGuideN*guide + aReleaseN*uDeform.z + aTouchN*uDeform.w);
    wrist(p,n,vec3(.535,.206,-.116),vec3(1.,0.,0.));
  } else if (uDeform.x > 7.5) {
    mat4 piece = uShard[int(aOpen.x)];
    p = (piece * vec4(p, 1.)).xyz;
    // Char burns away much later, from the outside in around each
    // resting point. Hidden batches can then be safely reused.
    if (uDeform.z > 0.12) {
      vec3 foot = (piece * vec4(aOpenN,1.)).xyz;
      foot.y = uDeform.w;
      float shift = 0.23 * fract(aOpen.x * 0.618);
      p = mix(p, foot, smoothstep(0.12 + shift, 0.76 + shift, uDeform.z));
    }
    n = mat3(piece)*n;
  } else if (uDeform.x > 6.5) {
    if (uDeform.w < 0.) {
      // Warming has its own relaxed and open finger poses in wrist space.
      p += mix(aGuide, aTouch, uDeform.y);
      n = normalize(n + mix(aGuideN, aTouchN, uDeform.y));
      float k = smoothstep(-0.14,0.03,p.x);
      p = mix(p, uLimb*p, k);
      n = normalize(mix(n, uLimb*n, k));
    } else {
      float opening = uDeform.y*2.0;
      float release = 1.0 - abs(opening - 1.0), spread = max(0.0, opening - 1.0);
      p += aRelease*release + aOpen*spread;
      n = normalize(n + aReleaseN*release + aOpenN*spread);
      // Curl the distal joints back into the palm around the rain flap.
      float clasp=uDeform.w*(1.-smoothstep(-0.19,0.18,p.y))*(1.-smoothstep(1.47,1.64,p.x));
      p.z *= 1.-0.57*clasp;
      p.y += 0.115*clasp*clasp;
      wrist(p,n,vec3(1.74,.365,-.14),normalize(vec3(1.,.48,-.11)));
    }
    p.z *= uDeform.z; n.z *= uDeform.z;
  } else if (uDeform.x > 5.5) {
    p += n*uDeform.y;
  } else if (uDeform.x > 4.5) {
    float side = sign(p.x);
    if (aUv.x > 4.5) {                                     // the thumb swings under to meet the fingers
      vec2 root = vec2(0.066, -0.008); float a = -side*1.10*uDeform.y;
      root.x *= side; p.xy = spun(p.xy - root, a) + root; n.xy = spun(n.xy, a);
    } else if (p.z > 0.165) {                              // KNUCKLE in raccoon.py
      float bend = max(uDeform.y, 1e-3)*7.4, s = p.z - 0.165, a = bend*s;
      p.zy = vec2(0.165 + sin(a)/bend + p.y*sin(a), (cos(a) - 1.0)/bend + p.y*cos(a));
      n.zy = vec2(n.z*cos(a) + n.y*sin(a), n.y*cos(a) - n.z*sin(a));
    }
  } else if (uDeform.x > 3.5) {
    float t = p.z; vec2 r = p.xy*uDeform.y;
    vec3 a = uLimb[0], c = uLimb[1], b = uLimb[2], way = 2.0*mix(c - a, b - c, t);
    float l = length(way); vec3 T = way/l, N = normalize(cross(uLimbUp, T)), B = cross(T, N);
    p = mix(mix(a, c, t), mix(c, b, t), t) + N*r.x + B*r.y;
    n = normalize(N*n.x + B*n.y + T*n.z/l);
  } else if (uDeform.x > 2.5) {
    // how far this point is turned: toe section, shaft
    vec2 a = vec2(-uWob.x*smoothstep(0.50, 0.78, p.z), uWob.y*smoothstep(0.62, 1.30, p.y)*step(p.z, 0.70));
    p.yz = spun(p.yz - vec2(0.12, 0.62), a.x) + vec2(0.12, 0.62);
    p.yz = spun(p.yz - vec2(0.60, -0.15), a.y) + vec2(0.60, -0.15);
    n.yz = spun(n.yz, a.x + a.y);
    if (uDeform.w > 0.5) p += uFlop*aUv.y;
  } else if (uDeform.x > 1.5) {
    float h = clamp(p.y/uDeform.y, 0.0, 1.0);
    p.xz += uWob*h*sqrt(h);
    p.y *= 1.0 - 0.5*dot(uWob, uWob)*30.0*h;
  } else if (uDeform.x > 0.5) {
    float u = p.x / uDeform.y, e = 0.5 - 0.5*u;
    p.y += 0.030*uDeform.z*u*u*u*u
         + 0.0045*sin(p.x*11.0 + uTime*3.2 + uDeform.w)
         + 0.0022*sin(p.x*23.0 - uTime*5.0 + uDeform.w*2.0);
    p.y -= uWob.x*(1.0 - u*u) + uWob.y*e*e;
    n.x -= (2.0*uWob.x*u + uWob.y*e)/uDeform.y*n.y;
  }
}
"#;

pub fn cel_vs() -> String {
    format!(
        "{HEAD}{DEFORM}{}",
        r#"
uniform mat4 uModel; uniform mat4 uViewProj; uniform mat3 uNrmMat; uniform vec3 uSmear;
layout(location=11) in vec3 aTint; out vec3 vTint;
out vec3 vW; out vec3 vN; out vec2 vUv; out vec3 vL;
void main(){
  vec3 p = aPos, n = aNrm; deform(p, n); vL = aPos; vTint = aTint;
  vec4 w = uModel * vec4(p, 1.0);
  vN = normalize(uNrmMat * n); vUv = aUv;
  if (dot(uSmear, uSmear) > 1e-6) w.xyz -= uSmear*smoothstep(-0.1, 1.0, -dot(vN, normalize(uSmear)));
  vW = w.xyz;
  gl_Position = uViewProj * w;
}"#
    )
}

const LIGHTS: &str = r#"
uniform vec3 uKeyDir; uniform vec3 uCam; uniform float uTime;
uniform vec3 uFirePos; uniform float uFire;   // where the flame stands, how brightly it flickers
uniform vec4 uHand;                           // an arm stretched out past the fire carries its light along
layout(location=0) out vec4 o; layout(location=1) out vec4 oG;
uniform vec3 uHorizon;
uniform float uDay;
uniform vec2 uWeather; // retained water, haze
// Cool skylight reaches into the shadows. Clouds soften the warm key light,
// leaving some of the fire's painted bands on nearby surfaces.
vec3 daylight(vec3 col, vec3 base, float key){
  vec3 light = vec3(0.32,0.38,0.51) + vec3(0.92,0.73,0.44)*key*(1.-0.84*uWeather.y);
  return mix(col, base*light + col*0.34, uDay);
}
// a paint chip by its sRGB hex code
vec3 rgb(int h){ return s2l(vec3(float((h >> 16) & 255), float((h >> 8) & 255), float(h & 255))/255.0); }
// hard edge, one pixel wide, wherever v crosses e
float cut(float e, float v){ float w = fwidth(v)*0.75 + 1e-5; return smoothstep(e - w, e + w, v); }
float hair(float v, float at, float w){ float a = fwidth(v)*0.75 + 1e-5; return 1.0 - smoothstep(w - a, w + a, abs(v - at)); }
// Short pools on the painted stones and a sliver reflected in the iron.
uniform vec4 uGreen, uGold, uBreath, uKindling;
float woodLight(vec3 w) {
  vec3 d = w - uKindling.xyz;
  d.x *= 0.63;
  return uKindling.w*(1.0 - smoothstep(0.25, 2.55, length(d)));
}
float glint(vec4 light, vec3 w, vec3 n, float metal){
  vec3 d = light.xyz - w;
  float r2 = dot(d, d);
  vec3 l = d*inversesqrt(max(0.0001, r2));
  float facing = max(0.0, dot(l,n));
  float spec = max(0.0, dot(l, reflect(normalize(w - uCam), n)));
  return light.w * facing * (0.28/(1.0 + 26.0*r2) + metal*pow(spec, 38.0)/(1.0 + r2));
}
vec3 replyLight(vec3 w, vec3 n, float metal){
  if (uGreen.w + uGold.w + uBreath.w <= 0.0) return vec3(0.0);
  return vec3(0.52, 1.0, 0.10)*glint(uGreen, w, n, metal)
       + vec3(1.0, 0.56, 0.08)*glint(uGold, w, n, metal)
       + vec3(1.0, 0.29, 0.04)*uBreath.w*max(0.0, 1.0 - length(w - uBreath.xyz));
}
float handLight(vec3 w){ return uHand.w*clamp(1.18 - length(w - uHand.xyz)/1.65, 0.0, 1.0); }
"#;

/// At night a visitor can disappear into the dark. By day let the actual
/// background show through at the edges of the visit, including the ink.
const FADE: &str = r#"
vec4 fadeGuest(vec3 col, float dusk){
  float fade = uDay*smoothstep(0.32, 1., dusk);
  return vec4(mix(col,uHorizon,dusk*(1.-0.86*uDay)), 1.-fade);
}
"#;

/// Firelight on whoever walks up to it, in four flat steps.
const WARM: &str = r#"
vec3 warmed(vec3 col, vec3 base, float g){
  col = mix(col, base*vec3(0.50, 0.20, 0.17), cut(0.15, g));
  col = mix(col, base*vec3(0.98, 0.45, 0.24), cut(0.29, g));
  col = mix(col, base*vec3(1.36, 0.80, 0.42), cut(0.46, g));
  return mix(col, base*vec3(1.62, 1.16, 0.66), cut(0.68, g));
}
"#;

/// Hard-edged shadows from the key light's depth map.
pub const SHADOW: &str = r#"
precision highp sampler2DShadow;
uniform sampler2DShadow uShadow; uniform mat4 uShadowM;
uniform sampler2DShadow uShadow2; uniform mat4 uShadowM2; uniform float uWalk;   // whoever is passing has a map of their own
float cover(sampler2DShadow map, mat4 m, float t, vec3 w){
  vec3 p = (m*vec4(w, 1.0)).xyz*0.5 + 0.5;
  if (any(lessThan(p.xy, vec2(0.0))) || any(greaterThan(p.xy, vec2(1.0)))) return 1.0;
  float a = 0.0;
  a += texture(map, vec3(p.xy + vec2(-t, -t), p.z - 0.0006));
  a += texture(map, vec3(p.xy + vec2( t, -t), p.z - 0.0006));
  a += texture(map, vec3(p.xy + vec2(-t,  t), p.z - 0.0006));
  a += texture(map, vec3(p.xy + vec2( t,  t), p.z - 0.0006));
  return smoothstep(0.30, 0.70, a*0.25);
}
float castShadow(vec3 w, vec3 n){ return cover(uShadow, uShadowM, 0.7/2048.0, w + n*0.014); }
float walkShadow(vec3 w, vec3 n){ return uWalk <= 0.0 ? 1.0 : mix(1.0, cover(uShadow2, uShadowM2, 0.8/1024.0, w + n*0.030), uWalk); }
"#;

const CELLS: &str = r#"
// Anything drawn per cell takes its edge width from the smooth coordinate: derivatives jump at cell borders.
float cellR;                                               // size of the last cell's thing, in p's units
float disc(float d, float px){ return 1.0 - smoothstep(-px, px, d); }
float loop(float d, float w, float px){ return 1.0 - smoothstep(w - px, w + px, abs(d)); }
float glint(vec4 c, vec2 at, float r, float px){ return disc((length(c.zw - at) - r)*cellR, px); }
// one jittered round thing per cell, kept inside it: distance from its rim, a hash, and where we are in it (-1..1)
vec4 cell(vec2 p, float scale, float seed, float rMin, float rMax){
  vec2 g = p*scale, id = floor(g);
  vec3 h = hash3(id + seed*13.0);
  float k = fract(h.z*37.7 + h.x*11.3), r = mix(rMin, rMax, k*k);
  vec2 d = fract(g) - (rMax + 0.02 + (0.96 - 2.0*rMax)*h.xy);
  cellR = r/scale;
  return vec4((length(d) - r)/scale, h.z, d/r);
}
"#;

/// Bacon as a background painter would letter it: wandering streaks of fat, ink where fat meets lean, grain
/// strokes, a crisped hem, blisters, and hard wet highlights on the crests of the ruffles.
/// Where the ants have been. A piece goes bite by bite from one edge to the other.
const BITE: &str = r#"
uniform vec4 uBite; uniform vec2 uBiteWay;     // its middle on the ground, its reach, how much has gone; the way it goes from
// distance in from the nearest bite, or less than nothing inside one
float bitten(vec3 w){
  if (uBite.w <= 0.) return 1.;
  const float B = 0.078;
  vec2 p = w.xz - uBite.xy, id = floor(p/B);
  float edge = 1.18 - 2.36*uBite.w, near = 1.;
  for (int i = 0; i < 25; i++) {
    vec2 c = id + vec2(float(i%5) - 2., float(i/5) - 2.);
    vec2 h = fract(sin(vec2(dot(c, vec2(12.99, 78.23)), dot(c, vec2(39.35, 11.14))) + uBite.x)*4375.85);
    c = (c + 0.5 + 0.5*(h - 0.5))*B;
    if (dot(c, uBiteWay)/uBite.z + 0.20*(h.x - 0.5) > edge) near = min(near, length(p - c) - B*(0.98 + 0.22*h.y));
  }
  return near;
}
uniform vec2 uGnaw;                            // for a rasher eaten from both ends, how far out from the middle it still goes; and how far out of the light
float gnawn(vec3 l){ return uGnaw.x <= 0. ? 1. : uGnaw.x - abs(l.x) - 0.022*abs(sin(l.z*38. + sign(l.x))) - 0.012*sin(l.z*21.); }
"#;

pub fn bacon_fs() -> String {
    format!(
        "{HEAD}{COMMON}{LIGHTS}{SHADOW}{BITE}{CELLS}{}",
        r#"
uniform float uSeed; uniform vec2 uHalf;
in vec3 vW; in vec3 vN; in vec2 vUv; in vec3 vL;
float streak(float v, float x, float mid, float wide, float s){
  mid += 0.034*sin(x*4.7 + s*2.1) + 0.016*sin(x*11.3 + s*5.0);
  return wide*(0.55 + 0.75*snoise(vec3(x*2.6, s*3.1, 0.5))) - abs(v - mid);
}
void main(){
  float gnawed = min(bitten(vW), gnawn(vL)); if (gnawed < 0.) discard;
  vec3 n = normalize(vN); if (!gl_FrontFacing) n = -n;
  vec3 v = normalize(uCam - vW);
  float s = uSeed, W = 2.0*uHalf.y;
  vec2 q = (vUv*2.0 - 1.0)*uHalf;
  float n1 = snoise(vec3(q.x*3.2, q.y*5.0, s)), n2 = snoise(vec3(q.x*13.0, q.y*19.0, s + 4.0)), n3 = snoise(vec3(q*55.0, s));
  float a = vUv.y + 0.026*n1 + 0.010*n2;
  float f = 0.125 + 0.035*sin(q.x*7.0 + s) - a;
  f = max(f, streak(a, q.x, 0.36, 0.070, s));
  f = max(f, streak(a, q.x, 0.60, 0.095, s + 1.3));
  f = max(f, streak(a, q.x, 0.82, 0.045, s + 2.9));
  float d = f*W, fat = cut(0.0, d);

  // three tones, broken by the brush
  float ndl = dot(n, uKeyDir) + 0.035*n2;
  float moon = castShadow(vW, n), lit = smoothstep(0.62, 0.65, ndl)*moon, hot = smoothstep(0.925, 0.94, ndl)*moon;
  float deep = 1.0 - smoothstep(0.30, 0.33, ndl);
  vec3 lean = mix(rgb(0x7f1d2b), rgb(0xc93f30), lit); lean = mix(lean, rgb(0xe8654a), hot); lean = mix(lean, rgb(0x561426), deep);
  vec3 lard = mix(rgb(0xcf8f7c), rgb(0xf8d9ae), lit); lard = mix(lard, rgb(0xfff0d0), hot); lard = mix(lard, rgb(0x9c5a5e), deep);

  // grain: long dry strokes along the lean, pinker threads through the fat
  float g1 = snoise(vec3(q.x*6.0, a*44.0, s*7.0)), g2 = snoise(vec3(q.x*10.0, a*78.0, s*3.0));
  lean = mix(lean, lean*vec3(0.66, 0.50, 0.56), cut(0.40, g1)*0.85);
  lean = mix(lean, lean*1.22 + vec3(0.03, 0.012, 0.008), cut(0.46, -g1)*0.75);
  lean = mix(lean, lean*vec3(0.60, 0.45, 0.52), cut(0.58, g2)*0.7);
  lard = mix(lard, lard*vec3(0.95, 0.74, 0.62), cut(0.47, g1)*0.75);
  // the fat goes pink and glassy where it meets the lean
  lard = mix(lard, lard*vec3(1.0, 0.72, 0.58), 1.0 - cut(0.0075 + 0.003*n2, d));
  lard = mix(lard, lard*vec3(1.0, 0.86, 0.76), 1.0 - cut(0.016 + 0.005*n1, d));

  // browned on the high ridges, then the hem: gold, brown, char
  float toast = 0.55*n1 + 0.28*n2 + 7.0*(vL.y - 0.062);
  lean = mix(lean, lean*vec3(0.62, 0.40, 0.36), cut(0.36, toast)*0.9);
  lard = mix(lard, lard*vec3(0.90, 0.60, 0.34), cut(0.26, toast)*0.9);
  lard = mix(lard, lard*vec3(0.66, 0.34, 0.18), cut(0.56, toast)*0.8);
  vec3 col = mix(lean, lard, fat);
  float e = min(min(vUv.y, 1.0 - vUv.y)*W, (1.0 - abs(vUv.x*2.0 - 1.0))*uHalf.x) + 0.007*n2 + 0.005*n1 + 0.002*n3;
  col = mix(col, col*vec3(0.98, 0.66, 0.40), 1.0 - cut(0.021, e));
  col = mix(col, col*vec3(0.70, 0.42, 0.28), 1.0 - cut(0.0105, e));
  col = mix(col, rgb(0x3b1512), (1.0 - cut(0.0035, e))*0.9);

  // ink along the seams, lifting off the page here and there
  float pen = 0.0019*(0.9 + 0.8*n1);
  col = mix(col, rgb(0x5a1220), hair(d, -0.001, max(pen, 0.0))*0.85*step(-0.55, n1));

  // blisters in the fat
  float px = length(fwidth(q))*0.55 + 1e-5;
  vec4 b = cell(q + 0.004*n1, 27.0, s, 0.10, 0.30);
  float on = step(b.y, 0.34)*cut(0.004, d);
  col = mix(col, col*vec3(1.05, 0.88, 0.72), disc(b.x, px)*on);
  col = mix(col, rgb(0xa5583a), loop(b.x, 0.0011, px)*on*step(-0.35, b.z + b.w));
  col = mix(col, rgb(0xfff8e4), glint(b, vec2(-0.38, -0.38), 0.30, px)*on);

  // wet: jagged highlights that run with the grain
  vec3 nn = normalize(n + vec3(0.16*n2, 0.0, 0.10*n1));
  float sp = dot(nn, normalize(uKeyDir + v)) + 0.018*g1;
  col = mix(col, rgb(0xffb58c), cut(0.955, sp)*0.55*(1.0 - fat)*moon);
  col = mix(col, rgb(0xfff6e2), cut(0.982, sp)*0.96*mix(0.45, 1.0, moon));
  // firelight catches the edges that face out over the rim
  float rim = cut(0.52, 1.0 - max(dot(n, v), 0.0) + 0.06*n1)*smoothstep(-0.1, 0.35, dot(n.xz, normalize(vW.xz + 1e-4)));
  col = mix(col, rgb(0xff8a34)*uFire, rim*0.55);
  o = vec4(col, 1.0); oG = vec4(0.0);
  o.rgb = mix(o.rgb, rgb(0x3d0f18), 1. - cut(0.011, gnawed));
  // carried out of the light, it goes the same way as whoever has it
  if (uGnaw.y > 0.) {
    if (fract(52.982*fract(dot(floor(gl_FragCoord.xy), vec2(0.06711, 0.00584)))) < uDay*smoothstep(0.32, 1., uGnaw.y)) discard;
    o.rgb = mix(o.rgb, uHorizon, uGnaw.y*(1. - 0.86*uDay));
  }
}"#
    )
}

/// Egg white: a skin of cool and warm whites, gold-to-char lace at the hem, blisters, pepper, and wet gloss.
pub fn white_fs() -> String {
    format!(
        "{HEAD}{COMMON}{LIGHTS}{SHADOW}{BITE}{CELLS}{}",
        r#"
uniform float uSeed; uniform vec3 uYolk;   // yolk centre and radius, on the egg
uniform float uBoost;
in vec3 vW; in vec3 vN; in vec2 vUv; in vec3 vL;
void main(){
  float gnawed = bitten(vW); if (gnawed < 0.) discard;
  vec3 n = normalize(vN); if (!gl_FrontFacing) n = -n;
  vec3 v = normalize(uCam - vW);
  vec2 p = vL.xz; float s = uSeed;
  float n1 = snoise(vec3(p*7.0, s)), n2 = snoise(vec3(p*21.0, s + 3.0)), n3 = snoise(vec3(p*64.0, s + 6.0));
  float e = (1.0 - vUv.x)*vUv.y;                            // distance in from the hem
  float ndl = dot(n, uKeyDir) + 0.020*n1;
  float moon = castShadow(vW, n), lit = smoothstep(0.735, 0.755, ndl)*moon;
  float deep = 1.0 - smoothstep(0.46, 0.49, ndl);
  vec3 col = mix(rgb(0xbdb6dc), rgb(0xfdf4e4), lit);
  col = mix(col, rgb(0x8f86bd), deep);
  col = mix(col, rgb(0xddd4ea), (1.0 - smoothstep(0.80, 0.82, ndl))*lit*0.75);     // a half tone on the turn
  // the thin skirt lets the hot pan through
  col = mix(col, col*vec3(1.0, 0.94, 0.82), 1.0 - cut(0.092 + 0.016*n1, e));
  col = mix(col, col*vec3(1.0, 0.90, 0.74), 1.0 - cut(0.066 + 0.013*n1, e));
  // hem: cream, gold, brown, char
  float h = e + 0.011*n1 + 0.0065*n2 + 0.0028*n3;
  col = mix(col, col*vec3(1.0, 0.80, 0.46), 1.0 - cut(0.040, h));
  col = mix(col, mix(rgb(0xb0662c), rgb(0xe39a3e), lit), 1.0 - cut(0.0235, h));
  col = mix(col, mix(rgb(0x6d3018), rgb(0xa95622), lit), 1.0 - cut(0.0125, h));
  col = mix(col, rgb(0x3f1a12), 1.0 - cut(0.0048, h));
  // lace: popped bubbles along the crisp part
  float px = length(fwidth(p))*0.55 + 1e-5;
  vec4 c = cell(p + 0.003*n1, 30.0, s, 0.10, 0.34);
  float lace = (1.0 - cut(0.052 + 0.010*n1, e))*step(c.y, 0.62);
  col = mix(col, mix(rgb(0xc27a34), rgb(0xffd98e), lit), disc(c.x, px)*lace*0.85);
  col = mix(col, rgb(0x7a3a18), loop(c.x, 0.0012, px)*lace*0.9);
  col = mix(col, rgb(0xfffaf0), glint(c, vec2(-0.36, -0.36), 0.30, px)*lace);
  // bigger blisters out on the white, drawn as a crescent and a glint
  vec4 b = cell(p + vec2(0.03, 0.01), 9.0, s + 5.0, 0.12, 0.30);
  float yd = length(p - uYolk.xy) - uYolk.z;
  float blister = step(b.y, 0.42)*cut(0.030, yd)*cut(0.066, e), inB = disc(b.x, px);
  col = mix(col, rgb(0xb4a9d6), inB*(1.0 - glint(b, vec2(-0.32, -0.34), 0.72, px))*blister*0.85);
  col = mix(col, rgb(0xffffff)*1.05, glint(b, vec2(-0.42, -0.40), 0.20, px)*blister);
  col = mix(col, rgb(0x9a86ac), loop(b.x, 0.0010, px)*blister*0.55);
  // the yolk warms the white round its foot, and sits in a thin dark crease
  col = mix(col, col*vec3(1.0, 0.90, 0.66), 1.0 - cut(0.026 + 0.008*n1, yd));
  col = mix(col, col*vec3(1.0, 0.74, 0.38), 1.0 - cut(0.010 + 0.004*n1, yd));
  // cracked pepper
  vec4 k = cell(p, 23.0, s + 9.0, 0.035, 0.085);
  float speck = step(k.y, 0.30)*cut(0.030, e);
  col = mix(col, rgb(0x2f2024), disc(k.x - 0.0008*sin(atan(k.w, k.z)*3.0 + k.y*40.0), px)*speck);
  // wet gloss: pools of white with a blue edge, sliding with the camera
  vec3 nn = normalize(n + vec3(0.11*n1, 0.0, 0.11*snoise(vec3(p*7.0, s + 11.0))));
  float sp = dot(nn, normalize(uKeyDir + v)) + 0.004*n2;
  float wet = cut(0.045, e);
  col = mix(col, rgb(0xd5dcf6), cut(0.962, sp)*(1.0 - cut(0.972, sp))*wet*0.8*lit);
  col = mix(col, vec3(1.08, 1.06, 1.02), cut(0.972, sp)*wet*mix(0.35, 1.0, moon));
  float rim = cut(0.58, 1.0 - max(dot(n, v), 0.0) + 0.05*n1)*smoothstep(-0.1, 0.35, dot(n.xz, normalize(vW.xz + 1e-4)));
  col = mix(col, rgb(0xff9a44)*uFire, rim*0.5);
  o = vec4(col, 1.0); oG = vec4(0.0);
  o.rgb = mix(o.rgb, rgb(0x6a3a22), 1. - cut(0.011, gnawed));
}"#
    )
}

/// Yolk: flat ambers that turn in crisp steps, a deep orange lip, bounced light along the bottom, and the
/// window-shaped highlight every hand-painted glossy thing of the period has.
pub fn yolk_fs() -> String {
    format!(
        "{HEAD}{COMMON}{LIGHTS}{SHADOW}{BITE}{}",
        r#"
uniform vec2 uWob2;
in vec3 vW; in vec3 vN; in vec2 vUv; in vec3 vL;
void main(){
  float gnawed = bitten(vW); if (gnawed < 0.) discard;
  vec3 n = normalize(vN), v = normalize(uCam - vW);
  vec3 r = normalize(cross(vec3(0.0, 1.0, 0.0), v)), u = cross(v, r);
  vec2 m = vec2(dot(n, r), dot(n, u));                      // where on the ball this is, as the viewer sees it
  float w = snoise(vec3(vL.xz*9.0, 2.0))*0.03;
  float moon = castShadow(vW, n);
  float ndl = dot(n, uKeyDir) + w;
  vec3 col = rgb(0xffb21e);
  col = mix(col, rgb(0xffcb3a), cut(0.72, ndl)*moon);
  col = mix(col, rgb(0xffde62), cut(0.90, ndl)*moon);
  col = mix(col, rgb(0xf58a10), 1.0 - cut(0.40, ndl));
  col = mix(col, rgb(0xd9640a), 1.0 - cut(0.12, ndl));
  col = mix(col, col*vec3(0.90, 0.62, 0.50), (1.0 - moon)*0.9);
  // the skin gathers into a dark lip where the dome turns under
  col = mix(col, rgb(0xb84a08), cut(0.90, length(m) + w));
  // light bounced up off the white along the lower edge
  float lo = length(m - vec2(0.05, -0.02));
  float arc = cut(0.735, lo + w)*(1.0 - cut(0.835, lo + w))*cut(0.25, dot(normalize(m), normalize(vec2(0.45, -0.9))));
  col = mix(col, rgb(0xffd884), arc*0.9);
  // the window
  vec2 h = m - vec2(-0.30, 0.44) - uWob2*0.8;
  float c = cos(-0.42), sn = sin(-0.42); h = vec2(c*h.x - sn*h.y, sn*h.x + c*h.y);
  h.y += 0.55*h.x*h.x;                                      // bowed by the dome
  vec2 b = abs(h) - vec2(0.225, 0.125);
  float win = length(max(b, 0.0)) + min(max(b.x, b.y), 0.0) - 0.045;
  float pane = max(-(abs(h.x - 0.075) - 0.018), -1.0);
  col = mix(col, rgb(0xffeea0), 1.0 - cut(0.030, win));
  col = mix(col, vec3(1.10, 1.07, 0.98), (1.0 - cut(0.0, win))*cut(0.0, -pane + 0.0));
  col = mix(col, vec3(1.08, 1.04, 0.92), 1.0 - cut(0.045, length((m - vec2(0.16, 0.60) - uWob2*0.8)*vec2(1.0, 1.4))));
  col = mix(col, rgb(0xff8a34)*uFire, cut(0.70, m.x*0.35 - m.y*0.94)*0.35);
  o = vec4(col, 1.0); oG = vec4(0.0);
  o.rgb = mix(o.rgb, rgb(0x7a2c06), 1. - cut(0.011, gnawed));
}"#
    )
}

/// Cast iron: near-black violet planes, a thin sky-lit edge, and the fire written across it in hard licks.
pub fn iron_fs() -> String {
    format!(
        "{HEAD}{COMMON}{LIGHTS}{SHADOW}{}",
        r#"
uniform vec3 uPan;
in vec3 vW; in vec3 vN; in vec2 vUv; in vec3 vL;
void main(){
  vec3 n = normalize(vN); if (!gl_FrontFacing) n = -n;
  vec3 v = normalize(uCam - vW), rf = reflect(-v, n);
  float grain = snoise(vec3(vW.xz*26.0, vW.y*26.0)), slow = snoise(vec3(vW.x*3.0, vW.y*5.0, vW.z*3.0));
  float ndl = dot(n, uKeyDir) + 0.03*slow;
  float moon = castShadow(vW, n);
  vec3 col = mix(rgb(0x17131f), rgb(0x2a2434), cut(0.28, ndl)*moon);
  col = mix(col, rgb(0x3f3850), cut(0.80, ndl)*moon);
  col += uDay*vec3(0.024,0.039,0.052)*(0.35 + 0.65*max(0.,n.y));
  col = mix(col, col*1.35, cut(0.62, grain)*0.5);           // casting pits
  col = mix(col, col*0.70, cut(0.66, -grain)*0.6);
  // the sky lies along the top edges
  float sky = cut(0.965, dot(n, normalize(uKeyDir + v)) + 0.012*slow);
  col = mix(col, rgb(0x8f93bd), sky*0.85*moon);
  col = mix(col, rgb(0xe9ecff), cut(0.988, dot(n, normalize(uKeyDir + v)) + 0.006*slow)*moon);
  // fire on everything that looks down or out at it, licking upward
  vec2 out2 = normalize(vW.xz - uPan.xz + 1e-4);
  float low = 1.0 - smoothstep(-0.05, 0.30, vW.y - uPan.y);
  float lick = snoise(vec3(out2*2.6, vW.y*4.5 - uTime*1.7))*0.20 + snoise(vec3(out2*6.5, vW.y*9.0 - uTime*2.9))*0.09;
  float face = clamp(dot(n, normalize(vec3(out2.x*0.65, -0.55, out2.y*0.65))), -1.0, 1.0);
  float glow = (face*0.55 + 0.42)*low*uFire + lick;
  glow *= 1.0 - smoothstep(1.15, 1.75, length(vW.xz - uPan.xz));
  col = mix(col, rgb(0x6a1a14), cut(0.44, glow));
  col = mix(col, rgb(0xc23c12), cut(0.62, glow));
  col = mix(col, rgb(0xff7a1c), cut(0.80, glow));
  col = mix(col, rgb(0xffc24a), cut(0.97, glow));
  // a warm hairline round the lip from the tongues behind it
  float edge = cut(0.66, 1.0 - max(dot(n, v), 0.0))*smoothstep(0.02, 0.10, vW.y - uPan.y);
  col = mix(col, rgb(0xff7a2a)*uFire, edge*0.75*(1.0 - smoothstep(1.2, 1.9, length(vW.xz - uPan.xz))));
  col += replyLight(vW, n, 0.86);
  o = vec4(col, 1.0); oG = vec4(rgb(0xff7a1c)*cut(0.80, glow)*0.15, 0.0);
}"#
    )
}

/// Pan floor: turned iron under a pool of amber fat that gathers round the food, with a bright meniscus,
/// window light broken on the ripples, and bubbles fizzing where the food is wet.
pub fn oil_fs() -> String {
    format!(
        "{HEAD}{COMMON}{LIGHTS}{SHADOW}{CELLS}{}",
        r#"
uniform vec4 uS0; uniform vec4 uS1; uniform vec4 uS2; uniform vec3 uHL; uniform vec3 uHW;
uniform vec4 uE0; uniform vec4 uE1; uniform vec4 uE2; uniform float uBoost;
uniform vec3 uOnS; uniform vec3 uOnE; uniform float uHeat;
in vec3 vW; in vec3 vN; in vec2 vUv; in vec3 vL;
float strip(vec2 p, vec4 s, float hl, float hw){
  vec2 d = p - s.xy; vec2 q = vec2(dot(d, s.zw), dot(d, vec2(-s.w, s.z)));
  vec2 e = abs(q) - vec2(hl, hw);
  return length(max(e, 0.0)) + min(max(e.x, e.y), 0.0);
}
// a bubble's whole life happens on its own clock: swell, sit, burst into a broken ring
void fizz(inout vec3 col, vec2 p, float scale, float seed, float dens){
  vec4 b = cell(p, scale, seed, 0.16, 0.42);
  if (dens <= 0.0 || b.y > dens) return;
  float life = fract(uTime*(0.45 + 0.9*fract(b.y*91.0))*(1.0 + uBoost) + b.y*57.0);
  float grow = smoothstep(0.0, 0.35, life), pop = step(0.86, life);
  float rr = length(b.zw)/max(grow*(1.0 + pop*0.35), 0.05);
  float aa = length(fwidth(p))*0.8/max(cellR*grow, 1e-4) + 1e-4;
  float seen = 1.0 - smoothstep(0.35, 0.90, aa);            // too small to draw at this size: leave it out
  if (seen <= 0.0) return;
  float inside = 1.0 - smoothstep(1.0 - aa, 1.0 + aa, rr), ring = (1.0 - smoothstep(0.13, 0.13 + aa, abs(rr - 0.90)));
  float gaps = mix(1.0, step(0.1, sin(atan(b.w, b.z)*5.0 + b.y*9.0)), pop);
  col = mix(col, rgb(0xe0962e), inside*0.55*(1.0 - pop)*seen);
  col = mix(col, rgb(0x5b270c), ring*gaps*0.9*seen);
  col = mix(col, rgb(0xffe6a6), (1.0 - smoothstep(0.0, aa, abs(rr - 0.62) - 0.09))*step(0.55, dot(normalize(b.zw), normalize(vec2(-0.7, -0.7))))*(1.0 - pop)*seen);
  col = mix(col, rgb(0xffb450), (1.0 - smoothstep(0.0, aa, abs(rr - 0.66) - 0.05))*step(0.80, dot(normalize(b.zw), normalize(vec2(0.7, 0.7))))*(1.0 - pop)*seen);
}
void main(){
  vec2 p = vL.xz; float r = length(p);
  float n1 = snoise(vec3(p*3.1, uTime*0.05)), n2 = snoise(vec3(p*9.0 + 3.0, uTime*0.16)), n3 = snoise(vec3(p*24.0, 7.0));
  vec3 vb = vec3(strip(p, uS0, uHL.x, uHW.x), strip(p, uS1, uHL.y, uHW.y), strip(p, uS2, uHL.z, uHW.z));
  vec3 ve = vec3(length(p - uE0.xy) - uE0.z, length(p - uE1.xy) - uE1.z, length(p - uE2.xy) - uE2.z);
  float db = min(min(vb.x, vb.y), vb.z), d = min(db, min(min(ve.x, ve.y), ve.z));
  // the same, counting only what is lying there now: the fat stays put, the frying follows the food
  // Egg radii change as the whites spread. Keep the pool itself still.
  vec3 nb = mix(vec3(3.0), vb, greaterThan(uOnS, vec3(0.0)));
  vec3 ne = mix(vec3(3.0), ve - vec3(uE0.w, uE1.w, uE2.w), greaterThan(uOnE, vec3(0.0)));
  float now = min(min(min(nb.x, nb.y), nb.z), min(min(ne.x, ne.y), ne.z));
  float wet = min(1.0, dot(step(nb, vec3(now)), uOnS) + dot(step(ne, vec3(now)), uOnE));
  // iron: the lathe left rings in it
  vec3 col = mix(rgb(0x1a1522), rgb(0x2b2434), cut(0.05, n1 + 0.4*n3));
  float turned = abs(fract(r*31.0 + 0.10*n2) - 0.5)*2.0;
  col = mix(col, rgb(0x40364a), hair(turned, 0.0, 0.12 + 0.10*n1)*cut(-0.15, n1)*0.7);
  // the pool
  float pool = 0.175 + 0.075*n1 + 0.020*n2 - d;
  float inPool = cut(0.0, pool);
  vec3 fat = mix(rgb(0x6e2f0e), rgb(0xa85312), cut(0.075 + 0.02*n2, pool));
  fat = mix(fat, rgb(0xcf7618), cut(0.140 + 0.02*n2, pool)*0.8);
  col = mix(col, fat, inPool);
  col = mix(col, rgb(0xffc35c), hair(pool, 0.007, 0.0028)*(0.55 + 0.45*step(-0.2, n2)));
  col = mix(col, rgb(0x2c1008), hair(pool, -0.003, 0.0022));
  // broken reflections on the ripples
  vec3 v = normalize(uCam - vW);
  float gl = snoise(vec3(p.x*4.6 + v.x*2.0, p.y*10.5 + v.z*2.0, uTime*0.22)) + 0.45*n2;
  col = mix(col, rgb(0xff9f36), cut(0.60, gl)*inPool*0.75);
  col = mix(col, rgb(0xfff0c4), cut(0.86, gl)*inPool);
  // singed crumbs
  vec4 k = cell(p, 19.0, 3.0, 0.05, 0.13);
  float crumb = step(k.y, 0.22*(1.0 - smoothstep(0.0, 0.30, db)));
  col = mix(col, rgb(0x33140c), disc(k.x - 0.0012*sin(atan(k.w, k.z)*3.0 + k.y*50.0), length(fwidth(p))*0.55)*crumb);
  // fizz, thickest against the food
  float near = (1.0 - smoothstep(0.0, 0.115, now))*smoothstep(-0.10, -0.02, now)*wet;
  fizz(col, p, 11.0, 1.0, (0.10*uHeat + 0.50*near + 0.25*uBoost*uHeat)*inPool);
  fizz(col, p + 0.5, 21.0, 2.0, (0.03*uHeat + 0.74*near + 0.25*uBoost*uHeat)*inPool);
  fizz(col, p, 38.0, 4.0, 0.85*(1.0 - smoothstep(0.0, 0.055, now))*smoothstep(-0.06, -0.01, now)*inPool*wet);
  col = mix(col, col*vec3(0.42, 0.34, 0.50), 1.0 - castShadow(vW, vec3(0.0, 1.0, 0.0)));
  col = mix(col, col*vec3(0.45, 0.32, 0.34), (1.0 - cut(0.012, now))*0.8*wet);
  // the wall's own shade, and firelight sneaking over the lip
  col = mix(col, col*0.55, cut(0.80 + 0.012*n1, r));
  o = vec4(col, 1.0); oG = vec4(0.0);
}"#
    )
}

/// Split firewood. uWood: 0 bark, 1 riven face, 2 sawn end, 3 coal, 4 stone. The pith is local x, so growth
/// rings are circles about it: long strokes on the riven face, rings on the ends. Close to the flame the wood
/// chars into plates with the fire showing through the cracks; uBurn is how far that has crept.
pub fn wood_fs() -> String {
    format!(
        "{HEAD}{COMMON}{LIGHTS}{SHADOW}{CELLS}{}",
        r#"
uniform vec4 uDeform;
uniform vec4 uFuel; // ignition (-1 for original wood), age, unused, seed
uniform float uWood; uniform float uBurn; uniform float uSeed; uniform mat4 uHome; uniform float uReach;   // how far firelight carries to it
in vec3 vW; in vec3 vN; in vec2 vUv; in vec3 vL;
// distance to the nearest crack between irregular plates, and the plate's hash
vec2 plates(vec2 p){
  vec2 id = floor(p), f = fract(p); float d1 = 9.0, d2 = 9.0, h = 0.0;
  for (int j = -1; j <= 1; j++) for (int i = -1; i <= 1; i++) {
    vec2 g = vec2(float(i), float(j)); vec3 r = hash3(id + g);
    float d = length(g + 0.15 + 0.7*r.xy - f);
    if (d < d1) { d2 = d1; d1 = d; h = r.z; } else d2 = min(d2, d);
  }
  return vec2(d2 - d1, h);
}
void main(){
  bool fractured = uWood > 4.5;
  float wood = fractured ? floor(vUv.x + 0.5) : uWood;
  float t = fractured ? uDeform.y : 0.;
  float ash = fractured ? uDeform.z : 0.;
  vec3 n = normalize(vN); if (!gl_FrontFacing) n = -n;
  vec3 v = normalize(uCam - vW), L = uFirePos - vW; float fd = length(L); L /= fd;
  float s = uSeed*3.7 + uFuel.w*3.2;
  float a = atan(vL.z, vL.y), r = length(vL.yz);
  float n1 = snoise(vec3(vL.x*1.3, vL.yz*2.6 + s)), n2 = snoise(vec3(vL.x*4.0, vL.yz*11.0 + s));
  vec3 hW = (uHome*vec4(vL, 1.0)).xyz;                      // where this bit was built, so a stone keeps its markings when it moves
  float n3 = snoise(hW*17.0);
  vec3 base, ink = rgb(0x1d0d14); float line = 0.0, bump = 0.0;
  if (wood < 0.5) {
    vec2 q = vec2(vL.x*3.1 + 0.35*n1, a*4.6 + 0.25*n2);
    vec2 pl = plates(q);
    base = mix(rgb(0x5b382c), rgb(0x7d4e36), pl.y);
    base = mix(base, base*0.72, cut(0.30, snoise(vec3(vL.x*2.2, a*17.0, s))));
    line = 1.0 - cut(0.075 + 0.05*n1, pl.x);
    bump = 0.5*cut(0.22, pl.x) - 0.25;
  } else if (wood < 1.5) {
    // rings laid open: they run in long flames down the grain
    float g = (r + 0.020*n1 + 0.004*n2)*30.0 + vL.z*4.0;
    float ring = abs(fract(g) - 0.5)*2.0;
    base = mix(rgb(0xd0854a), rgb(0xe6a565), cut(0.0, n1 + 0.3*n2));
    base = mix(base, rgb(0xb9683a), cut(0.55, ring)*0.75);
    float strand = snoise(vec3(vL.x*2.4, vL.z*60.0, s));
    base = mix(base, base*vec3(0.78, 0.66, 0.62), cut(0.42, strand)*0.7);
    base = mix(base, base*1.14, cut(0.50, -strand)*0.6);
    line = hair(ring, 0.93, 0.05 + 0.05*n1)*step(-0.35, n2)*0.75;
    float check = snoise(vec3(vL.x*0.9, vL.z*13.0, s + 8.0));
    line = max(line, hair(check, 0.0, 0.020*smoothstep(0.1, 0.6, n1)));
    bump = 0.10*strand;
    if (uFuel.x >= 0.0) {
      // The grain parts around a pin knot. Tapered pale splinters curl up beside it.
      vec2 rel = vL.xz - vec2(-0.95 + 0.43*uFuel.w, 0.16 + 0.07*uFuel.w);
      float knot = length(rel*vec2(4.6, 10.8)) + 0.11*n2;
      float fibres = vL.z*88.0 + 1.8*n1 + 0.4*n2 + sign(rel.y)*2.4*exp(-knot);
      float split = abs(fract(fibres*0.25) - 0.5);
      base = mix(rgb(0xf2bd79), rgb(0xffdb98), cut(0.0, strand + 0.30*n1));
      base = mix(base, rgb(0xcc8446), 0.4*cut(0.30, ring));
      base = mix(base, rgb(0x9a4a24), 0.48*cut(0.75, sin(knot*10.0))*(1.0 - cut(1.48, knot)));
      base = mix(base, rgb(0x673122), 1.0 - cut(0.49, knot));
      float fleck = smoothstep(0.18, 0.65, strand + n1*0.5);
      line = max(line*0.5, hair(split, 0.1, 0.08*fleck)*fleck);
      base += vec3(0.24, 0.20, 0.16)*hair(split, 0.22, 0.06*fleck)*fleck;
    }
  } else if (wood < 2.5) {
    float g = (r + 0.013*n1)*36.0;
    float ring = abs(fract(g) - 0.5)*2.0;
    base = mix(rgb(0xe2a86c), rgb(0xc98650), smoothstep(0.20, 0.06, r));
    base = mix(base, rgb(0xb06a3e), cut(0.60, ring)*0.7);
    float rad = snoise(vec3(a*5.0, r*1.2, s));
    line = max(hair(ring, 0.95, 0.06)*0.6, hair(rad, 0.0, 0.012 + 0.030*smoothstep(0.10, 0.36, r))*cut(0.1, n1 + 0.3));
    base = mix(base, rgb(0x553326), cut(0.352 + 0.010*n1, r));
  } else if (wood < 3.5) {
    base = rgb(0x2a1c26);
  } else {
    base = mix(rgb(0x6c6480), rgb(0x8b8098), cut(0.1, snoise(hW*3.1 + s)));
    base = mix(base, base*0.78, cut(0.45, n3));
    base = mix(base, base*1.18, cut(0.60, -n3));
    line = hair(snoise(hW*2.2 + s), 0.0, 0.012)*step(0.15, n1);
  }

  // Firelight in steps, with daylight falling across the same planes.
  float ndl = dot(n, uKeyDir) + 0.05*n1 + bump*0.4, moon = castShadow(vW, n);
  float key = smoothstep(0.30, 0.34, ndl)*moon;
  vec3 col = base*mix(vec3(0.060, 0.050, 0.130), vec3(0.150, 0.140, 0.290), key);
  float reach = clamp(1.0 - fd/uReach, 0.0, 1.0);
  float g = reach*(0.35 + 0.75*clamp(dot(n, L) + 0.25, 0.0, 1.0))*uFire + 0.045*n1 + bump*0.10;
  g += 0.95*handLight(vW)*(0.30 + 0.70*clamp(dot(n, normalize(uHand.xyz - vW)) + 0.25, 0.0, 1.0));
  if (wood > 3.5) g += woodLight(vW)*0.29;
  if (uFuel.x >= 0.0) g += (0.095 + 0.12*max(n.y, 0.0))*(1.0 - 0.7*uFuel.x);
  col = mix(col, base*vec3(0.50, 0.20, 0.17), cut(0.16, g));
  col = mix(col, base*vec3(1.02, 0.46, 0.22), cut(0.31, g));
  col = mix(col, base*vec3(1.42, 0.82, 0.40), cut(0.50, g));
  col = mix(col, base*vec3(1.70, 1.22, 0.66), cut(0.70, g)*step(0.5, wood));
  col = daylight(col, base, key);
  col = mix(col, ink*mix(0.6, 1.0, cut(0.31, g)), line);

  // char
  vec3 em = vec3(0.0);
  if (wood < 3.5) {
    float seat = length((vW - vec3(0.0, -0.30, 0.10))/vec3(1.30, 0.62, 0.86));
    float burnt = wood > 2.5 ? 1.0 : mix(1.02, 1.42, uBurn) - seat + 0.16*n1 + 0.06*n2;
    if (uFuel.x >= 0.0) {
      float front = 0.75*abs(vL.x) + 1.12*vL.z + 0.18*n1 + 0.09*n2;
      burnt = -1.3 + 1.81*uFuel.x + 1.41*uFuel.y - front;
      col *= mix(vec3(1.0), vec3(0.53, 0.39, 0.34), smoothstep(-0.95, 0.32, burnt));
    }
    // Scorch around the broken cross-grain seams first. The inside
    // opens onto hot material while the outer rind turns powder grey.
    float seam = 1.0 - smoothstep(0.015, 0.43, vUv.y);
    float exposed = step(2.5,wood);
    float until = 10.0*fract(vUv.x) - t;
    float heat = smoothstep(0.,0.86,t);
    float charFront = heat*(1.0-smoothstep(-0.11,1.49,until - 0.27*n1 - 0.12*n2));
    if (fractured) burnt += 1.97*charFront + 0.36*heat*seam;
    float ch = uFuel.x < 0.0 ? cut(0.0, burnt) : smoothstep(-0.035, 0.075, burnt);
    vec2 pl = plates(wood > 2.5 ? vL.xz*15.0 + vL.y*9.0 : vec2(vW.x*8.0 + 0.4*n2, (vW.z + vW.y)*9.0));
    vec3 coal = mix(rgb(0x140d16), rgb(0x2b1d29), pl.y);
    coal = mix(coal, rgb(0x5a2420), cut(0.40, g)*cut(0.16, pl.x));
    coal = mix(coal, rgb(0x8d8494), cut(0.80, pl.y + 0.35*n3)*cut(0.55, n.y)*0.45);       // ash on top
    float pulse = 0.60 + 0.40*sin(uTime*1.5 + vW.x*3.0 + pl.y*5.0);
    float hot = (wood > 2.5 ? 0.85 : smoothstep(0.04, 0.34, burnt))*pulse*uFire;
    if (uFuel.x >= 0.0) hot *= 0.73 + 0.42*uFuel.y;
    if (fractured) hot *= 1. - 0.83*heat;
    float crack = 1.0 - pl.x;
    coal = mix(coal, rgb(0x9b1d0c), cut(1.0 - 0.21*hot, crack));
    coal = mix(coal, rgb(0xff5a14), cut(1.0 - 0.13*hot, crack));
    coal = mix(coal, rgb(0xffc24a), cut(1.0 - 0.055*hot, crack));
    em = rgb(0xff5a14)*cut(1.0 - 0.13*hot, crack)*ch;
    col = mix(col, coal, ch);
    col = mix(col, rgb(0x2a1010), hair(burnt, 0.0, 0.020)*0.8);
    col = mix(col, col*vec3(0.62, 0.42, 0.36), (1.0 - ch)*cut(-0.10 + 0.03*n2, burnt));
    if (fractured || (uFuel.y > 0. && wood < 2.5)) {
      // Streaks of ash sit on top. Light is strongest at the insides of
      // fractures and beneath their lips, with fewer hot lines on top.
      float fibre = snoise(vec3(vL.x*5.7, vL.y*22., vL.z*36.) + s);
      vec2 flake = plates(vec2(vL.x*4.4 + 0.24*n1, (vL.z+0.63*vL.y)*12.0 + 0.63*n2));
      float flint = 0.44*n3 + 0.62*fibre + 0.35*n2;
      vec3 skin = mix(rgb(0x211421),rgb(0x512a25),0.42+0.21*flint+0.3*flake.y);
      skin = mix(skin,rgb(0x170e19),1.0 - cut(0.073,flake.x));
      float grey = cut(0.34,flint) * (0.12 + 0.33*max(0.,n.y));
      skin = mix(skin, mix(rgb(0x6c5050),rgb(0xac876f),cut(0.71,flint)), grey);
      float pulse = 0.76+0.18*sin(4.1*vL.x+uTime*2.2)+0.16*n1;
      float vein = (1.0-cut(0.105,flake.x)) * smoothstep(0.15,0.65,0.49+n1-0.42*n.y);
      float slit = fractured ? (1.-smoothstep(0.012,0.18+0.11*n1,vUv.y)) : 0.;
      float flare = 1.-smoothstep(0.05,0.54,abs(until+0.21));
      float glow = (0.77+0.23*uFire)*pulse;
      float inside = smoothstep(0.09,0.8,vUv.y);
      float light = (0.33*vein + slit*(0.25+0.66*flare+0.26*n2)
         + exposed*(0.17+0.47*inside+0.29*n3+0.19*flare))*glow;
      float ember = smoothstep(0.11,0.84,light);
      skin = mix(skin,rgb(0xc53011),smoothstep(0.04,0.38,light));
      skin = mix(skin,rgb(0xffaf39),smoothstep(0.34,0.89,light));
      vec3 core = rgb(0xff580c)*(0.18*vein + ember);
      float k = max(smoothstep(0.,0.65,uFuel.y),max(0.76*heat,charFront));
      float blend = max(k*ch, heat*max(slit,exposed));
      col = mix(col, skin, blend);
      em = mix(em, core, blend);
      col = mix(col,vec3(0.035,0.018,0.025),ash*0.83);
      em *= 1.-ash;
    }
  }
  if (wood > 3.5 && uWeather.x>0.) {
    // Dark basalt and a broken silver line where water catches on the lip.
    // Local coordinates keep the wet channels fixed on a kicked stone.
    float sunward=1.-smoothstep(1.5,3.2,length(hW.xz));
    float wet=smoothstep(0.26*sunward,0.82,uWeather.x);
    float sky=clamp(n.y+0.15*n1,0.,1.);
    float rim=1.-clamp(dot(n,v),0.,1.);
    float channel=abs(snoise(vec3(hW.xz*8.,hW.y*1.8)+s)) + 0.07*n3;
    float pool=(1.-smoothstep(0.06,0.14,channel))*sky;
    float water=smoothstep(0.37,0.45,sky+0.22*n2+0.135*n3);
    float sun=dot(n,normalize(L+v));
    float moonlit=dot(n,normalize(uKeyDir+v));
    float silver=0.042*sky + 0.39*smoothstep(0.64,0.92,rim+0.16*n2)*sky;
    silver+=0.26*cut(0.976,moonlit+0.079*n3)+0.047*pool;
    float amber=0.27*cut(0.946,sun+0.049*n3)*uFire;
    vec3 sheen=vec3(0.31,0.60,0.94)*silver+vec3(1.,0.39,0.09)*amber;
    col=mix(col,col*vec3(0.60,0.66,0.82)+sheen*(0.34+0.66*water),wet);
  }
  col += replyLight(vW, n, 0.16);
  o = vec4(col, 1.0); oG = vec4(em*0.55, 0.0);
}"#
    )
}

/// Packed earth and ash, brushy pools of firelight and sun through the leaves.
pub fn ground_fs() -> String {
    format!(
        "{HEAD}{COMMON}{LIGHTS}{SHADOW}{CELLS}{}",
        r#"
uniform sampler2D uPaint; uniform vec4 uLog0; uniform vec4 uLog1; uniform vec2 uLogR;
uniform vec4 uAsh0, uAsh1; // fallen charcoal stays when the new log enters
float charcoalShade(vec2 p, vec4 bed, float grit) {
  vec2 q = p - bed.xy;
  q.x = max(abs(q.x) - 1.22*bed.z,0.);
  return (1.-smoothstep(0.17,0.67,length(q)+0.35*grit))*bed.w;
}
uniform vec4 uSocket;                          // the gap a stone left: x, z, radius, 1 while it is empty
uniform float uBootScale;
uniform vec4 uPrint[6];                        // bootprints: x, z, heading, how fresh (minus for a right foot)
uniform int uPrints; uniform vec4 uSole0; uniform vec4 uSole1; uniform vec2 uLift;
uniform int uPetCount; uniform vec4 uPet[5];
in vec3 vW; in vec3 vN; in vec2 vUv; in vec3 vL;
// how far past the log this is on the side away from the fire, inside the fan of its shadow
float behind(vec2 p, vec4 g, float r, vec2 f){
  vec2 a = g.xy, b = g.zw, d = normalize(b - a), m = vec2(-d.y, d.x);
  float side = sign(dot(f - a, m)), t = -dot(p - a, m)*side;
  float df = abs(dot(f - a, m)), k = df/(df + max(t, 0.0));      // follow the ray back to the log's line
  float u = dot(mix(f, p, k) - a, d), len = length(b - a);
  return min(t - r*0.4, min(u, len - u) + 0.05);
}
// how deep a boot has pressed the earth here, in its own frame (y toward the toe): a heel block and a forefoot, each
// ringed with lugs, bars across the middle
float tread(vec2 q){
  float x = q.x + 0.075*smoothstep(0.25, 1.35, q.y), w = mix(0.33, 0.43, smoothstep(0.10, 0.75, q.y));
  float heel = 0.33*(1.0 - pow(pow(abs(x)/0.33, 2.6) + pow(abs(q.y + 0.42)/0.34, 2.6), 1.0/2.6));
  float fore = w*(1.0 - pow(pow(abs(x)/w, 2.6) + pow(abs(q.y - 0.77)/0.62, 2.6), 1.0/2.6));
  float edge = max(heel, fore), in_ = smoothstep(-0.010, 0.016, edge);
  float row = abs(fract(q.y*4.4) - 0.5)*2.0, bars = smoothstep(0.34, 0.46, row);
  float rim = smoothstep(0.085, 0.105, edge), side = smoothstep(0.30, 0.42, abs(fract(q.y*4.4 + 0.5) - 0.5)*2.0);
  float lug = mix(side, bars*max(smoothstep(0.015, 0.035, abs(x)), step(q.y, 0.1)), rim)*(1.0 - (smoothstep(0.070, 0.085, edge) - smoothstep(0.100, 0.115, edge)));
  return in_*(0.40 + 0.60*lug);
}
float sdSeg(vec2 p, vec2 a, vec2 b){ vec2 pa = p - a, ba = b - a; return length(pa - ba*clamp(dot(pa, ba)/dot(ba, ba), 0.0, 1.0)); }
void main(){
  vec2 p = vW.xz;
  vec3 t1 = texture(uPaint, p*0.11).rgb, t2 = texture(uPaint, p.yx*0.37 + 0.3).rgb, t3 = texture(uPaint, p*vec2(0.9, 1.3)).rgb;
  float brush = t1.g*0.56 + t2.g*0.30 + t3.r*0.14 - 0.5;                 // -.5 .. .5
  float d = length((p - uFirePos.xz)*vec2(0.92, 1.0));
  // earth, greyer with ash toward the fire
  float ashy = cut(0.0, 1.42 - d*0.62 + brush*2.2);
  vec3 base = mix(rgb(0x7a5a4c), rgb(0x927060), cut(0.02, brush));
  base = mix(base, mix(rgb(0x8d8088), rgb(0xb0a29c), cut(0.03, brush + 0.2*(t3.b - 0.5))), ashy);
  base = mix(base, base*0.74, cut(0.10, t2.g*0.6 + t3.r*0.4 - 0.52)*0.8);
  // grit and pebbles, each with a lit side and a hard little shadow
  vec4 k = cell(p, 3.4, 1.0, 0.05, 0.13), k2 = cell(p + 0.4, 9.0, 2.0, 0.05, 0.16);
  float px = length(fwidth(p))*0.55 + 1e-5;
  float peb = disc(k.x - 0.004*sin(atan(k.w, k.z)*3.0 + k.y*30.0), px)*step(k.y, 0.42);
  float peb2 = disc(k2.x, px)*step(k2.y, 0.38);
  vec2 toFire = normalize(uFirePos.xz - p + 1e-4);
  float away = step(k.y, 0.42)*(1.0 - smoothstep(1.1, 1.25, length(k.zw + toFire*0.9)))*(1.0 - peb);
  // firelight, in torn-edged steps
  float g = clamp(1.0 - d/4.4, 0.0, 1.0)*uFire + brush*0.30;
  vec2 shade = 1.0 - smoothstep(vec2(0.0), vec2(0.16), uLogR);
  float sh = max(behind(p, uLog0, uLogR.x, uFirePos.xz) - shade.x, behind(p, uLog1, uLogR.y, uFirePos.xz) - shade.y);
  float far0 = -1.0;
  { vec4 L0 = uLog0; float seg = sdSeg(p, L0.xy, L0.zw) - uLogR.x; float seg1 = sdSeg(p, uLog1.xy, uLog1.zw) - uLogR.y; far0 = min(seg + shade.x, seg1 + shade.y); }
  float inShade = cut(0.0, sh + brush*0.10)*(1.0 - cut(0.62 + brush*0.5, far0));
  g -= inShade*0.36;
  if (uPetCount > 0) {
    float shade = 0.;
    for (int i=0; i<uPetCount; i++) {
      float s = behind(p, uPet[i], 0.05, uFirePos.xz);
      shade = max(shade, cut(0., min(s+0.12, 2.6-length(p-uPet[i].xy)) + brush*0.16));
    }
    g -= shade*0.30;
  } else if (uWalk > 0.0 && min(uLift.x, uLift.y) < 1.0) {                                              // boots throw long shadows out from the fire
    float s0 = behind(p, uSole0, 0.05, uFirePos.xz), s1 = behind(p, uSole1, 0.05, uFirePos.xz);
    float b = max(cut(0.0, min(s0 + 0.12, 2.6 - uLift.x*3.0 - length(p - uSole0.xy)) + brush*0.16)*(1.0 - smoothstep(0.1, 0.7, uLift.x)),
                  cut(0.0, min(s1 + 0.12, 2.6 - uLift.y*3.0 - length(p - uSole1.xy)) + brush*0.16)*(1.0 - smoothstep(0.1, 0.7, uLift.y)));
    g -= b*0.30*uWalk;
  }
  g += 0.62*handLight(vW) + woodLight(vW)*0.26;
  vec3 tone = mix(vec3(0.044, 0.034, 0.105), vec3(0.075, 0.062, 0.165), cut(0.0, brush + 0.06));
  tone = mix(tone, vec3(0.22, 0.085, 0.115), cut(0.20, g));
  tone = mix(tone, vec3(0.52, 0.215, 0.125), cut(0.36, g));
  tone = mix(tone, vec3(0.90, 0.44, 0.19), cut(0.53, g));
  tone = mix(tone, vec3(1.15, 0.68, 0.32), cut(0.72, g));
  if (uDay > 0.) {
    // Keep the clearing around the fire bare. Beyond it, jagged banks of
    // moss and splashes of sunlight stay put as the camera orbits.
    float verge = length(p) + 2.7*brush;
    float moss = 0.52*cut(3.25,verge) + 0.48*cut(3.8,verge+0.41*(t2.r-0.5));
    vec3 earth = mix(rgb(0xb97d53),rgb(0xdaa469),cut(-0.02,brush));
    vec3 grass = mix(rgb(0x50874d),rgb(0x91b651),cut(0.,brush+0.16*(t2.r-0.5)));
    vec3 soil = mix(mix(earth,base,ashy),grass,moss);
    float leaves = texture(uPaint, p*vec2(0.16,0.23)+0.47).g + 0.36*(t2.g-0.5) + 0.13*(t3.g-0.5);
    float sun = 1. - smoothstep(2.3,4.2,verge)*(1.-smoothstep(0.50,0.56,leaves));
    vec3 sky = mix(vec3(0.35,0.47,0.64),vec3(1.21,1.08,0.79),sun*(1.-0.86*uWeather.y));
    base = mix(base,soil,uDay);
    tone = mix(tone,sky + 0.31*tone,uDay);
  }
  vec3 col = base*tone;
  col = mix(col, base*tone*0.35, away*0.8);
  float litSide = smoothstep(0.0, 0.12, dot(k.zw, toFire));
  col = mix(col, mix(rgb(0x4a4156)*tone*1.2, rgb(0xc2a894)*tone*1.5, litSide), peb);
  col = mix(col, mix(col*0.45, rgb(0xb89a86)*tone*1.5, smoothstep(-0.1, 0.1, dot(k2.zw, toFire))), peb2);
  // bootprints: the lugs' floor in shade, the wall that faces the fire catching light, a crumbled lip
  for (int i = 0; i < uPrints; i++) {
    vec4 k = uPrint[i]; vec2 d2 = p - k.xy;
    if (dot(d2, d2) > 2.4) continue;
    float c = cos(k.z), s = sin(k.z), hand = sign(k.w), fresh = abs(k.w);
    mat2 m = mat2(c*hand, s, -s*hand, c);                                // world to print: x across, y toward the toe
    vec2 q = m*d2/uBootScale + (t3.xy - 0.5)*0.035, e = m*toFire*0.030;
    float h = tread(q), up = tread(q + e) - tread(q - e);                // deeper toward the fire: this wall faces away
    float worn = smoothstep(0.0, 0.35, fresh + brush*0.5);
    col = mix(col, col*vec3(0.46, 0.40, 0.50), cut(0.40, h)*worn*0.85);
    col = mix(col, col*0.40, cut(0.30, up)*worn);
    col = mix(col, base*tone*1.75 + 0.004, cut(0.30, -up)*worn);
  }
  // the socket a stone leaves: damp earth, dark on the side by the fire, lit on the far wall
  if (uSocket.w > 0.5) {
    vec2 q = p - uSocket.xy; float rr = length(q) + 0.05*(t2.g - 0.5) + 0.03*(t3.r - 0.5), R = uSocket.z;
    float side = dot(normalize(q + 1e-4), toFire);
    col = mix(col, base*tone*vec3(1.50, 1.42, 1.35), cut(0.0, R + 0.055 - rr)*step(side, 0.55));     // pushed-up rim
    col = mix(col, base*tone*vec3(0.36, 0.28, 0.32), cut(0.0, R - rr));
    col = mix(col, base*tone*vec3(0.14, 0.11, 0.16), cut(0.0, R - rr)*cut(0.10, side*0.8 + (rr/R - 0.45)*0.5));
    col = mix(col, base*tone*vec3(0.95, 0.80, 0.70), cut(0.0, R - rr)*cut(0.58, -side*rr/R));
  }
  col = mix(col, col*0.30, 1.0 - cut(0.03 + brush*0.10, far0));         // the logs sit down into the ash
  float soot = max(charcoalShade(p,uAsh0,brush),charcoalShade(p,uAsh1,brush));
  col *= 1.-0.75*soot;
  col += rgb(0xe24311) * soot * (0.13 + 0.68*cut(0.80,t3.r+0.23*brush));
  vec3 shadeColor = mix(vec3(0.55),vec3(0.31,0.39,0.54),uDay*(1.-uWeather.y));
  col *= mix(shadeColor, vec3(1.), castShadow(vW, vec3(0.0, 1.0, 0.0)));
  col *= mix(0.42, 1.0, walkShadow(vW, vec3(0.0, 1.0, 0.0)));
  if (uWeather.x > 0.) {
    // Shallow hollows among the pebbles. The inner banks dry first.
    float exposure=smoothstep(1.78,2.58,d+0.39*brush);
    float heat=1.-smoothstep(1.85,4.6,d);
    float wet=exposure*smoothstep(0.21*heat,0.86,uWeather.x);
    float low=0.64*snoise(vec3(p*vec2(0.82,1.31)+0.17*brush,1.9))+1.32*brush+0.10*(t3.g-0.5);
    float depth=low + 0.71*uWeather.x-1.01 - 0.078*heat;
    float pool=smoothstep(-0.02,0.02,depth)*wet;
    float bank=smoothstep(-0.09,-0.04,depth)*(1.-smoothstep(-0.025,0.01,depth))*wet;
    float lip=hair(depth,0.043,0.019)*wet;
    vec2 view=normalize(uCam.xz+0.0001);
    vec2 q=vec2(dot(view.yx*vec2(1.,-1.),p),dot(view,p));
    vec2 ripple=texture(uPaint,vec2(q.x*0.51,q.y*2.28+0.018*sin(uTime*1.9+q.x*4.))).rg-0.5;
    float glints=cut(0.022,ripple.x+0.6*brush);
    float broken=0.12+0.42*glints+0.75*cut(0.16,ripple.y);
    vec3 sky=mix(vec3(0.022,0.061,0.124),0.87*uHorizon,uDay)*(0.71+0.46*glints+0.45*brush);
    float fire=(1.-smoothstep(2.55,5.55,d))*smoothstep(-0.4,1.46,q.y);
    fire*=1.-smoothstep(0.41,2.92,abs(q.x+1.2*ripple.x));
    vec3 amber=vec3(0.73,0.238,0.038)*fire*broken*uFire;
    col=mix(col,col*vec3(0.46,0.61,0.79)+0.14*sky,wet);
    col+=wet*amber*0.38*cut(0.12,ripple.x+brush);
    col*=1.-0.49*bank;
    col=mix(col,col*0.25+sky*(1.-0.83*fire)+amber,pool);
    col+=(0.55*sky+0.29*amber)*lip*glints;
  }
  float fog=smoothstep(3.4,9.0+uDay*5.,length(p));
  col=mix(col,uHorizon,fog);
  col+=vec3(0.003,0.021,0.045)*uWeather.y*smoothstep(3.,6.6,d)*(1.-smoothstep(7.,15.,d))*(0.7+brush);
  col += replyLight(vW, vec3(0.0,1.0,0.0), 0.0);
  // live embers in the ash
  vec4 e = cell(p, 11.0, 7.0, 0.05, 0.12);
  float em = disc(e.x, px)*step(e.y, 0.16)*(1.0 - smoothstep(1.0, 1.9, d))*(0.5 + 0.5*sin(uTime*(1.1 + e.y*6.0) + e.y*50.0));
  col += rgb(0xff6a1c)*em*1.4;
  o = vec4(col, 1.0); oG = vec4(rgb(0xff6a1c)*em, 0.0);
}"#
    )
}

// Same screen-door pattern on the coat and ink so the depth buffer sees
// through both layers when the viewer orbits directly behind the camper.
const CUTAWAY: &str = r#"
uniform float uCutaway, uOpacity;
vec4 visitorColor(vec3 col, float dusk){
  return uOpacity > 0. ? vec4(col,uOpacity) : fadeGuest(col,dusk);
}
void cutaway(){
  if (uCutaway > 0. && fract(52.982 * fract(dot(floor(gl_FragCoord.xy),vec2(0.06711,0.00584)))) < uCutaway) discard;
}
"#;

/// The camper's jacket, double-striped cuff and hands. Painted warmth on the
/// knuckles travels with the fingers as they uncurl toward the fire.
pub fn camper_fs() -> String {
    format!("{HEAD}{COMMON}{LIGHTS}{WARM}{SHADOW}{FADE}{CUTAWAY}{}", r#"
uniform float uPart, uWarmth;
uniform sampler2D uPaint;
in vec3 vW; in vec3 vN; in vec2 vUv; in vec3 vL;
in vec3 vTint;
void main(){
  vec3 n = normalize(vN), eye = normalize(uCam - vW);
  vec3 toFire = uFirePos - vW;
  float dist = length(toFire);
  vec3 l = normalize(toFire);
  float grain = texture(uPaint, vL.xz*0.69 + vL.y*0.24).g - 0.5;
  float reach = clamp(1.32 - dist/5.5, 0., 1.);
  float light = reach*(0.19 + 0.8*max(0., dot(n, l) + 0.13))*uFire;
  float moon = smoothstep(0.22, 0.29, dot(n,uKeyDir) + 0.12*grain)*castShadow(vW,n)*walkShadow(vW,n);
  float rim = cut(0.68, 1.0 - dot(n, eye) + 0.065*grain) * reach;
  vec3 col;
  if (uPart < 1.5) {
    bool nail = uPart > 0.5;
    vec3 base = nail ? rgb(0xffc1a6) : mix(rgb(0xf3aa79), rgb(0xe98154), vUv.x*0.65);
    // Warm reflected light under the fingers and a cool wash on the backs.
    float g = light + reach*(0.13 + 0.23*uWarmth) + 0.042*grain;
    col = mix(rgb(0x572938), rgb(0x99504b), cut(0.135, g));
    col = mix(col, rgb(0xbf6350), cut(0.25, g));
    col = mix(col, base*vec3(1.0,0.70,0.65), cut(0.38, g));
    col = mix(col, base*vec3(1.25,1.04,0.83), cut(0.62, g));
    col = mix(col, rgb(0xffd48a), cut(0.89, g));
    col += vec3(0.035, 0.026, 0.060)*moon;
    col = daylight(col, base, moon*0.55);
    if (nail) {
      col += vec3(0.15,0.075,0.044)*(0.5 + 0.5*cut(0.76, vUv.y));
      col += vec3(0.32,0.24,0.11)*cut(0.975, dot(n,normalize(eye+l)));
    } else {
      col *= 1.0 - 0.39*vUv.y;
      if (uOpacity >= 0.) {
        // Keep the knuckles and curled finger edges legible against the glow.
        vec3 fill = base * (vec3(.58,.32,.37)+vec3(.60,.56,.43)*smoothstep(-.75,.63,dot(n,l)));
        col = mix(col,fill,.56);
        col += vec3(0.10,0.037,0.004)*uWarmth*cut(0.53, vUv.x);
      }
    }
    col = mix(col, rgb(0xffba66), rim*0.66);
  } else if (uPart >= 8.5) {
    // Brass, wool, trousers and boots.
    const int palette[4] = int[4](0xf1bc78, 0xcb3646, 0x494667, 0x493243);
    vec3 base = rgb(palette[clamp(int(uPart)-9,0,3)]);
    float g = light + 0.075*reach + 0.018*grain;
    col = base*mix(vec3(0.22,0.17,0.36), vec3(0.52,0.56,0.78), moon);
    col = daylight(warmed(col, base, g), base, moon);
    if (uPart == 13.) {
      // Fill under the brows and use a broad terminator across the cheek.
      float fire = smoothstep(-.34,.83,dot(n,l));
      float sky = smoothstep(-.38,.72,n.y);
      col = vTint * (vec3(.55,.32,.43) + sky*vec3(.32,.30,.33)
                  + fire*vec3(.66,.49,.24) + uWarmth*vec3(.10,.022,.0));
      col += pow(max(dot(n,normalize(l+eye)),0.),32.)*vec3(.095,.048,.024);
      col = mix(col, vTint*(.73+.52*sky+.16*fire), .65*uDay);
      col *= mix(vec3(1.), vec3(.61,.43,.51), vUv.x);
    } else if (uPart == 14.) {
      // Pearl white on the crown, lavender in the shadowed underlayers.
      float sky = .54*dot(n,normalize(vec3(-.4,1.,.38))) + .28*vL.y + .44;
      float sheen = smoothstep(-.40,.84,sky);
      float strand = sin(37.699*vUv.x+1.3*sin(vL.y*3.));
      col = mix(rgb(0x696181),rgb(0xedebfb),sheen);
      col *= .91 + .058*strand + .035*grain + .065*cut(.62,sky);
      col += vec3(.31,.166,.059)*smoothstep(-.18,.78,dot(n,l));
      float glint = (vL.y-.25+.07*sin(7.*vL.x+3.*vL.z));
      col += vec3(.23,.21,.18)*exp(-140.*glint*glint)*(.65+.35*strand);
      col *= vTint;
      col += vec3(.10,.12,.18)*pow(max(0.,1.-abs(dot(n,eye))),3.);
    } else if (uPart == 15.) {
      col = rgb(0x30182b);
    } else if (uPart == 16.) {
      col = rgb(0x674857);
    } else if (uPart == 17. || uPart == 19. || uPart == 9.) {
      base = uPart == 19. ? rgb(0x27bcbe) : rgb(0xffc45a);
      col = base*(.48+.94*smoothstep(-.15,.86,dot(n,l))) +
            vec3(1.,.85,.63)*pow(max(0.,dot(n,normalize(l+eye))),12.);
    } else if (uPart == 18.) {
      col = vTint;
    }
    if (uPart < 15.) col = mix(col, rgb(0xffb36a), rim*max(dot(n,l)+0.16,0.0)*0.74);
  } else {
    bool jacket = uPart < 2.5 || uPart >= 5.5;
    vec3 base = jacket ? rgb(0x30625f) : uPart < 3.5 ? rgb(0x383139) :
                uPart < 4.5 ? rgb(0xe5b674) : rgb(0x271c29);
    float fleck = snoise(vec3(vL*9.0));
    base *= 1.0 + 0.13*grain + 0.08*fleck;
    col = base*mix(vec3(0.10,0.085,0.22),vec3(0.30,0.32,0.51),moon);
    col = warmed(col, base, light + 0.09*grain + 0.085*reach);
    col = daylight(col, base, moon);
    if (jacket) {
      float crease = snoise(vec3(8.0*vUv.x, vUv.y*2.8, 1.2)) + 0.09*fleck;
      col *= 1.0 - 0.25*hair(crease, 0.1, 0.035)*cut(0.05,grain);
      col *= 1.0 - 0.4*hair(vUv.y,0.39,0.012);
      if (uPart == 7. && vUv.x > 1.5) {
        vec2 p = abs(vUv-vec2(3.,0.));
        float star = 1.-cut(.72, min(p.x+2.8*p.y, p.y+2.8*p.x));
        float trim = max(star,hair(length(p),.86,.066));
        col = mix(rgb(0x142e3a),rgb(0xf9ba62)*(.73+.4*moon),trim);
      }
    } else if (uPart < 3.5) {
      col *= 0.86 + 0.14*cos(vUv.x*188.496);
    }
    col = mix(col, rgb(0xff9c48), rim*max(dot(n,l)+0.18,0.0)*0.76);
  }
  cutaway();
  o = vec4(col, uOpacity);
  oG = vec4(0.);
}"#)
}

/// A hiker's boot and what's above it. uPart: 0 leather, 1 sole, 2 lace, 3 brass, 4 wool, 5 cloth. Panels, seams and
/// stitches are drawn from the same lines visitors.py raises them along.
pub fn boot_fs() -> String {
    format!(
        "{HEAD}{COMMON}{LIGHTS}{WARM}{SHADOW}{FADE}{}",
        r#"
uniform float uPart, uOpacity; uniform sampler2D uPaint;
in vec3 vW; in vec3 vN; in vec2 vUv; in vec3 vL;
float swing(float z){ return -0.075*smoothstep(0.25, 1.35, z) + 0.02*smoothstep(-0.2, 0.5, z); }
float rise(float z){ return 0.10*pow(smoothstep(0.70, 1.45, z), 1.4); }
float toeCap(vec3 p){ float k = min(abs(p.x - swing(p.z))/0.40, 1.0); return p.z - (0.86 + 0.13*(1.0 - k*k)); }
float rand(vec3 p){ return 0.315 + 0.13*smoothstep(0.55, 1.15, p.z) + 0.04*smoothstep(-0.3, -0.7, p.z) + 0.8*rise(p.z) - p.y; }
float counter(vec3 p){ return min(-0.24 - 0.34*(p.y - 0.55) - p.z, 0.98 - p.y); }
// two rows of thread beside a seam: d is the distance from it, s runs along it
float thread(float d, float s){
  float on = smoothstep(0.24, 0.30, abs(fract(s*17.0) - 0.5));
  return max(hair(d, 0.026, 0.0055), hair(d, 0.047, 0.0055))*on;
}
void main(){
  vec3 n = normalize(vN); if (!gl_FrontFacing) n = -n;
  vec3 v = normalize(uCam - vW), L = uFirePos + vec3(0.0, 0.35, 0.0) - vW; float fd = length(L); L /= fd;
  float n1 = snoise(vL*2.1 + 3.0), n2 = snoise(vL*8.0), n3 = snoise(vL*29.0);
  // long dry strokes: round the foot on leather, down the leg on cloth
  vec2 lay = uPart < 0.5 ? vec2(vUv.y*2.0, vUv.x*1.5) : uPart > 4.5 ? vec2(vL.y*0.42, vUv.x*2.0) : vL.xz*0.7;
  vec3 paint = texture(uPaint, lay).rgb; float br = paint.r - 0.5;
  vec3 base, ink = rgb(0x1d0d14); float line = 0.0, bump = 0.0, shine = 0.0, sew = 0.0; vec3 yarn = rgb(0xf1cf92);
  if (uPart < 0.5) {
    float t = vUv.x, a = vUv.y*6.28319, x = abs(vL.x - swing(vL.z)), front = step(0.0, cos(a));
    x = mix(0.66 - x, x, front);                              // keeps growing round the back, so nothing jumps
    float cap = toeCap(vL), cnt = counter(vL), rnd = rand(vL), open = (0.085 + 0.03*smoothstep(0.45, 0.95, t) - x);
    float stay = min(open + 0.13, (t - 0.372)*2.6);                     // the panel the eyelets are set in
    float pad = smoothstep(1.125, 1.145, vL.y)*step(open, 0.0) + step(1.0001, t);
    base = mix(rgb(0xb46a31), rgb(0xc0753a), cut(0.04, br + 0.05*n3));
    base = mix(base, base*1.12, cut(0.56, n3 + 0.5*br)*0.5);                                  // scuffed pale
    vec3 dark = mix(rgb(0x82461f), rgb(0x8f5028), cut(0.04, br + 0.05*n3));
    base = mix(base, dark, max(cut(0.0, cap), cut(0.0, cnt)));
    base = mix(base, dark*1.10, cut(0.0, stay));
    base = mix(base, mix(rgb(0x733827), rgb(0x7f4029), cut(0.0, br)), cut(0.0, open)*front*step(0.392, t));  // tongue
    base = mix(base, mix(rgb(0x55312f), rgb(0x5e3733), cut(0.06, br)), clamp(pad, 0.0, 1.0));                 // suede collar
    sew = max(thread(-cap, a*0.40), thread(-cnt, vL.y)*step(vL.y, 0.95));
    sew = max(sew, thread(0.055 - (open + 0.13), t*2.1)*front*step(0.40, t)*step(t, 0.93));
    sew *= (1.0 - cut(0.0, rnd))*(1.0 - clamp(pad, 0.0, 1.0));
    line = max(max(hair(cap, 0.0, 0.0075), hair(cnt, 0.0, 0.0075)), max(hair(stay, 0.0, 0.0065), hair(open, 0.0, 0.0085)*front*step(0.392, t)));
    line = max(line, hair(vL.y, 1.135, 0.009)*step(open, 0.0));
    line = max(line, hair(vL.y, 1.318, 0.008)*step(open, 0.0)*step(t, 1.0));
    // creases over the ball of the foot, pressed darker where they fold
    float fold = smoothstep(0.24, 0.29, t)*(1.0 - smoothstep(0.375, 0.41, t))*front;
    line = max(line, fold*cut(0.60, -sin(t*190.0 + 1.6*sin(a*2.0) + 0.8*sin(a*5.0)) + 0.5*n1)*0.55);
    line *= 1.0 - cut(0.0, rnd);
    vec3 gum = mix(rgb(0x33283a), rgb(0x43354a), cut(0.1, n2));
    base = mix(base, gum, cut(0.0, rnd)); line = max(line, hair(rnd, 0.0, 0.009));
    // dust climbs the toe and heel
    float dusty = cut(0.0, 0.40 + 0.10*smoothstep(0.7, 1.2, abs(vL.z - 0.25)) - vL.y + 0.45*br + 0.03*n3);
    base = mix(base, rgb(0xb58b68), dusty*0.40);
    bump = 0.10*n3; shine = 1.0 - clamp(pad, 0.0, 1.0);
  } else if (uPart < 1.5) {
    base = mix(rgb(0x2b2230), rgb(0x3a2e40), cut(0.0, n2));
    base = mix(base, mix(rgb(0xb98a56), rgb(0xd0a268), cut(0.0, n1 + 0.4*n2)), step(0.135, vUv.y)*step(vUv.y, 0.217));   // crepe midsole
    base = mix(base, rgb(0x5a3626), step(0.224, vUv.y));
    line = max(hair(vUv.y, 0.139, 0.010), hair(vUv.y, 0.220, 0.007));
    sew = step(0.236, vUv.y)*step(vUv.y, 0.258)*smoothstep(0.22, 0.28, abs(fract(vUv.x*13.0) - 0.5));
    base = mix(base, rgb(0x9a7358), cut(0.18, 0.13 - vUv.y + 0.16*n1 + 0.10*n2)*step(vUv.y, 0.128)*0.60);                 // caked with earth
  } else if (uPart < 2.5) {
    base = mix(rgb(0xc4321f), rgb(0xe04a2c), cut(0.0, n.y));
    base = mix(base, rgb(0xf4d9a4), step(0.72, fract(vUv.x*9.0 + 0.5*step(0.0, n.y)))*0.85);
  } else if (uPart < 3.5) {
    base = rgb(0xe8b04a); shine = 1.6;
  } else if (uPart < 4.5) {
    base = mix(rgb(0xd9ccb2), rgb(0xf0e6d0), cut(0.0, n1 + 0.3*n2));
    float y = vUv.y + 0.010*n1;
    base = mix(base, rgb(0xc23a2a), step(1.175, y)*step(y, 1.235));
    base = mix(base, rgb(0x3f5a78), step(1.095, y)*step(y, 1.130));
    line = cut(0.62, -cos(vUv.x*6.28319*33.0) + 0.35*n2)*0.50;                                // between the ribs
    bump = 0.5*cos(vUv.x*6.28319*33.0);
  } else {
    base = mix(rgb(0x66714a), rgb(0x717d51), cut(0.03, br));
    base = mix(base, base*0.80, cut(0.17, br + 0.03*n3)*0.7);
    line = hair(vUv.y, 1.515, 0.010);
    // creases that run up from the hem and stop
    float fold = snoise(vec3(vUv.x*11.0 + 0.5*vL.y, vL.y*0.75, 4.0));
    line = max(line, hair(fold, 0.0, 0.050*smoothstep(0.25, 0.75, n1 + 0.25))*step(1.54, vUv.y)*0.7);
    sew = hair(vUv.y, 1.475, 0.006)*smoothstep(0.22, 0.28, abs(fract(vUv.x*42.0) - 0.5)); yarn = rgb(0xc9b67c);
  }

  // night blue from above, then the fire in steps, as on the stones
  float moon = walkShadow(vW, n)*castShadow(vW, n);
  float ndl = dot(n, uKeyDir) + 0.10*br + bump*0.06;
  float key = smoothstep(0.30, 0.34, ndl)*moon;
  vec3 col = base*mix(vec3(0.060, 0.050, 0.130), vec3(0.165, 0.150, 0.300), key);
  float reach = clamp(1.32 - fd/5.0, 0.0, 1.0);
  float g = reach*(0.10 + 0.95*clamp(dot(n, L)*0.85 + 0.15, 0.0, 1.0))*uFire + 0.10*br + 0.012*n1 + bump*0.04 + 0.5*handLight(vW);
  col = daylight(warmed(col, base, g), base, key);
  col = mix(col, ink*mix(0.6, 1.0, cut(0.29, g)), line);
  col = mix(col, col*0.45 + yarn*mix(vec3(0.05, 0.045, 0.10), vec3(0.80, 0.46, 0.26), smoothstep(0.18, 0.50, g)), sew*0.9);
  // polish on the leather: the fire in it, and a sliver of moon
  float sp = dot(n, normalize(L + v)) + 0.030*br;
  col = mix(col, rgb(0xffb765)*reach, cut(0.945, sp)*min(shine, 1.0)*0.55*uFire);
  col = mix(col, rgb(0xffe6b0)*reach, cut(0.982, sp)*min(shine, 1.0)*0.50);
  col = mix(col, rgb(0x9298c8), cut(0.975, dot(n, normalize(uKeyDir + v)) + 0.02*br)*moon*min(shine, 1.0)*0.40);
  float rim = cut(0.62, 1.0 - max(dot(n, v), 0.0) + 0.05*n1)*smoothstep(0.0, 0.5, dot(n.xz, L.xz));
  col = mix(col, rgb(0xff8a34)*uFire*reach, rim*0.60);
  o = vec4(col, uOpacity); oG = vec4(0.0);
}"#
    )
}

/// The raccoon. uPart: 0 head, 1 body, 2 arm, 3 hand, 4 tail, 5 ear, 6 nose, 7 eyes, 8 whiskers. Every marking is
/// drawn from the part's own coordinates, its edges torn along the lie of the fur.
pub fn fur_fs() -> String {
    format!(
        "{HEAD}{COMMON}{LIGHTS}{WARM}{SHADOW}{FADE}{}",
        r#"
uniform float uPart; uniform sampler2D uPaint;
uniform vec4 uEye;                             // how far open its left and right eyes are, and where they look
uniform vec4 uMien;                            // eyes wide, cross (minus: pleading), mouth open
uniform float uDim;                            // one fade for the entire raccoon, including its eyes
uniform vec3 uCoat;                            // what sets its fur apart from the rest of the family's
in vec3 vW; in vec3 vN; in vec2 vUv; in vec3 vL;
float seg(vec2 p, vec2 a, vec2 b){ vec2 pa = p - a, ba = b - a; return length(pa - ba*clamp(dot(pa, ba)/dot(ba, ba), 0.0, 1.0)); }
void main(){
  vec3 n = normalize(vN); if (!gl_FrontFacing) n = -n;
  vec3 v = normalize(uCam - vW), L = uFirePos + vec3(0.0, 0.35, 0.0) - vW; float fd = length(L); L /= fd;
  vec3 q = vec3(abs(vL.x), vL.yz);
  // which way the hair lies: back from the nose, down the body, along a limb
  vec3 h = q - vec3(0.0, -0.045, 0.10);
  vec2 lay = uPart < 0.5 ? vec2(atan(length(h.xy), h.z)*0.55, atan(h.x, h.y)*1.15)
           : uPart < 1.5 ? vec2(vL.y*0.55, atan(q.x, vL.z)*0.85)
           : uPart < 4.5 && abs(uPart - 3.0) > 0.5 ? vec2(vL.z*0.95, vUv.y*(uPart > 3.5 ? 2.0 : 1.0)) : vUv*0.5;
  vec3 paint = texture(uPaint, lay).rgb, fine = texture(uPaint, lay*vec2(2.0, 2.3) + 0.37).rgb;
  float br = paint.r - 0.5, hr = fine.r - 0.5, torn = br*0.75 + hr*0.55;
  float n1 = snoise(vL*4.0 + 2.0);
  vec3 grey = mix(rgb(0x857d8c), rgb(0x9a92a0), cut(0.03, br)), slate = mix(rgb(0x59505f), rgb(0x675d6c), cut(0.03, br));
  vec3 cream = mix(rgb(0xe3d5bd), rgb(0xf6ecd8), cut(-0.02, br)), sable = mix(rgb(0x2b212e), rgb(0x3d3040), cut(0.09, br));
  vec3 base = grey, ink = rgb(0x1d0d14); float line = 0.0, shine = 0.0, hair_ = 1.0, own = 0.0;

  if (uPart < 0.5) {
    float ruff = step(0.5, vUv.x)*step(vUv.x, 1.5);
    float j = torn*0.075;
    // the mask: round each eye, then down and out across the cheek
    float mask = min(length((q.xy - vec2(0.168, 0.016))*vec2(1.0, 1.22)) - 0.128, seg(q.xy, vec2(0.215, -0.030), vec2(0.420, -0.150)) - 0.076);
    float front = q.z - (0.02 - 0.25*q.x);
    base = mix(grey, slate, cut(0.0, 0.115 - q.x + j*1.4)*cut(0.10, q.y));                      // darker down the middle of the crown
    base = mix(base, cream, cut(0.0, 0.066 - mask + j)*cut(0.0, front + j));                    // pale brows and cheeks
    base = mix(base, cream, cut(-0.02, 0.10 - q.y - 0.9*(0.40 - q.x) + j)*cut(-0.10, front + j));
    base = mix(base, mix(cream, grey, cut(0.60, vUv.y + torn*0.3)), ruff);
    base = mix(base, cream, cut(0.0, q.z - 0.300 - 0.35*max(q.y + 0.02, 0.0) + j*0.5)*cut(0.0, -0.005 - q.y + 0.5*j));   // muzzle
    base = mix(base, sable, cut(0.0, j - mask)*cut(0.0, front + 0.03 + j)*(1.0 - ruff));
    base = mix(base, sable, ruff*cut(0.0, 0.034 - abs(vL.y + 0.150 + 0.35*(q.x - 0.40)) + j*0.6)*cut(0.36, q.x)*cut(vUv.y + torn*0.4, 0.55));
    // a dark blaze from the brow to the nose
    base = mix(base, sable, cut(0.0, 0.046 - 0.045*smoothstep(0.30, 0.50, q.z)*0.4 + 0.030*smoothstep(0.24, 0.08, q.z) - q.x + 0.35*j)*cut(-0.030, q.y)*cut(0.02, q.z)*step(vUv.x, 0.5));
    // the lips, and the line up to the nose
    float lip = q.y + 0.172 - 0.60*q.x*q.x - 0.020*cos(q.x*30.0)*smoothstep(0.10, 0.0, q.x), low = step(0.26, q.z)*step(n.y, 0.35);
    float gape = uMien.z, maw = length((q.xy - vec2(0.0, -0.186 - 0.020*gape))/vec2(0.050 + 0.018*gape, 0.012 + 0.052*gape));
    line = max(hair(lip, 0.0, 0.0050)*step(q.x, 0.125), hair(q.x, 0.0, 0.0040)*step(-0.160, q.y)*step(q.y, -0.100))*low;
    if (gape > 0.05) {
      float in_ = (1.0 - cut(1.0, maw))*low;
      base = mix(base, mix(rgb(0x4a1420), rgb(0xd8705e), cut(0.0, -0.205 - 0.030*gape - q.y)), in_); hair_ *= 1.0 - in_;
      line = max(line*(1.0 - in_), hair(maw, 1.0, 0.10)*low);
    }
    float pad = length(vec2(fract(q.y*26.0 + 0.5*step(0.5, fract(q.z*13.0))) - 0.5, fract(q.z*26.0) - 0.5));              // whisker spots
    line = max(line, (1.0 - cut(0.17, pad))*step(0.36, q.z)*step(q.z, 0.49)*step(q.y, -0.105)*step(-0.165, q.y)*step(0.055, q.x)*0.7);
  } else if (uPart < 1.5) {
    float bib = 0.17 + 0.12*smoothstep(0.4, 1.0, vL.y) - q.x + torn*0.13;
    base = mix(grey, slate, cut(0.0, -vL.z - 0.10 + torn*0.25));                                                    // darker down its back
    base = mix(base, cream, cut(0.0, bib)*cut(0.05, vL.z)*0.9);
    if (vUv.x > 2.5) base = mix(cream, grey, cut(0.62, vUv.y + torn*0.4));
  } else if (uPart < 2.5) {
    base = mix(grey, slate, cut(0.0, vL.z - 0.52 + torn*0.45));
    base = mix(base, sable, cut(0.0, vL.z - 0.86 + torn*0.18));
  } else if (uPart < 3.5) {
    float claw = step(0.25, fract(vUv.x))*step(0.9, vUv.x);
    base = mix(rgb(0x2c222f), rgb(0x43364a), cut(0.05, n1*0.4 + 0.3*n.y));
    base = mix(base, rgb(0xcdbca6), claw); shine = 0.8; hair_ = 0.0;
    if (vUv.x > 0.5 && claw < 0.5) line = hair(vUv.y, 0.38, 0.016)*0.5 + hair(vUv.y, 0.68, 0.016)*0.5;             // knuckles
  } else if (uPart < 4.5) {
    float ring = vL.z*5.6 + 0.30 + torn*0.42;
    base = mix(cream*vec3(0.80, 0.76, 0.76), sable, cut(0.0, abs(fract(ring) - 0.5) - 0.24));
    base = mix(base, sable, cut(0.86, vL.z + torn*0.08));
  } else if (uPart < 5.5) {
    float inside = step(5.0, vUv.x), u = vUv.x - 10.0*inside, rim = max(abs(u), vUv.y) + torn*0.16;
    base = mix(grey, mix(rgb(0x4a3a47), rgb(0x5a4854), cut(0.0, br)), inside);
    base = mix(base, slate, inside*cut(0.0, 0.35 - abs(u) + torn*0.5)*cut(vUv.y, 0.65));
    base = mix(base, cream, cut(0.80 - 0.06*inside, rim)*cut(0.12, vUv.y));
  } else if (uPart < 6.5) {
    base = mix(rgb(0x140d16), rgb(0x2a1f2c), cut(0.25, n.y)); shine = 1.0; hair_ = 0.0;
  } else if (uPart < 7.5) {
    // a dark amber eye that nearly fills the socket; white shows round it when something frightens it
    float side = sign(vUv.x), open = side > 0.0 ? uEye.x : uEye.y; vec2 e = vec2(vUv.x - 3.0*side, vUv.y), g = uEye.zw;
    float wide = uMien.x, R = mix(0.86, 0.60, wide), r = length(e - g*(1.0 + 0.4*wide)), px = fwidth(e.x) + 1e-4;
    base = rgb(0xfdf1dc);
    vec3 iris = mix(rgb(0x7a3a12), rgb(0xd98a2a), cut(-0.10, g.y - e.y + 0.25*(r/R)));
    base = mix(base, rgb(0x2a1418), 1.0 - smoothstep(R - px, R + px, r));
    base = mix(base, iris, 1.0 - smoothstep(R*0.90 - px, R*0.90 + px, r));
    float P = R*mix(0.62, 0.40, wide);
    base = mix(base, rgb(0x160b12), 1.0 - smoothstep(P - px, P + px, r));
    vec2 gl = e - g*0.6;
    float big = 1.0 - smoothstep(0.215 - px, 0.215 + px, length(gl - vec2(-0.26, 0.34))), small = 1.0 - smoothstep(0.10 - px, 0.10 + px, length(gl - vec2(0.26, -0.24)));
    base = mix(base, rgb(0xfffdf4), max(big, small));
    // lids: the upper comes down, tipped by its mood; the lower rises a little to meet it
    float cross_ = uMien.y, top = mix(-0.55, 1.12, open) - cross_*0.42*(0.35 - e.x*side), bot = mix(-0.45, -1.10, smoothstep(0.0, 0.75, open)) + 0.16*max(cross_, 0.0);
    top -= 0.20*e.x*e.x*(1.0 - open);
    float lid = max(e.y - top, bot + 0.25*e.x*e.x - e.y), shut = smoothstep(-px, px, lid);
    own = 1.0 - shut;
    float lash = (1.0 - smoothstep(0.050 - px, 0.050 + px, abs(e.y - top)))*step(length(e), 0.99);
    base = mix(base, sable, shut); line = max(lash, 0.0); hair_ = 0.0; shine = 0.0;
  } else {
    base = rgb(0xf3eadb); hair_ = 0.0;
  }
  base *= mix(vec3(1.0), uCoat, hair_);
  // single hairs, drawn here and there with the lie of it
  base = mix(base, base*0.66, cut(0.21, hr)*hair_*0.75);
  base = mix(base, base*1.16, cut(0.23, -hr)*hair_*0.7);

  float moon = walkShadow(vW, n)*castShadow(vW, n);
  float ndl = dot(n, uKeyDir) + 0.12*torn;
  float key = smoothstep(0.30, 0.34, ndl)*moon;
  vec3 col = base*mix(vec3(0.060, 0.050, 0.130), vec3(0.175, 0.160, 0.310), key);
  float reach = clamp(1.36 - fd/4.6, 0.0, 1.0);
  // Outside the firelight the mask and eyes share the same cool light.
  float close = smoothstep(0.0, 0.45, reach);
  col += base*vec3(0.045, 0.055, 0.095)*(1.0 - close);
  float g = reach*(0.12 + 0.95*clamp(dot(n, L)*0.85 + 0.17, 0.0, 1.0))*uFire + 0.10*torn + 0.5*handLight(vW);
  col = daylight(warmed(col, base, g), base, key);
  col = mix(col, base*mix(vec3(0.42, 0.34, 0.44), vec3(1.10, 0.86, 0.62), clamp(reach*1.15, 0.0, 1.0)), own*close);
  col = mix(col, ink*mix(0.6, 1.0, cut(0.29, g)), line);
  float sp = dot(n, normalize(L + v)) + 0.02*n1;
  col = mix(col, rgb(0xffb765)*reach, cut(0.930, sp)*shine*0.55*uFire);
  col = mix(col, rgb(0xffeac0)*reach, cut(0.980, sp)*shine*0.70);
  float rim = cut(0.60, 1.0 - max(dot(n, v), 0.0) + 0.10*torn)*smoothstep(0.0, 0.5, dot(n.xz, L.xz))*(1.0 - own);
  col = mix(col, rgb(0xff8a34)*uFire*reach, rim*0.65);
  o = fadeGuest(col, uDim);
  oG = vec4(0.0);
}"#
    )
}

/// Dust: scalloped billows in flat tones, bright toward the fire, eaten away as they thin.
pub fn dust_vs() -> String {
    format!(
        "{HEAD}{}",
        r#"
layout(location=0) in vec4 aAt; layout(location=1) in vec4 aIs;
uniform mat4 uView; uniform mat4 uProj; uniform float uFire;
out vec2 vQ; out vec2 vIs; out vec3 vSun; out vec2 vFar; out float vZ; out float vSize;
void main(){
  vec4 at = uView*vec4(aAt.xyz, 1.0);
  vQ = aIs.xy; vIs = aIs.zw; vSize = aAt.w;
  vec3 fire = (uView*vec4(0.0, 0.3, 0.1, 1.0)).xyz - at.xyz;
  vSun = normalize(vec3(fire.xy, max(fire.z, 0.0)*0.6 + 0.4));
  float d = length(aAt.xz);
  vFar = vec2(clamp(1.30 - d/5.2, 0.0, 1.0)*uFire, smoothstep(3.6, 8.6, d));
  at.xy += aIs.xy*aAt.w; vZ = -at.z;
  gl_Position = uProj*at;
}"#
    )
}

pub fn dust_fs() -> String {
    format!(
        "{HEAD}{COMMON}{}",
        r#"
uniform highp sampler2D uDepth; uniform sampler2D uPaint; uniform vec2 uNF; uniform float uTime;
uniform vec3 uHorizon; uniform float uDay;
in vec2 vQ; in vec2 vIs; in vec3 vSun; in vec2 vFar; in float vZ; in float vSize;
layout(location=0) out vec4 o; layout(location=1) out vec4 oG;
float lin(float d){ return 2.0*uNF.x*uNF.y/(uNF.y + uNF.x - (2.0*d - 1.0)*(uNF.y - uNF.x)); }
void main(){
  float life = vIs.x, seed = vIs.y*6.283, px = fwidth(vQ.x) + 1e-4, eat = smoothstep(0.22, 1.0, life);
  vec2 q = vQ*1.02;
  // a handful of balls melted together
  float sum = 0.0, rim = 0.0; vec3 n = vec3(0.0);
  for (int i = 0; i < 7; i++) {
    float f = float(i), h = fract(sin(f*12.99 + seed*7.7)*43758.5), k = fract(h*57.3);
    float a = f*2.399 + seed + (h - 0.5)*0.7 + life*(h - 0.5)*1.4;
    vec2 c = i == 0 ? vec2(0.0) : vec2(cos(a), sin(a)*0.80)*mix(0.30, 0.50, k);
    float r = i == 0 ? 0.56 : mix(0.30, 0.46, h);
    vec2 d = (q - c)/r; float in_ = 1.0 - dot(d, d), w = exp(7.0*in_*r);
    n += w*vec3(d, sqrt(max(in_, 0.02))); sum += w; rim += w*(1.0 - length(d))*r;
  }
  n = normalize(n/sum + vec3(q, 0.0)*0.9); rim /= sum;
  vec3 t = texture(uPaint, q*0.20 + vec2(vIs.y*3.7, vIs.y*7.1) + life*vec2(0.05, -0.09)).rgb;
  vec3 t2 = texture(uPaint, q*0.55 + vec2(vIs.y*5.1, vIs.y*2.3) - life*vec2(0.04, 0.07)).rgb;
  float wisp = t.g*0.65 + t2.g*0.35;
  float body = rim + 0.14*(wisp - 0.5) - eat*1.1*max(wisp - 0.62 + 0.62*eat, 0.0);
  float cover = smoothstep(0.0, 0.13 + 0.24*eat, body);
  if (cover < 0.004) discard;
  float l = dot(n, vSun) + 0.45*(wisp - 0.5), w = 0.11;
  vec3 shade = mix(s2l(vec3(0.17, 0.13, 0.27)), s2l(vec3(0.42, 0.24, 0.27)), smoothstep(0.05, 0.6, vFar.x));
  vec3 mid = mix(s2l(vec3(0.22, 0.18, 0.33)), s2l(vec3(0.70, 0.42, 0.32)), smoothstep(0.05, 0.6, vFar.x));
  vec3 lit = mix(s2l(vec3(0.27, 0.23, 0.38)), s2l(vec3(0.97, 0.70, 0.45)), smoothstep(0.05, 0.7, vFar.x));
  vec3 col = mix(shade, mid, smoothstep(0.24 - w, 0.24 + w, l));
  col = mix(col, lit, smoothstep(0.74 - w, 0.74 + w, l));
  col = mix(col + uDay*vec3(0.26,0.19,0.10), uHorizon, vFar.y);
  float gap = lin(texelFetch(uDepth, ivec2(gl_FragCoord.xy), 0).r) - vZ + vSize*0.35;
  cover *= smoothstep(0.0, 0.16 + 0.25*vSize, gap)*mix(0.66, 0.30, eat)*(1.0 - 0.8*vFar.y);
  o = vec4(col, cover); oG = vec4(0.0);
}"#
    )
}

/// Eggshell, for the eggs that drop in at a refill.
pub fn shell_fs() -> String {
    format!(
        "{HEAD}{COMMON}{LIGHTS}{}",
        r#"
in vec3 vW; in vec3 vN; in vec2 vUv; in vec3 vL;
void main(){
  vec3 n = normalize(vN), v = normalize(uCam - vW);
  float ndl = dot(n, uKeyDir) + 0.03*snoise(vL*14.0);
  vec3 col = mix(rgb(0xb98f8c), rgb(0xf6dfc2), cut(0.12, ndl));
  col = mix(col, rgb(0xfff3dd), cut(0.72, ndl));
  col = mix(col, rgb(0xff9a4a), cut(0.35, -n.y + 0.3*(1.0 - dot(n, v)))*0.7);
  col = mix(col, col*0.80, cut(0.62, snoise(vL*46.0))*0.7);
  col = mix(col, vec3(1.05), cut(0.965, dot(n, normalize(uKeyDir + v))));
  o = vec4(col, 1.0); oG = vec4(0.0);
}"#
    )
}

/// Inverted-hull ink. The pen presses and lifts, and is redrawn a few times a second.
pub fn hull_vs() -> String {
    format!(
        "{HEAD}{DEFORM}{}",
        r#"
uniform mat4 uModel; uniform mat4 uView; uniform mat4 uProj; uniform mat3 uNrmMV;
uniform float uWidth; uniform vec2 uRes; uniform vec3 uSmear; uniform sampler2D uPaint;
out vec3 vW; out vec3 vL;
void main(){
  vec3 p = aPos, n = aNrm; deform(p, n); vL = aPos;
  vec4 wp = uModel * vec4(p, 1.0);
  if (dot(uSmear, uSmear) > 1e-6) wp.xyz -= uSmear*smoothstep(-0.1, 1.0, -dot(normalize(mat3(uModel)*n), normalize(uSmear)));
  vW = wp.xyz;
  vec4 clip = uProj * uView * wp;
  vec2 d = (uProj * vec4(normalize(uNrmMV * n), 0.0)).xy * uRes;
  float l = length(d);
  float pen = textureLod(uPaint, aPos.xz*0.83 + aPos.y*0.31 + floor(uTime*4.0)*0.37, 0.0).g;
  clip.xy += (l > 1e-5 ? d/l : vec2(0.0)) * uWidth*(0.40 + 1.2*pen) * 2.0 / uRes * clip.w;
  gl_Position = clip;
}"#
    )
}

pub fn hull_fs() -> String {
    format!(
        "{HEAD}uniform vec3 uHorizon; uniform float uDay;\n{FADE}{CUTAWAY}{BITE}{}",
        r#"
in vec3 vW; in vec3 vL;
uniform vec3 uCol; uniform float uDusk;
layout(location=0) out vec4 o; layout(location=1) out vec4 oG;
void main(){
  cutaway();
  if (min(bitten(vW), gnawn(vL)) < 0.) discard;
  o = visitorColor(uCol, uDusk);
  oG = vec4(0.);
}"#
    )
}

pub fn depth_vs() -> String {
    format!(
        "{HEAD}{DEFORM}{}",
        r#"
uniform mat4 uModel; uniform mat4 uViewProj;
void main(){ vec3 p = aPos, n = aNrm; if (uDeform.x > 2.5) deform(p, n); gl_Position = uViewProj*uModel*vec4(p, 1.0); }"#
    )
}

pub fn depth_fs() -> String {
    format!("{HEAD}void main(){{}}")
}

/// The spirit's face, drawn in ink on the fire: plain round eyes with small dark pupils, soft tapered brows,
/// a small mouth that opens on tongue and teeth, and the marks a mood calls for.
/// q is in face units (about one body radius to 1), y up, and every curve is a function of x.
pub const FACE: &str = r#"
uniform vec4 uEyeA;    // openness l r, lower-lid push l r
uniform vec4 uEyeB;    // slant l r, size l r
uniform vec4 uIris;    // gaze x y, iris size, pupil size
uniform vec4 uMode;    // arc, spiral, shock, squeeze
uniform vec4 uBrow;    // angle, raise (l), angle, raise (r)
uniform vec4 uMouthA;  // width, smile, gape, roundness
uniform vec4 uMouthB;  // skew, wave, teeth, fang
uniform vec4 uMark;    // blush, sweat, vein, drool
uniform vec4 uMark2;   // sleeper's bubble, shine, spin, mumble phase
uniform vec3 uFaceT;   // tilt, offset x y
const vec2 EYE = vec2(0.285, 0.035);
const vec2 LIPS = vec2(0.0, -0.245);
float dSeg(vec2 p, vec2 a, vec2 b){ vec2 pa = p - a, ba = b - a; return length(pa - ba*clamp(dot(pa, ba)/dot(ba, ba), 0.0, 1.0)); }
float dTaper(vec2 p, vec2 a, vec2 b, float ra, float rb){ vec2 pa = p - a, ba = b - a; float h = clamp(dot(pa, ba)/dot(ba, ba), 0.0, 1.0); return length(pa - ba*h) - mix(ra, rb, h); }
vec2 rot2(vec2 v, float a){ float c = cos(a), s = sin(a); return vec2(c*v.x - s*v.y, s*v.x + c*v.y); }
float in1(float d, float aa){ return 1.0 - smoothstep(-aa, aa, d); }

struct Pen { vec3 col; float mask; };
void lay(inout Pen f, vec3 c, float a){ f.col = mix(f.col, c, a); f.mask = max(f.mask, a); }

// Plain round eyes: a white, a small dark pupil, and an ink line that carries the expression.
const vec2 WHITE = vec2(0.108, 0.132);
float eyeShape(vec2 e, float side, float open, float low, float slant){
  float x = e.x*side/WHITE.x;                               // -1 at the nose, 1 outside
  float lid = WHITE.y*(mix(-1.0, 1.35, open) + 0.42*slant*x*(1.0 - smoothstep(0.95, 1.05, open)*0.7));
  float cheek = WHITE.y*(-1.15 + 1.9*low*(1.0 - 0.45*x*x));
  float round = (length(e/WHITE) - 1.0)*mix(WHITE.x, WHITE.y, smoothstep(0.0, 1.0, abs(e.y)/(abs(e.x) + abs(e.y) + 1e-4)));
  return max(round, max(e.y - lid, cheek - e.y));
}
void eye(inout Pen f, vec2 q, float aa, float side){
  bool L = side < 0.0;
  float open = L ? uEyeA.x : uEyeA.y, low = L ? uEyeA.z : uEyeA.w, slant = L ? uEyeB.x : uEyeB.y, size = L ? uEyeB.z : uEyeB.w;
  vec2 e = (q - vec2(EYE.x*side, EYE.y))/size; aa /= size;
  if (abs(e.x) > 0.20 || abs(e.y) > 0.22) return;
  vec3 ink = s2l(vec3(0.17, 0.045, 0.040)), white = s2l(vec3(1.0, 0.985, 0.93)), shade = s2l(vec3(0.86, 0.78, 0.86));
  vec2 p = vec2(e.x*side, e.y); float x = p.x/0.112, ax = abs(x);
  if (uMode.x > 0.5 || (open < 0.14 && uMode.y + uMode.z + uMode.w < 0.5)) {   // ^ ^ happy, or u u asleep
    float up = uMode.x > 0.5 ? 1.0 : -0.62;
    float y = up*(0.080*(1.0 - pow(ax, 2.2)) - 0.040), k = up*0.176*pow(ax, 1.2)/0.112;
    lay(f, ink, in1(abs(e.y - y)/sqrt(1.0 + k*k) - 0.0135*(1.0 - 0.62*ax*ax), aa)*in1((ax - 1.0)*0.112, aa));
    return;
  }
  if (uMode.w > 0.5) {                                     // > <
    float d = min(dTaper(p, vec2(-0.078, 0.0), vec2(0.098, 0.070), 0.0145, 0.006), dTaper(p, vec2(-0.078, 0.0), vec2(0.098, -0.064), 0.0145, 0.005));
    lay(f, ink, in1(d, aa));
    return;
  }
  bool comic = uMode.y > 0.5 || uMode.z > 0.5;
  float d = comic ? eyeShape(e, side, 1.1, 0.0, 0.0) : eyeShape(e, side, open, low, slant);
  // one flat shadow under the lid, cut like a cel
  vec2 se = e + vec2(-0.010, 0.026);
  float ds = comic ? eyeShape(se, side, 1.1, 0.0, 0.0) : eyeShape(se, side, open, low, slant);
  vec3 c = mix(shade, white, in1(ds, aa));
  if (uMode.y > 0.5) {                                     // the world goes round
    float l = length(e/WHITE), a = atan(e.y, e.x)*side + uMark2.z, dl = abs(fract(l*2.6 - a/6.2831853) - 0.5)/2.6*WHITE.x;
    c = mix(c, ink, in1(dl - 0.0085, aa)*step(l, 0.95));
  } else {
    float sh = uMark2.y, pr = uMode.z > 0.5 ? 0.0165 : 0.0365*uIris.w*(1.0 + 0.62*sh);
    vec2 g = (e - uIris.xy)/vec2(1.0, 1.10);
    float pd = length(g) - pr;
    vec3 dark = mix(ink*0.55, s2l(vec3(0.42, 0.13, 0.05)), in1(length(g - vec2(0.0, -pr*1.05)) - pr*0.92, aa)*step(0.02, pr));
    c = mix(c, dark, in1(pd, aa));
    vec2 wob = sh*0.004*vec2(sin(uMark2.w*2.3), cos(uMark2.w*3.1));
    c = mix(c, vec3(1.0), in1(length(g - vec2(-0.36, 0.40)*pr - wob) - pr*0.30, aa));
    c = mix(c, vec3(1.0), in1(length(g - vec2(0.42, -0.40)*pr + wob) - pr*0.16, aa)*step(0.3, sh));
  }
  lay(f, c, in1(d, aa));
  float w = 0.0052 + 0.0050*smoothstep(-0.02, 0.11, e.y) + (comic ? 0.0 : 0.0045*(1.0 - smoothstep(0.70, 0.98, open))*smoothstep(-0.02, 0.05, e.y));
  lay(f, ink, in1(abs(d) - w, aa*1.1));
}

void brow(inout Pen f, vec2 q, float aa, float side){
  bool L = side < 0.0;
  float ang = L ? uBrow.x : uBrow.z, up = L ? uBrow.y : uBrow.w;
  vec2 p = q - vec2(EYE.x*side, EYE.y + 0.190 + up);
  p = rot2(vec2(p.x*side, p.y), -ang)/vec2(0.112, 1.0);    // x: -1 at the nose, 1 outside
  float arch = 0.026*(1.0 - p.x*p.x);
  float th = 0.017*pow(clamp(1.0 - (p.x + 1.0)*0.5, 0.0, 1.0), 0.55)*smoothstep(-1.10, -0.86, p.x) + 0.004;
  // it's a lick of flame: a second point breaks off the top
  float lick = 0.013*exp(-pow((p.x - 0.15)/0.20, 2.0))*step(p.x, 0.34);
  float d = max((p.y - arch) - th - lick, -(p.y - arch) - th*0.8);
  float a = in1(d, aa)*in1((abs(p.x) - 1.0)*0.112, aa);
  lay(f, s2l(vec3(0.66, 0.225, 0.045)), a);
}

void mouth(inout Pen f, vec2 q, float aa){
  vec3 ink = s2l(vec3(0.20, 0.045, 0.035));
  float W = 0.125*uMouthA.x, S = uMouthA.y, O = uMouthA.z, R = uMouthA.w;
  vec2 m = rot2(q - LIPS - vec2(0.030*uMouthB.x, 0.0), -0.16*uMouthB.x);
  if (abs(m.x) > W + 0.08 || m.y > 0.24 || m.y < -0.38) return;
  float x = m.x/W, c = clamp(x, -1.0, 1.0), bow = sqrt(max(1.0 - c*c, 0.0));
  float base = 0.055*S*(c*c - 0.40) + 0.014*uMouthB.y*sin(c*8.6 + uMark2.w) + 0.006*sin(c*3.0 + uMark2.w*0.7);
  float yt = base + O*0.080*bow*R, yb = base - O*mix(0.145*pow(bow, 1.15), 0.080*bow, R);
  float k = 0.110*S*c/W, sl = sqrt(1.0 + k*k);
  float ends = in1((abs(x) - 1.0)*W, aa);
  if (O > 0.05) {
    float in2 = in1((m.y - yt)/sl, aa)*in1(yb - m.y, aa)*ends;
    vec3 col = mix(s2l(vec3(0.56, 0.10, 0.08)), s2l(vec3(0.30, 0.03, 0.05)), smoothstep(-0.002, 0.002, m.y - mix(yb, yt, 0.55)));
    float hT = 0.052*min(O, 1.4) + 0.010;
    vec2 tq = (m - vec2(0.012, (base - O*mix(0.145, 0.080, R)) + 0.006))/vec2(W*0.62, hT);
    float tongue = in1((length(tq) - 1.0)*hT, aa);
    col = mix(col, s2l(vec3(0.96, 0.40, 0.33)), tongue);
    col = mix(col, s2l(vec3(1.0, 0.62, 0.52)), in1((length(tq - vec2(-0.25, 0.30)) - 0.30)*hT, aa)*tongue);
    col = mix(col, s2l(vec3(0.74, 0.20, 0.20)), in1(abs(tq.x - 0.05)*W*0.62 - 0.0022, aa)*tongue*step(tq.y, 0.72));
    float tooth = 0.024*uMouthB.z*pow(bow, 0.6);
    float dT = yt - m.y - tooth;
    col = mix(col, s2l(vec3(0.84, 0.72, 0.72)), in1(dT - 0.005, aa)*step(0.2, uMouthB.z));
    col = mix(col, s2l(vec3(1.0, 0.97, 0.90)), in1(dT, aa)*step(0.2, uMouthB.z));
    if (uMouthB.z > 1.5) {                                  // clenched: teeth all the way down, and the line they meet on
      float meet = mix(yb, yt, 0.50) + 0.004*sin(c*17.0);
      col = mix(s2l(vec3(1.0, 0.97, 0.90)), s2l(vec3(0.84, 0.74, 0.76)), smoothstep(-aa, aa, m.y - yt + 0.012));
      col = mix(col, ink, in1(abs(m.y - meet) - 0.0030, aa));
      col = mix(col, ink, in1(abs(fract(c*2.5 + 0.5) - 0.5)*W/2.5 - 0.0018, aa)*0.75);
    }
    lay(f, col, in2);
    lay(f, ink, in1(abs(m.y - yb) - (0.0050 + 0.0030*bow), aa*1.3)*ends*step(0.10, bow));
  }
  if (uMouthB.w > 0.3) {                                    // one little fang, over the lip line
    float at = 0.50*W*(uMouthB.x < 0.0 ? -1.0 : 1.0), fy = 0.055*S*(0.25 - 0.40) + O*0.080*0.866*R;
    vec2 g = m - vec2(at, fy);
    float h = 0.040, w = 0.019*(1.0 + g.y/h), d = max(abs(g.x + 0.12*g.y) - w, max(g.y, -h - g.y));
    lay(f, ink, in1(d - 0.0055, aa));
    lay(f, s2l(vec3(1.0, 0.97, 0.90)), in1(d, aa));
  }
  float w = 0.0080*(0.50 + 0.80*bow);
  lay(f, ink, in1(abs(m.y - yt)/sl - w, aa)*ends);
  for (int i = 0; i < 2; i++) {                             // the corners dig in
    float sd = i == 0 ? -1.0 : 1.0;
    vec2 cpt = vec2(W*sd, 0.055*S*0.60 + 0.014*uMouthB.y*sin(8.6*sd + uMark2.w));
    lay(f, ink, in1(dTaper(m, cpt, cpt + vec2(0.017*sd, 0.019*S - 0.004), 0.0062, 0.0008), aa)*step(R, 0.5));
  }
}

void marks(inout Pen f, vec2 q, float aa){
  vec3 ink = s2l(vec3(0.20, 0.045, 0.035)), water = s2l(vec3(0.86, 0.95, 1.0)), deep = s2l(vec3(0.42, 0.58, 0.86));
  // blush: a rosy glow high on his cheeks. It has no edge, and the fire still shows through it.
  vec2 ck = (vec2(abs(q.x), q.y) - vec2(0.400, -0.080))/vec2(0.115, 0.066);
  f.col = mix(f.col, s2l(vec3(1.0, 0.31, 0.16)), 0.74*uMark.x*exp(-dot(ck, ck)));
  if (uMark.y > 0.3) {                                      // sweat, beading and sliding down the temple
    float t = fract(uMark2.w*0.16), s = smoothstep(0.0, 0.18, t)*(1.0 - smoothstep(0.88, 1.0, t));
    vec2 p = (q - vec2(0.545, 0.215 - 0.17*t*t))/max(s, 0.05);
    float d = min(length(p) - 0.037, dTaper(p, vec2(0.0, 0.008), vec2(0.0, 0.092), 0.034, 0.0));
    lay(f, deep, in1(d - 0.0065, aa)*step(0.1, s));
    lay(f, water, in1(d, aa)*step(0.1, s));
    lay(f, vec3(1.0), in1(length(p - vec2(-0.012, 0.008)) - 0.010, aa)*step(0.1, s));
  }
  if (uMark.z > 0.3) {                                      // the popping vein
    vec2 p = abs(rot2(q - vec2(0.50, 0.255), 0.35))/(1.0 + 0.12*sin(uMark2.w*3.0));
    float d = abs(length(p - vec2(0.062)) - 0.044) - 0.0072;
    d = max(d, max(p.x, p.y) - 0.060);
    lay(f, s2l(vec3(0.76, 0.05, 0.05)), in1(d, aa));
  }
  if (uMark.w > 0.3) {                                      // drool
    float W = 0.125*uMouthA.x, len = 0.050 + 0.030*sin(uMark2.w*0.8);
    vec2 p = q - LIPS - vec2(-W*0.80, 0.020*uMouthA.y);
    float d = min(dTaper(p, vec2(0.0), vec2(-0.004, -len), 0.010, 0.013), length(p - vec2(-0.004, -len - 0.008)) - 0.019);
    lay(f, deep, in1(d - 0.0055, aa));
    lay(f, water, in1(d, aa));
    lay(f, vec3(1.0), in1(length(p - vec2(-0.010, -len - 0.004)) - 0.0055, aa));
  }
  if (uMark2.x > 0.3) {                                     // the sleeper's bubble breathes in and out
    float r = 0.060 + 0.055*(0.5 + 0.5*sin(uMark2.w*0.9));
    vec2 p = q - vec2(0.028 + r*0.75, -0.115 - r*0.45);
    float d = length(p) - r;
    f.col = mix(f.col, mix(f.col, s2l(vec3(0.80, 0.92, 1.0)), 0.55), in1(d, aa)); f.mask = max(f.mask, 0.8*in1(d, aa));
    lay(f, s2l(vec3(0.33, 0.45, 0.72)), in1(abs(d) - 0.0050, aa));
    lay(f, vec3(1.0), in1((length((rot2(p - r*vec2(-0.42, 0.42), 0.78))/vec2(0.30, 0.15)) - r)*0.15, aa));
    lay(f, vec3(1.0), in1(length(p - r*vec2(0.42, -0.42)) - r*0.09, aa));
  }
}

Pen drawFace(vec3 under, vec2 q0, float aa){
  Pen f = Pen(under, 0.0);
  vec2 q = rot2(q0 - uFaceT.yz - vec2(0.0, -0.08), -uFaceT.x) + vec2(0.0, -0.08);
  marks(f, q, aa);
  mouth(f, q, aa);
  eye(f, q, aa, -1.0); eye(f, q, aa, 1.0);
  brow(f, q, aa, -1.0); brow(f, q, aa, 1.0);
  return f;
}
"#;

/// Steam: silky threads that rise, swing wider and thin away.
pub fn steam_vs() -> String {
    format!(
        "{HEAD}{}",
        r#"
layout(location=0) in vec3 aPos; layout(location=2) in vec2 aUv;
uniform mat4 uViewProj; uniform vec3 uCenter; uniform vec3 uBreeze; uniform vec3 uRight; uniform vec3 uUp; uniform vec2 uSize;
out vec2 vUv;
void main(){
  vUv = aUv;
  vec3 wp = uCenter + uBreeze*aPos.y*uSize.y + uRight*aPos.x*uSize.x + uUp*aPos.y*uSize.y;
  gl_Position = uViewProj * vec4(wp, 1.0);
}"#
    )
}

pub fn steam_fs() -> String {
    format!(
        "{HEAD}{COMMON}{}",
        r#"
uniform float uTime; uniform float uSeed; uniform float uOpacity; uniform float uAspect;
in vec2 vUv; layout(location=0) out vec4 o; layout(location=1) out vec4 oG;
void main(){
  vec2 p = vec2((vUv.x - 0.5)*uAspect, vUv.y);
  float t = uTime*0.42, y = vUv.y, a = 0.0, ph = uSeed*4.0;
  // threads that swing wider, spread and thin out as they climb, folding over each other like silk
  float swing = (0.02 + 0.15*y)*sin(y*5.6 - t*3.0 + ph) + 0.03*y*sin(y*13.0 - t*5.2 + ph);
  for (int i = 0; i < 3; i++) {
    float fi = float(i), n = snoise(vec3(y*1.7 - t*1.3 + fi*3.0, ph + fi, t*0.35));
    float c = swing + (fi - 1.0)*(0.018 + 0.10*y) + 0.07*y*n, w = 0.010 + 0.075*y;
    float d = (p.x - c)/w, side = i == 1 ? 1.0 : -1.0;
    a += exp(-d*d*(d*side > 0.0 ? 2.2 : 0.55))*(0.55 + 0.45*n)*(1.0 - 0.25*fi);   // one edge crisp, one feathered
  }
  a *= smoothstep(0.02, 0.20, y)*(1.0 - smoothstep(0.45, 0.95, y));
  // a wide swing thins away before the side of the quad can cut it
  a *= 1.0 - smoothstep(0.30, 0.49, abs(vUv.x - 0.5));
  // warm where the fire lights it from below, moonlit above
  vec3 c = mix(s2l(vec3(1.0, 0.80, 0.62)), s2l(vec3(0.72, 0.74, 0.90)), smoothstep(0.10, 0.60, y));
  o = vec4(c, clamp(a, 0.0, 1.0)*uOpacity);
  oG = vec4(0.0);
}"#
    )
}

/// Point sprites, drawn as shapes rather than soft dots: 0 embers (little lozenges), 1 fat spitting,
/// 2 poke burst and 1 both four-point stars, 3 grease beads on the bacon.
pub fn points_vs() -> String {
    format!(
        "{HEAD}{}",
        r#"
layout(location=0) in vec4 aA; layout(location=1) in vec4 aB;
uniform mat4 uModel; uniform mat4 uView; uniform mat4 uProj;
uniform float uTime; uniform float uScale; uniform float uMode; uniform float uBurst; uniform float uHeat; uniform vec3 uOnS;
out float vLife; out float vAlpha; out float vSpin;
void main(){
  vec3 p; float life = 0.0; float size = 0.0; vAlpha = 1.0; vSpin = aB.z;
  if (uMode < 0.5) {
    life = fract(uTime*aB.x*0.5 + aA.w);
    // carried up on the hot air, wandering more as it cools
    float w = life*life*0.45 + 0.05;
    p = aA.xyz*vec3(1.0 - 0.25*life, 1.0, 1.0 - 0.25*life) + vec3(sin(life*9.0 + aB.z)*w, (life + 0.6*life*(1.0 - life))*aB.y, cos(life*7.0 + aB.z*2.0)*w);
    size = 0.085*(1.0 - 0.7*life)*(0.4 + fract(aB.z*7.0));
    vAlpha = smoothstep(0.0, 0.06, life)*(1.0 - smoothstep(0.7, 1.0, life))*(0.65 + 0.35*sin(uTime*(17.0 + aB.z*3.0) + aB.z*9.0));
    vSpin = 1.571 + cos(life*9.0 + aB.z)*w*2.2;
  } else if (uMode < 1.5) {
    life = fract(uTime/aB.x + aA.w);
    float k = life/0.3;
    p = aA.xyz + vec3(aB.z*k, aB.y*4.0*k*(1.0 - k), aB.w*k);
    size = (k < 1.0 ? 0.040 : 0.0)*uHeat*(1.0 - 0.6*k);
  } else if (uMode < 2.5) {
    float age = uTime - uBurst;
    life = clamp(age/(0.7 + aB.x*1.5), 0.0, 1.0);
    vec3 v = vec3(cos(aB.z)*aB.y*0.55, 2.1 + aB.y*0.8, sin(aB.z)*aB.y*0.45);
    p = aA.xyz + v*age + vec3(0.0, -2.3, 0.0)*age*age*0.5;
    size = (age >= 0.0 && age < 2.5) ? 0.090*(1.0 - life) : 0.0;
    vSpin = aB.z + life*4.0;
  } else {
    life = fract(uTime/aB.x + aA.w);
    float s = life < 0.4 ? sin(life/0.4*3.14159) : 0.0;
    p = aA.xyz;
    vAlpha = uOnS[int(aB.z)];
    size = s*aB.y*vAlpha;
  }
  vLife = life;
  vec4 mv = uView*uModel*vec4(p, 1.0);
  gl_PointSize = size*uScale/max(-mv.z, 0.1);
  // Zero-size points can still rasterize a pixel on WebGL.
  gl_Position = size > 0.0 ? uProj*mv : vec4(2.0, 2.0, 2.0, 1.0);
}"#
    )
}

pub fn points_fs() -> String {
    format!(
        "{HEAD}{}",
        r#"
uniform float uMode;
in float vLife; in float vAlpha; in float vSpin; layout(location=0) out vec4 o; layout(location=1) out vec4 oG;
void main(){
  vec2 c = gl_PointCoord - 0.5; float d = length(c);
  if (uMode > 2.5) {
    float body = 1.0 - smoothstep(0.42, 0.5, d);
    if (body < 0.01) discard;
    float rim = smoothstep(0.34, 0.40, d);
    float hi = 1.0 - smoothstep(0.10, 0.15, length(c - vec2(-0.14, -0.14)));
    vec3 col = mix(vec3(0.95, 0.60, 0.30), vec3(0.24, 0.06, 0.03), rim);
    col = mix(col, vec3(1.0, 0.97, 0.88), hi);
    o = vec4(col, body*vAlpha);
    oG = vec4(0.0);
  } else {
    float a;
    if (uMode < 0.5) {
      float cs = cos(vSpin), sn = sin(vSpin); vec2 r = vec2(cs*c.x - sn*c.y, sn*c.x + cs*c.y);
      a = exp(-dot(r*vec2(5.0, 13.0), r*vec2(5.0, 13.0))*1.6)*1.5 + 0.25*exp(-dot(c, c)*26.0);
    } else {
      vec2 s = sqrt(abs(c) + 1e-4);
      a = 1.0 - smoothstep(0.62, 0.72, s.x + s.y);
    }
    a *= vAlpha;
    vec3 col = mix(vec3(1.0, 0.88, 0.55), vec3(1.0, 0.24, 0.04), smoothstep(0.15, 0.85, vLife));
    o = vec4(col*a, a);
    oG = vec4(col*a, 0.0);
  }
}"#
    )
}

pub fn fullscreen_vs() -> String {
    format!(
        "{HEAD}{}",
        r#"
out vec2 vUv;
void main(){ vec2 p = vec2(float((gl_VertexID << 1) & 2), float(gl_VertexID & 2)); vUv = p; gl_Position = vec4(p*2.0 - 1.0, 0.0, 1.0); }"#
    )
}

pub fn bright_fs() -> String {
    format!(
        "{HEAD}{}",
        r#"
uniform sampler2D uTex; in vec2 vUv; out vec4 o;
void main(){ o = vec4(texture(uTex, vUv).rgb, 1.0); }"#
    )
}

pub fn blur_fs() -> String {
    format!(
        "{HEAD}{}",
        r#"
uniform sampler2D uTex; uniform vec2 uDir; in vec2 vUv; out vec4 o;
void main(){
  float w[5] = float[5](0.227027, 0.1945946, 0.1216216, 0.054054, 0.016216);
  vec3 c = texture(uTex, vUv).rgb*w[0];
  for (int i = 1; i < 5; i++) {
    c += texture(uTex, vUv + uDir*float(i)).rgb*w[i];
    c += texture(uTex, vUv - uDir*float(i)).rgb*w[i];
  }
  o = vec4(c, 1.0);
}"#
    )
}

/// The print: light bleeding red round the brightest cels, a film curve with lifted violet blacks and creamy
/// highlights, and a little grain that lives in the midtones.
pub fn composite_fs() -> String {
    format!(
        "{HEAD}{}",
        r#"
uniform sampler2D uScene; uniform sampler2D uB1; uniform sampler2D uB2;
uniform float uStrength; uniform float uTime; uniform float uDpr;
in vec2 vUv; out vec4 o;
float h12(vec2 p){ vec3 q = fract(vec3(p.xyx)*0.1031); q += dot(q, q.yzx + 33.33); return fract((q.x + q.y)*q.z); }
float vnoise(vec2 p){
  vec2 i = floor(p), f = fract(p); f = f*f*(3.0 - 2.0*f);
  return mix(mix(h12(i), h12(i + vec2(1, 0)), f.x), mix(h12(i + vec2(0, 1)), h12(i + vec2(1, 1)), f.x), f.y);
}
void main(){
  float fr = floor(uTime*24.0);
  vec3 near = texture(uB1, vUv).rgb, wide = texture(uB2, vUv).rgb;
  vec3 c = texture(uScene, vUv).rgb;
  c += uStrength*(near*vec3(0.55, 0.42, 0.34) + wide*vec3(1.25, 0.62, 0.34));
  vec2 p = vUv - 0.5;
  c *= mix(vec3(0.62, 0.56, 0.72), vec3(1.0), smoothstep(1.02, 0.34, length(p*vec2(1.10, 1.0))));
  c = max(c, 0.0);
  c = mix(c, 1.0 - exp(-c*1.6), smoothstep(0.75, 1.5, max(c.r, max(c.g, c.b))));        // shoulder
  c = clamp(c, 0.0, 1.0);
  vec3 s = mix(c*12.92, 1.055*pow(c, vec3(1.0/2.4)) - 0.055, step(0.0031308, c));
  // print stock
  float l = dot(s, vec3(0.299, 0.587, 0.114));
  s = mix(vec3(l), s, 0.965);
  s = s*vec3(0.955, 0.940, 0.900) + vec3(0.034, 0.026, 0.046);
  s = mix(s, s*s*(3.0 - 2.0*s), 0.22);
  // grain, coarser than a pixel
  vec2 g = gl_FragCoord.xy/max(uDpr, 1.0);
  float gr = vnoise(g*0.85 + fr*vec2(37.1, 17.7)) + 0.6*h12(floor(g) + fr*13.0) - 0.8;
  s += gr*0.024*(1.0 - 0.75*abs(2.0*l - 0.85));
  o = vec4(s, 1.0);
}"#
    )
}

/// CPU particles: xyz + size, rgba. uAdd picks additive sparks vs alpha-blended chips.
pub fn fx_vs() -> String {
    format!(
        "{HEAD}{}",
        r#"
layout(location=0) in vec4 aPS; layout(location=1) in vec4 aC;
uniform mat4 uView; uniform mat4 uProj; uniform float uScale;
out vec4 vC;
void main(){
  vec4 mv = uView*vec4(aPS.xyz, 1.0);
  gl_PointSize = aPS.w*uScale/max(-mv.z, 0.1);
  gl_Position = uProj*mv;
  vC = aC;
}"#
    )
}

pub fn fx_fs() -> String {
    format!(
        "{HEAD}{}",
        r#"
uniform float uAdd; in vec4 vC; layout(location=0) out vec4 o; layout(location=1) out vec4 oG;
void main(){
  vec2 c = gl_PointCoord - 0.5; float d = length(c);
  if (uAdd > 0.5) {
    float a = (1.0 - smoothstep(0.0, 0.5, d))*vC.a;
    o = vec4(vC.rgb*a*1.6, a);
    oG = vec4(vC.rgb*a, 0.0);
  } else {
    float a = (1.0 - smoothstep(0.36, 0.5, d))*vC.a;
    if (a < 0.01) discard;
    float hi = 1.0 - smoothstep(0.0, 0.22, length(c - vec2(-0.12, -0.12)));
    o = vec4(mix(vC.rgb, vec3(1.0), hi*0.35*step(0.42, max(vC.r, max(vC.g, vC.b)))), a);
    oG = vec4(0.0);
  }
}"#
    )
}

pub fn toast_fs() -> String {
    format!("{HEAD}{COMMON}{LIGHTS}{SHADOW}{CELLS}{FADE}{}", include_str!("toast.glsl"))
}

pub fn pets_fs() -> String {
    format!("{HEAD}{COMMON}{LIGHTS}{WARM}{SHADOW}{FADE}{}", include_str!("pets.glsl"))
}

pub fn owl_fs() -> String {
    format!("{HEAD}{COMMON}{LIGHTS}{WARM}{SHADOW}{FADE}{}", include_str!("owl.glsl"))
}

pub fn swag_fs() -> String {
    format!("{HEAD}{COMMON}{LIGHTS}{WARM}{SHADOW}{FADE}{}", include_str!("swag.glsl"))
}

pub fn fish_fs() -> String {
    format!("{HEAD}{COMMON}{LIGHTS}{WARM}{SHADOW}{FADE}{}", include_str!("fish.glsl"))
}
