//! Low-contrast trunks and undergrowth just beyond the ring of firelight.
//! Cut paper shapes stand in two circles. Only the damp air picks them out.

use crate::{gfx, guest::GROUND, shaders::HEAD, Rng, TAU};
use glam::{Mat4, Vec3};
use web_sys::WebGl2RenderingContext as GL;

pub struct Grove {
    mesh: gfx::Mesh,
    paint: gfx::Prog,
}

impl Grove {
    pub fn new(gl: &GL) -> Result<Self, String> {
        let mut rng = Rng(0x1ba5c81);
        let mut data = Vec::new();
        let mut strip = |a: Vec3, b: Vec3, wa: Vec3, wb: Vec3, tint: f32| {
            for p in [a - wa, a + wa, b + wb, a - wa, b + wb, b - wb] {
                data.extend([p.x, p.y, p.z, tint]);
            }
        };
        for (r, n) in [(14.2, 46), (9.7, 29)] {
            for i in 0..n {
                let angle = TAU * (i as f32 + rng.next() * 0.86) / n as f32;
                let out = Vec3::new(angle.sin(), 0., angle.cos());
                let right = Vec3::Y.cross(out);
                let base = out * (r + rng.range(-1.3, 1.2)) + Vec3::Y * GROUND;
                let width = rng.range(0.065, 0.36);
                let top = base + right * rng.range(-1.3, 1.3) + Vec3::Y * 9.;
                let tint = rng.range(0.3, 0.9);
                let fork = base.lerp(top, 0.24) + right * rng.range(-0.14, 0.14);
                strip(base, fork, right * width * 1.34, right * width, tint);
                strip(fork, top, right * width, right * width * 0.6, tint);
                let side = if i % 2 == 0 { 1. } else { -1. };
                strip(
                    fork,
                    fork + right * 1.35 * side + Vec3::Y * rng.range(1.1, 2.9),
                    right * width * 0.56,
                    Vec3::ZERO,
                    tint,
                );
                // Broad leaves bending over in the weight of the water.
                for _ in 0..6 {
                    let root = base + right * rng.range(-1.45, 1.45) - out * rng.range(0., 1.85);
                    let height = rng.range(0.26, 1.17);
                    for j in 0..6 {
                        let spread = (j as f32 - 2.5) * 0.24 + rng.range(-0.1, 0.1);
                        let up = height * (1. - spread.abs()) * rng.range(0.6, 1.);
                        let tip = root + Vec3::Y * up + right * spread;
                        let mid = root.lerp(tip, 0.56) + Vec3::Y * (0.16 * spread.abs());
                        let half = (right * up - Vec3::Y * spread).normalize() * rng.range(0.025, 0.074);
                        let ink = rng.range(0.37, 1.);
                        strip(root, mid, Vec3::ZERO, half, ink);
                        strip(mid, tip, half, Vec3::ZERO, ink);
                    }
                }
            }
        }
        Ok(Self {
            mesh: gfx::mesh(gl, &[(0, 4, &data)], None),
            paint: gfx::program(gl, "grove", &(HEAD.to_owned() + VS), &(HEAD.to_owned() + FS))?,
        })
    }

    pub fn draw(&self, gl: &GL, vp: &Mat4, cam: Vec3, mist: f32) {
        if mist <= 0. {
            return;
        }
        self.paint.bind(gl).m4("uVP", vp).v3("uCam", cam).f("uMist", mist).i("uPaint", 5);
        self.mesh.draw(gl, GL::TRIANGLES);
    }
}

const VS: &str = r#"
layout(location=0) in vec4 a;
uniform mat4 uVP;
out vec4 v;
void main() { v=a; gl_Position=uVP*vec4(a.xyz,1.); }
"#;

const FS: &str = r#"
in vec4 v;
uniform float uMist;
uniform vec3 uCam;
uniform sampler2D uPaint;
layout(location=0) out vec4 o;
layout(location=1) out vec4 oG;
void main() {
  vec2 p=v.xz;
  float distance=length(p);
  float side=dot(p,normalize(uCam.xz));
  float ink=texture(uPaint,p*0.22+v.y*vec2(0.25,0.008)).g;
  float haze=smoothstep(7.,16.,distance);
  float contrast=(1.-smoothstep(-4.,-0.5,side))*(0.63-0.32*haze);
  vec3 col=mix(vec3(0.005,0.014,0.036),vec3(0.024,0.052,0.087),0.63*haze+0.36*ink);
  o=vec4(col,uMist*contrast*v.w);
  oG=vec4(0.);
}
"#;
