//! The Firefly's Reply. A single mesh, centred on the lantern. Only the wings hinge.

use glam::{vec3, Quat, Vec3};
use web_sys::WebGl2RenderingContext as GL;

use crate::gfx::{self, Mesh};
use crate::shaders::HEAD;
use crate::TAU;

/// Build the cels in thousandths of a world unit. The tips of the six feet rest at -76.
pub fn mesh(gl: &GL) -> Mesh {
    let (mut pos, mut normals, mut parts, mut indices) = (vec![], vec![], vec![], vec![]);
    let mut shell = |center: Vec3, radii: Vec3, rotation: Quat, part: f32| {
        let first = parts.len() as u32;
        let n = if radii.y < 6.0 && part == 1.0 { 6 } else { 16 };
        for j in 0..=n / 2 {
            let (r, y) = (TAU * j as f32 / n as f32).sin_cos();
            for i in 0..n {
                let (s, c) = (TAU * i as f32 / n as f32).sin_cos();
                let p = vec3(c * r, y, s * r);
                pos.extend(((center + rotation * (p * radii)) * 0.001).to_array());
                normals.extend((rotation * (p / radii)).to_array());
                parts.push(part);
                if j > 0 {
                    let a = first + j * n + i;
                    let b = first + j * n + (i + 1) % n;
                    if j > 1 {
                        indices.extend([a - n, b - n, a]);
                    }
                    if j < n / 2 {
                        indices.extend([a, b - n, b]);
                    }
                }
            }
        }
    };
    let rest = Quat::IDENTITY;
    shell(Vec3::ZERO, vec3(61., 53., 55.), rest, 0.); // lantern
    shell(vec3(-69., 9., 0.), vec3(46., 41., 41.), rest, 2.); // copper collar
    shell(vec3(-119., 19., 0.), vec3(37., 35., 38.), rest, 1.);
    for side in [-1., 1.] {
        shell(vec3(-137., 22., 28. * side), vec3(16., 20., 13.), rest, 3.);
        // Wings built along +X, in the local frame of the shoulder.
        shell(vec3(82., 0., 0.), vec3(82., 4., 24.), rest, 4. * side);
        let mut limb = |a: Vec3, b: Vec3, radius: f32| {
            let axis = b - a;
            let turn = Quat::from_rotation_arc(Vec3::X, axis.normalize());
            shell(
                (a + b) * 0.5,
                vec3(axis.length() * 0.5 + 2., radius, radius),
                turn,
                1.,
            );
        };
        let tip = vec3(-177., 85., 40. * side);
        let bend = vec3(-149., 73., 25. * side);
        limb(vec3(-132., 45., 15. * side), bend, 3.6);
        limb(bend, tip, 2.8);
        for i in [-1., 0., 1.] {
            let knee = vec3(-69. + 43. * i, -29., 45. * side);
            limb(vec3(-69. + 27. * i, -9., 23. * side), knee, 5.);
            limb(knee, vec3(-69. + 63. * i, -75., 60. * side), 4.);
        }
        shell(tip, Vec3::splat(5.5), rest, 2.);
    }
    gfx::mesh(
        gl,
        &[(0, 3, &pos), (1, 3, &normals), (2, 1, &parts)],
        Some(&indices),
    )
}

pub fn vs() -> String {
    format!(
        "{HEAD}{}",
        r#"
layout(location=0) in vec3 aPos;
layout(location=1) in vec3 aNormal;
layout(location=2) in float aPart;
uniform mat4 uModel, uViewProj;
uniform float uWing;
out vec3 vW, vN; out vec2 vUv; flat out float vPart;
void main(){
  vec3 p = aPos, n = aNormal;
  vPart = abs(aPart); vUv = vec2(0.0);
  if (vPart == 4.0) {
    // Unfold the wings across his back before lifting them into the upstroke.
    float s = sign(aPart), spread = smoothstep(0.0, 0.45, uWing);
    float yaw = 0.10 + 1.40*spread - 0.32*uWing;
    float pitch = 0.21 + 0.88*uWing*uWing;
    vec3 across = vec3(cos(yaw), 0.0, s*sin(yaw));
    mat3 hinge = mat3(across*cos(pitch) + vec3(0, sin(pitch), 0),
                      -across*sin(pitch) + vec3(0, cos(pitch), 0),
                      vec3(-sin(yaw), 0, s*cos(yaw)));
    vUv = vec2(p.x/0.082 - 1.0, p.z/0.024);
    p = vec3(-0.078, 0.043, s*0.021) + hinge*p;
    n = hinge*n;
  }
  vN = mat3(uModel)*n;
  vW = (uModel*vec4(p, 1.0)).xyz;
  gl_Position = uViewProj*vec4(vW, 1.0);
}"#
    )
}

pub fn fs() -> String {
    format!(
        "{HEAD}{}",
        r#"
uniform vec3 uCam;
uniform float uLight, uFade;
in vec3 vW, vN; in vec2 vUv; flat in float vPart;
layout(location=0) out vec4 o; layout(location=1) out vec4 oG;
void main(){
  vec3 n = normalize(vN), v = normalize(uCam - vW);
  vec3 moon = normalize(vec3(-0.45, 1.0, 0.5));
  float face = max(dot(n,v), 0.0), sky = dot(n,moon);
  vec3 ink = vec3(0.012,0.008,0.026), col = ink, glow = vec3(0.0);
  if (vPart == 0.0) {
    vec3 light = mix(vec3(0.26,0.85,0.04), vec3(1.25,1.88,0.55), smoothstep(0.2,0.90,face));
    glow = light*uLight;
    col = vec3(0.046,0.082,0.013) + glow;
    glow *= 1.6;
  } else if (vPart == 4.0) {
    // A ridge of moonlight on each wing and a single bowed vein.
    float rim = length(vUv), vein = abs(vUv.y - 0.30*(1.0 - vUv.x*vUv.x));
    col = mix(vec3(0.13,0.23,0.25), vec3(0.47,0.70,0.65), smoothstep(0.2,0.45,sky));
    col += vec3(0.12,0.23,0.045)*uLight;
    col = mix(col, vec3(0.86,0.95,0.83), 1.0 - smoothstep(0.05,0.15,vein));
    col = mix(col, ink, smoothstep(0.78,0.94,rim));
  } else {
    if (vPart == 2.0) col = mix(vec3(0.23,0.045,0.012), vec3(0.86,0.31,0.06), step(0.1,sky));
    if (vPart == 1.0) col += vec3(0.045,0.044,0.070)*step(0.42,sky);
    if (vPart == 3.0) col += vec3(0.96,0.98,0.79)*smoothstep(0.88,0.95,dot(n,normalize(v + moon)));
    col = mix(ink, col, smoothstep(0.28,0.5,face));
  }
  o = vec4(mix(vec3(0.0119,0.0103,0.0319), col, uFade), 1.0);
  oG = vec4(glow*uFade, 0.0);
}"#
    )
}

/// The pinpricks of light and the haze close around them. Drawn before the fire,
/// with depth testing, so both the stones and the fire can hide an answer.
pub fn glow_vs() -> String {
    format!(
        "{HEAD}{}",
        r#"
layout(location=0) in vec3 aPos;
uniform mat4 uView, uProj;
uniform vec4 uSource;
uniform float uRadius;
out vec2 vP;
void main(){
  vP = aPos.xy*2.0 - vec2(0.0, 1.0);
  vec4 c = uView*vec4(uSource.xyz, 1.0);
  c.xy += vP*uRadius;
  gl_Position = uProj*c;
}"#
    )
}

pub fn glow_fs() -> String {
    format!(
        "{HEAD}{}",
        r#"
uniform vec4 uSource;
uniform vec3 uTint;
uniform float uCore;
in vec2 vP;
layout(location=0) out vec4 o; layout(location=1) out vec4 oG;
void main(){
  float d = length(vP);
  float core = 1.0 - smoothstep(0.58*uCore, uCore, d);
  float halo = 0.29*exp(-37.0*d*d) + 0.055*exp(-5.0*d*d);
  vec3 c = (uTint*halo + (uTint*1.65 + vec3(0.34, 0.24, 0.08))*core)*uSource.w;
  o = vec4(c, 0.0); oG = vec4(c*1.65, 0.0);
}"#
    )
}
