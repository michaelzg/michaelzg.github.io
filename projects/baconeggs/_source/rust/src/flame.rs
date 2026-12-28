//! The fire: a volume of hot gas, marched at reduced size and laid over the finished scene.
//!
//! One heat field makes everything that burns: the spirit's body, the tongues round the skillet, the small
//! flames feeding on the logs, and his arms. The field rides on noise that speeds up as it climbs, so shapes
//! stretch, pinch and tear loose the way real flames do. Each ray adds up the light of what it passes
//! through, so thin fire is see-through and only the heart of it is solid.

use web_sys::{WebGl2RenderingContext as GL, WebGlTexture};

use crate::shaders::{COMMON, FACE, HEAD};
use crate::Rng;

/// Corners of the space fire can reach.
pub const MIN: glam::Vec3 = glam::Vec3::new(-2.05, -0.62, -1.85);
pub const MAX: glam::Vec3 = glam::Vec3::new(2.05, 2.75, 2.05);

/// The same with room for an arm at full stretch.
pub const WIDE_MIN: glam::Vec3 = glam::Vec3::new(-3.55, -0.62, -2.45);
pub const WIDE_MAX: glam::Vec3 = glam::Vec3::new(3.55, 2.75, 2.65);

pub fn box_vs() -> String {
    format!(
        "{HEAD}{}",
        r#"
layout(location=0) in vec3 aPos;
uniform mat4 uViewProj;
out vec3 vW;
void main(){ vW = aPos; gl_Position = uViewProj*vec4(aPos, 1.0); }"#
    )
}

/// Marches the fire into a small target: light in rgb, how much it hides in alpha.
pub fn march_fs() -> String {
    format!(
        "{HEAD}{COMMON}{}",
        r#"
uniform vec3 uCam; uniform vec3 uFwd; uniform vec3 uBoxMin; uniform vec3 uBoxMax; uniform vec2 uNF; uniform float uScale;
uniform highp sampler2D uDepth; uniform highp sampler3D uNoise;
uniform vec3 uBody; uniform vec3 uSquash; uniform vec3 uPan; uniform vec2 uAim; uniform vec3 uHeart;
uniform float uTime; uniform float uFlare; uniform float uHot; uniform float uGust; uniform float uFlick; uniform vec2 uPuff;
uniform vec4 uLog0; uniform vec4 uLog1; uniform float uJitter;
uniform vec2 uWicks; uniform float uGentle; uniform vec4 uKindling;
uniform float uHush;                                       // 1 when the flames on the handle's side burn low
in vec3 vW; layout(location=0) out vec4 o;

vec4 nz(vec3 p){ return texture(uNoise, p); }              // four unrelated clouds, 0..1
float smax(float a, float b, float k){ float h = clamp(0.5 + 0.5*(a - b)/k, 0.0, 1.0); return mix(b, a, h) + k*h*(1.0 - h); }
float smin(float a, float b, float k){ return -smax(-a, -b, k); }
vec3 bez3(vec3 a, vec3 c, vec3 b, float t){ return mix(mix(a, c, t), mix(c, b, t), t); }
float cone(vec3 p, vec3 a, vec3 b, float ra, float rb){
  vec3 pa = p - a, ba = b - a;
  float h = clamp(dot(pa, ba)/max(dot(ba, ba), 1e-6), 0.0, 1.0);
  return length(pa - ba*h) - mix(ra, rb, h);
}

// Seconds a parcel of gas needs to climb from the wood to height y. It speeds up all the way, which is what
// draws flames out thin toward the top.
float climb(float y){ return (sqrt(1.69 + 7.0*max(y + 0.45, 0.0)) - 1.3)/3.5; }

// outside of the skillet's wall at a height above its floor
float iron(float h){ return 0.84 + 0.25*smoothstep(-0.05, 0.19, h); }

uniform vec3 uArmS0; uniform vec3 uArmC0; uniform vec3 uArmH0; uniform vec3 uArmD0; uniform vec3 uArmP0; uniform vec3 uArmQ0;
uniform vec3 uArmS1; uniform vec3 uArmC1; uniform vec3 uArmH1; uniform vec3 uArmD1; uniform vec3 uArmP1; uniform vec3 uArmQ1;
uniform vec2 uArmG; uniform vec2 uArmE;
uniform vec4 uBreath, uTail; uniform float uPinch;
// a stream of fire from his side to a hand that is little more than three licks closing round the food
float limb(vec3 p, vec3 S, vec3 C, vec3 H, vec3 D, vec3 P, vec3 Q, float g, float e){
  if (e < 0.02) return 9.0;
  float far = length(p - bez3(S, C, H, 0.5)) - length(H - S)*0.62 - 0.55;
  if (far > 0.0) return far + 0.3;
  float d = 9.0; vec3 a = S; float ra = 0.27*e;
  for (int i = 1; i <= 5; i++) {
    float t = float(i)/5.0, rb = mix(0.24, 0.105, sqrt(t))*e;
    vec3 b = bez3(S, C, H, t);
    d = smin(d, cone(p, a, b, ra, rb), 0.03); a = b; ra = rb;
  }
  d = smin(d, length(p - H) - 0.125*e, 0.06);
  if (uPinch > 0.5) {
    // Two fine curls, opening apart, then closing just short of the ember.
    // Their bisector D and the position of the light come from the same pose.
    for (int i = 0; i < 2; i++) {
      vec3 side = P*(i == 0 ? -1.0 : 1.0);
      float off = i == 0 ? 0.02 : -0.01;
      vec3 bend = H + (D*(0.19 + off) + side*mix(0.19, 0.15, g))*e;
      vec3 curl = H + (D*(0.29 + off) + side*mix(0.25, 0.14, g))*e;
      vec3 tip = H + (D*(0.37 + off) + side*mix(0.29, 0.072, g))*e;
      d = smin(d, cone(p, H, bend, 0.086*e, 0.052*e), 0.036);
      d = smin(d, cone(p, bend, curl, 0.052*e, 0.037*e), 0.031);
      d = smin(d, cone(p, curl, tip, 0.037*e, 0.023*e), 0.020);
    }
    return d;
  }
  if (uGentle > 0.5) {
    for (int i = -1; i <= 1; i++) {
      float s = float(i);
      vec3 knuckle = H + (D*0.117 + P*s*0.118)*e;
      vec3 tip = knuckle + (D*(0.158 - 0.031*abs(s)) + P*s*0.043 - Q*g*0.101)*e;
      d = smin(d, cone(p, H, knuckle, 0.082*e, 0.052*e), 0.032);
      d = smin(d, cone(p, knuckle, tip, 0.052*e, 0.012*e), 0.018);
    }
    return d;
  }
  float L = 0.27*e*(1.0 - 0.40*g);
  vec3 f1 = normalize(mix(D + P*0.8 + Q*0.25, D*0.4 + P*0.40 - Q*0.90, g));
  vec3 f2 = normalize(mix(D - P*0.8 + Q*0.25, D*0.4 - P*0.40 - Q*0.90, g));
  vec3 f3 = normalize(mix(D + Q*0.9, D*0.6 + Q*0.35, g));
  d = smin(d, cone(p, H, H + f1*L, 0.080*e, 0.022), 0.045);
  d = smin(d, cone(p, H, H + f2*L, 0.080*e, 0.022), 0.045);
  return smin(d, cone(p, H, H + f3*L, 0.080*e, 0.022), 0.045);
}

// Small flames standing on a log. They creep along it, and lean in toward the fire that draws their air.
float wick(vec3 p, vec4 log, float sheet, float n, float seed){
  float lift = max(p.y + 0.36, 0.0);
  vec2 q = p.xz*(1.0 + 0.34*lift), ba = log.zw - log.xy, pa = q - log.xy;
  float t = clamp(dot(pa, ba)/dot(ba, ba), 0.0, 1.0), d = length(pa - ba*t);
  float lit = nz(vec3(t*0.75 + seed, uTime*0.050, seed*0.7)).z, mid = 1.0 - abs(t*2.0 - 1.0);
  float tall = 0.12 + 1.15*lit*lit + 0.20*mid;
  return min((0.17 - abs(d - 0.08))/0.10, 0.7) + (sheet - 0.35)*1.35 + (n - 0.5)*0.9 + (lit - 0.55)*3.0 + 1.25*mid - 1.45*lift/tall - 0.55;
}

// Heat at a point: under 0 is air, 0..0.3 the red skin, 1 and up the heart.
float heat(vec3 p, out float clear, out float limbs){
  limbs = 0.0;
  float s = climb(p.y) - uTime, rise = clamp((p.y + 0.40)/1.5, 0.0, 2.0);
  // big slow curls push the whole column about, more the higher it gets
  vec4 a = nz(vec3(p.x*0.21 + uTime*0.017, s*0.21, p.z*0.21 - uTime*0.011));
  vec3 q = p; q.xz += (a.xy - 0.5)*0.72*rise;
  vec4 b = nz(vec3(q.x*0.36 - uTime*0.033, s*0.17 + 0.3, q.z*0.36 + uTime*0.021));
  vec4 c = nz(vec3(q.x*0.90 + (b.y - 0.5)*0.35, s*0.52, q.z*0.90 + uTime*0.03));
  // Flame is thin sheets. They stand along the creases of a cloud, so they run on upward and end in points.
  float across = b.x - 0.5 + (c.x - 0.5)*0.30;
  float sheet = 1.20 - sqrt(17.0*across*across + 0.075), fine = 1.0 - 4.0*abs(c.y - 0.5);
  float n = b.w*0.55 + c.w*0.45;

  vec3 w = q - vec3(uBody.x, 0.0, uBody.z);
  vec2 l = vec2(w.x*uAim.y - w.z*uAim.x, w.x*uAim.x + w.z*uAim.y)/uSquash.xz;  // turned to face the viewer
  float r = length(l*vec2(1.0, 1.06)), h = p.y - uPan.y;
  // gathers off the coals, bellies out, and wraps the iron
  float R = mix(0.70, 1.20, smoothstep(-0.44, 0.14, p.y)) - 0.17*smoothstep(0.18, 0.70, p.y) + 0.27*smoothstep(0.70, 1.12, p.y) - 0.14*smoothstep(1.2, 2.3, p.y);
  float T = min((R - r)/0.30, 1.0);
  T = min(T, (p.y + 0.47)/0.14);
  float inner = mix(iron(h) - 0.02, 1.0 - 0.30*smoothstep(0.19, 1.2, h), smoothstep(0.17, 0.42, h));
  if (h > -0.06) T = min(T, (r - inner)/0.12 + 0.1);
  // how far off any fire is, at least: above the iron, or out past the ends of the logs
  clear = h > 0.2 ? max(r - R - 0.55, inner - r - 0.35) : max(max(abs(p.x) - 2.35, abs(p.z) - 1.75), 0.0);
  float toward = l.y/max(r, 1e-3);                         // low in front so breakfast shows, tall behind
  float tall = mix(1.02, 0.34, smoothstep(-0.25, 0.70, toward))*uGust*(1.0 + 0.40*uFlare);
  tall *= 1.0 - 0.72*uHush*smoothstep(0.35, 0.85, -p.x/max(length(p.xz), 1e-3) + 0.25*p.z/max(length(p.xz), 1e-3));
  float k = max(p.y - 0.55, 0.0)/tall, kk = min(k, 1.0);
  T += (sheet - 0.25)*mix(0.52, 1.50, kk) + (fine - 0.3)*mix(0.46, 0.28, kk) + (n - 0.5)*mix(1.35, 1.7, kk) - 1.35*k;
  T -= 0.30*smoothstep(0.30, 0.95, p.y)*(1.0 - kk);          // cooler where the iron takes its heat
  for (int i = 0; i < 2; i++) {                             // cheeks
    float sd = i == 0 ? -1.0 : 1.0, pf = i == 0 ? uPuff.x : uPuff.y;
    if (pf > 0.02) T = smax(T, (0.34*pf - length(vec3(l.x - 0.62*sd, p.y - uBody.y - 0.02, l.y - 0.72)))/0.2, 0.2);
  }

  if (uBreath.w > 0.001) {
    // A hot little billow that rolls up off the stone with the same turbulence as his body.
    vec3 wind = (c.xyz - 0.5)*0.28 + (b.xyz - 0.5)*vec3(0.44, 0.90, 0.44);
    float puff = cone(p + wind*uBreath.w, uTail.xyz, uBreath.xyz, uTail.w, uBreath.w);
    clear = min(clear, puff - 0.38);
    limbs = 1.0 - smoothstep(-0.06, 0.04, puff);
    T = smax(T, min(1.6, -puff/0.16) + (sheet - 0.25)*uBreath.w, 0.14);
  }
  if (uArmE.x + uArmE.y > 0.02) {
    vec3 ap = p + (c.xyz - 0.5)*vec3(0.10, 0.0, 0.10); ap.y -= (b.w - 0.32)*0.26*(0.4 + c.y);   // fire licks up off the top of an arm
    // He steadies the ends of his fingers.
    if (uPinch + uGentle > 0.5) ap = mix(p, ap, 0.22);
    float ar = min(limb(ap, uArmS0, uArmC0, uArmH0, uArmD0, uArmP0, uArmQ0, uArmG.x, uArmE.x),
                   limb(ap, uArmS1, uArmC1, uArmH1, uArmD1, uArmP1, uArmQ1, uArmG.y, uArmE.y));
    clear = min(clear, ar - 0.50);
    // hotter and thicker than the body, so a hand still reads when it crosses in front of him
    limbs = (1.0 - smoothstep(-0.05, 0.03, ar))*(1.0 + 0.9*uPinch + 0.64*uGentle);
    float armHeat = (0.32 - ar/0.105)*(1.0 + 0.72*uPinch);
    T = smax(T, min(armHeat*(1.0 + 0.40*uGentle), 1.35 + 0.36*uGentle) + (n - 0.5)*0.8, 0.40);
  }
  if (p.y < 0.9) {
    float a0 = wick(p, uLog0, sheet, n, 0.13) - 5.0*(1.0 - uWicks.x);
    float a1 = wick(p, uLog1, sheet, n, 0.57) - 5.0*(1.0 - uWicks.y);
    T = smax(T, min(max(a0, a1), 0.95), 0.20);
    if (uKindling.w > 0.0) {
      // A pair of small tongues creep out from the split, below his cheeks.
      vec3 local = p - uKindling.xyz;
      float y = max(0.0, local.y + 0.32);
      float x = abs(local.x + 0.12*(b.y - 0.5)) - mix(0.48, 1.09, uKindling.w);
      float edge = local.z - sign(uKindling.z)*(0.13 - 0.29*y) + 0.12*(c.w - 0.5);
      float tip = 1.21 + 0.72*sheet + 1.54*(n - 0.5) - 2.65*y - 2.0*(1.0 - uKindling.w);
      T = smax(T, tip - length(vec2(4.1*x, 8.3*edge)), 0.21);
    }
  }
  // The chin stays luminous as he nestles into the split. Keep a column of
  // flame under the iron even at the bottom of a shiver.
  if (uGentle > 0.0) {
    vec3 chin = (p - uHeart + vec3(0.,0.06,0.))/vec3(0.93,0.46,0.84);
    float face = (1.0 - length(chin))*3.6 + 0.26*(n - 0.5);
    float crown = min((0.87 - r)/0.28,(p.y - 0.21)/0.27);
    T = smax(T, max(face, h < -0.05 ? crown : -2.0) - 4.0*(1.0 - uGentle), 0.2);
  }
  // the heart sits behind his face
  vec3 e = (p - uHeart)/vec3(0.60, 0.42, 0.50);
  return T + 0.55*exp(-dot(e, e));
}

vec3 glowing(float T, float cool, float y){
  // where gas leaves the coals it burns blue
  float low = (1.0 - smoothstep(-0.38, -0.29, y))*(1.0 - smoothstep(0.15, 0.5, T));
  T += 0.20*uHot - cool;
  vec3 c = mix(s2l(vec3(0.78, 0.12, 0.02)), s2l(vec3(0.98, 0.34, 0.03)), smoothstep(0.0, 0.22, T));
  c = mix(c, s2l(vec3(1.0, 0.54, 0.06)), smoothstep(0.15, 0.50, T));
  c = mix(c, s2l(vec3(1.0, 0.75, 0.18)), smoothstep(0.48, 1.00, T));
  c = mix(c, s2l(vec3(1.0, 0.92, 0.60)), smoothstep(1.00, 1.60, T));
  vec3 b = mix(s2l(vec3(0.16, 0.20, 0.95)), s2l(vec3(0.50, 0.80, 1.0)), smoothstep(0.1, 0.8, T));
  b = mix(b, s2l(vec3(0.95, 1.0, 1.0)), smoothstep(0.7, 1.3, T));
  return mix(c, b, 0.12*low);
}

float lin(float d){ return 2.0*uNF.x*uNF.y/(uNF.y + uNF.x - (2.0*d - 1.0)*(uNF.y - uNF.x)); }

void main(){
  vec3 rd = normalize(vW - uCam), inv = 1.0/rd;
  vec3 ta = (uBoxMin - uCam)*inv, tb = (uBoxMax - uCam)*inv, lo = min(ta, tb), hi = max(ta, tb);
  float t = max(max(lo.x, lo.y), max(lo.z, 0.0)), end = min(min(hi.x, hi.y), hi.z);
  end = min(end, lin(texelFetch(uDepth, ivec2(gl_FragCoord.xy/uScale), 0).r)/dot(rd, uFwd));
  if (end <= t) { o = vec4(0.0); return; }
  // Neighbours and successive frames start at different depths. The filter that lays this down blends the
  // neighbours, and each frame is mixed into the last, so thin sheets of flame come out whole.
  const float STEP = 0.060;
  vec3 r3 = fract(gl_FragCoord.xyx*0.1031); r3 += dot(r3, r3.yzx + 33.33);
  t += STEP*fract((r3.x + r3.y)*r3.z + uJitter);
  vec3 sum = vec3(0.0); float a = 0.0;
  for (int i = 0; i < 96; i++) {
    if (t > end) break;
    vec3 p = uCam + rd*t;
    float clear, limbs, T = heat(p, clear, limbs), d = smoothstep(0.0, 0.32, T);
    float ds = p.y > 1.0 ? STEP*0.5 : STEP;                    // the tongues are thin, so tread carefully up there
    if (d > 0.0) {
      float up = smoothstep(0.75, 1.5, p.y), root = 1.0 - smoothstep(-0.46, -0.10, p.y);
      float k = 1.0 - exp(-d*ds*mix(mix(mix(2.7, 4.2, up), 2.6, root), 11.0, limbs));
      vec3 tint = glowing(T, 0.30*root, p.y);
      if (uGentle > 0.5 && limbs > 0.01)
        tint = mix(tint, vec3(1.55,0.88,0.32), smoothstep(0.34,1.6,limbs)*0.49);
      sum += (1.0 - a)*k*tint*(1.0 + 0.85*up);
      a += (1.0 - a)*k;
      if (a > 0.985) break;
    }
    t += ds*max(floor(clear/ds), 1.0);
  }
  o = vec4(sum*uFlick, a*0.90);
}"#
    )
}

/// Lays the marched fire over the scene, keeping it crisp where iron cuts across it, and draws his face.
pub fn over_fs() -> String {
    format!(
        "{HEAD}{COMMON}{FACE}{}",
        r#"
uniform vec3 uCam; uniform vec3 uFwd; uniform vec2 uNF; uniform float uScale; uniform float uPix;
uniform highp sampler2D uDepth; uniform highp sampler2D uFire; uniform highp sampler3D uNoise;
uniform vec3 uBody; uniform vec3 uBodyR; uniform vec3 uSquash; uniform vec2 uAim;
uniform vec3 uFaceR; uniform vec3 uFaceU; uniform vec3 uFaceO; uniform float uFaceS; uniform float uTime; uniform float uFlare;
in vec3 vW; layout(location=0) out vec4 o; layout(location=1) out vec4 oG;

float lin(float d){ return 2.0*uNF.x*uNF.y/(uNF.y + uNF.x - (2.0*d - 1.0)*(uNF.y - uNF.x)); }

void main(){
  ivec2 at = ivec2(gl_FragCoord.xy), size = textureSize(uFire, 0) - 1, full = textureSize(uDepth, 0) - 1;
  // past the far side of the fire, depth makes no difference
  vec3 rd = normalize(vW - uCam);
  float reach = dot(vW - uCam, uFwd), z = min(lin(texelFetch(uDepth, at, 0).r), reach);
  // three by three, weighted to even out the march's scattered starts, minding edges in depth
  vec2 g = gl_FragCoord.xy*uScale, i = floor(g), f = g - i;
  vec2 w0 = 0.5 - 0.5*f, w1 = vec2(0.5), w2 = 0.5*f;
  vec4 fire = vec4(0.0); float sum = 0.0;
  for (int k = 0; k < 9; k++) {
    ivec2 c = ivec2(k%3, k/3), q = clamp(ivec2(i) + c - 1, ivec2(0), size);
    float zk = min(lin(texelFetch(uDepth, min(ivec2((vec2(q) + 0.5)/uScale), full), 0).r), reach);
    float w = ((c.x == 0 ? w0.x : c.x == 1 ? w1.x : w2.x)*(c.y == 0 ? w0.y : c.y == 1 ? w1.y : w2.y) + 1e-4)/(0.004 + pow(max(abs(zk - z) - 0.06, 0.0), 2.0));
    fire += texelFetch(uFire, q, 0)*w; sum += w;
  }
  fire /= sum;

  // The face goes on a smooth form just inside the fire, so the drawing never warps with the flames.
  vec3 lo = uCam - uBody, ld = rd;
  lo = vec3(lo.x*uAim.y - lo.z*uAim.x, lo.y, lo.x*uAim.x + lo.z*uAim.y)/uSquash/uBodyR;
  ld = vec3(ld.x*uAim.y - ld.z*uAim.x, ld.y, ld.x*uAim.x + ld.z*uAim.y)/uSquash/uBodyR;
  float qa = dot(ld, ld), qb = dot(lo, ld), dq = qb*qb - qa*(dot(lo, lo) - 1.0), mask = 0.0;
  vec3 col = fire.rgb;
  if (dq > 0.0) {
    float te = (-qb - sqrt(dq))/qa, front = smoothstep(0.0, 0.15, lo.z + ld.z*te);
    if (front > 0.01 && te*dot(rd, uFwd) < z + 0.03) {
      vec3 rel = uCam + rd*te - uFaceO;
      vec2 q = vec2(dot(rel, uFaceR)/uSquash.x, dot(rel, uFaceU)/uSquash.y)/uFaceS;
      q += (texture(uNoise, vec3(q.x*0.5, q.y*0.4 - uTime*0.55, 0.4)).xy - 0.5)*0.010;   // seen through hot air
      Pen face = drawFace(col, q, te*uPix*0.72/uFaceS);
      mask = face.mask*front; col = mix(col, face.col, front);
    }
  }
  if (fire.a < 0.002 && mask < 0.002) discard;
  o = vec4(col, max(fire.a, mask));
  oG = vec4(fire.rgb*(0.40 + 0.12*uFlare)*(1.0 - mask), max(fire.a, mask));
}"#
    )
}

/// Tileable clouds. Each channel is the same gradient noise read along different axes, so they don't agree.
pub fn noise(gl: &GL) -> WebGlTexture {
    const N: usize = 64;
    let mut rng = Rng(0x0BAD_5EED);
    let mut lattice = |per: usize| -> Vec<[f32; 3]> {
        (0..per * per * per)
            .map(|_| {
                let (z, a) = (rng.range(-1.0, 1.0), rng.range(0.0, crate::TAU));
                let r = (1.0 - z * z).sqrt();
                [r * a.cos(), r * a.sin(), z]
            })
            .collect()
    };
    let octaves = [(8usize, lattice(8), 1.0f32), (16, lattice(16), 0.45)];
    let fade = |t: f32| t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
    let mut v = vec![0f32; N * N * N];
    for (i, out) in v.iter_mut().enumerate() {
        let at = [(i % N) as f32, (i / N % N) as f32, (i / N / N) as f32];
        for (per, lat, amp) in &octaves {
            let p = at.map(|c| c * *per as f32 / N as f32);
            let (c, f) = (p.map(|x| x as usize), p.map(|x| x.fract()));
            let w = f.map(fade);
            let mut s = 0.0;
            for k in 0..8usize {
                let b = [k & 1, k >> 1 & 1, k >> 2];
                let g = lat[((c[2] + b[2]) % per * per + (c[1] + b[1]) % per) * per + (c[0] + b[0]) % per];
                let mut t = 0.0;
                let mut m = 1.0;
                for a in 0..3 {
                    t += g[a] * (f[a] - b[a] as f32);
                    m *= if b[a] == 1 { w[a] } else { 1.0 - w[a] };
                }
                s += t * m;
            }
            *out += s * amp;
        }
    }
    let get = |x: usize, y: usize, z: usize| ((v[(z % N * N + y % N) * N + x % N] * 0.85 + 0.5).clamp(0.0, 1.0) * 255.0) as u8;
    let mut data = Vec::with_capacity(N * N * N * 4);
    for z in 0..N {
        for y in 0..N {
            for x in 0..N {
                data.extend([get(x, y, z), get(y + 23, z + 11, x + 37), get(z + 41, x + 7, y + 19), get(N - x + 5, z + 31, y + 47)]);
            }
        }
    }
    let t = gl.create_texture().expect("texture");
    gl.bind_texture(GL::TEXTURE_3D, Some(&t));
    gl.pixel_storei(GL::UNPACK_ALIGNMENT, 1);
    let n = N as i32;
    let _ = gl.tex_image_3d_with_opt_u8_array(GL::TEXTURE_3D, 0, GL::RGBA8 as i32, n, n, n, 0, GL::RGBA, GL::UNSIGNED_BYTE, Some(&data));
    for (k, v) in [
        (GL::TEXTURE_MIN_FILTER, GL::LINEAR),
        (GL::TEXTURE_MAG_FILTER, GL::LINEAR),
        (GL::TEXTURE_WRAP_S, GL::REPEAT),
        (GL::TEXTURE_WRAP_T, GL::REPEAT),
        (GL::TEXTURE_WRAP_R, GL::REPEAT),
    ] {
        gl.tex_parameteri(GL::TEXTURE_3D, k, v as i32);
    }
    t
}
