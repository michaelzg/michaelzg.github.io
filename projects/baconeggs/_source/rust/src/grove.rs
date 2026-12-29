//! Low-contrast trunks and undergrowth just beyond the ring of firelight.
//! Cut paper shapes stand in two circles, visible by day or in the rain.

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
        // A separate stream keeps the original silhouettes in place at night.
        let mut foliage = Rng(0x62c72);
        let (mut data, mut brush) = (Vec::new(), Vec::new());
        const BARK: f32 = 0.;
        const LEAF: f32 = 1.;
        const CROWN: f32 = 2.;
        let mut strip = |a: Vec3, b: Vec3, wa: Vec3, wb: Vec3, tint: f32, kind: f32| {
            let corners = [a - wa, a + wa, b - wb, b + wb];
            for i in [0, 1, 3, 0, 3, 2] {
                let p = corners[i];
                data.extend([p.x, p.y, p.z, tint]);
                brush.extend([(i % 2) as f32, (i / 2) as f32, kind]);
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
                strip(base, fork, right * width * 1.34, right * width, tint, BARK);
                strip(fork, top, right * width, right * width * 0.6, tint, BARK);
                let side = if i % 2 == 0 { 1. } else { -1. };
                let tip = fork + right * 1.35 * side + Vec3::Y * rng.range(1.1, 2.9);
                strip(fork, tip, right * width * 0.56, Vec3::ZERO, tint, BARK);
                // Broad strokes for the crowns and the lower bank of shrubs.
                for (center, span) in [(tip, 1.8), (base + right * side * 0.8, 1.2)] {
                    let wide = right * foliage.range(0.75, 1.65) * span;
                    let high = Vec3::Y * foliage.range(0.5, 1.1) * span;
                    strip(center - high, center + high, wide, wide, foliage.next(), CROWN);
                }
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
                        strip(root, mid, Vec3::ZERO, half, ink, LEAF);
                        strip(mid, tip, half, Vec3::ZERO, ink, LEAF);
                    }
                }
            }
        }
        Ok(Self {
            mesh: gfx::mesh(gl, &[(0, 4, &data), (1, 3, &brush)], None),
            paint: gfx::program(gl, "grove", &(HEAD.to_owned() + VS), &(HEAD.to_owned() + FS))?,
        })
    }

    pub fn draw(&self, gl: &GL, vp: &Mat4, cam: Vec3, sky: &crate::light::Sky) {
        self.paint.bind(gl).m4("uVP", vp).v3("uCam", cam).f("uMist", sky.mist).f("uDay", sky.day).i("uPaint", 5);
        self.mesh.draw(gl, GL::TRIANGLES);
    }
}

const VS: &str = r#"
layout(location=0) in vec4 a;
layout(location=1) in vec3 aBrush;
uniform mat4 uVP;
uniform float uDay;
out vec4 v;
out vec3 brush;
void main() {
  v=a; brush=aBrush;
  gl_Position=uVP*vec4(a.xyz,1.);
  if (brush.z>1.5 && uDay==0.) gl_Position=vec4(2.,0.,0.,1.);
}
"#;

const FS: &str = r#"
in vec4 v;
in vec3 brush;
uniform float uMist, uDay;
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
  float back=1.-smoothstep(-4.,-0.5,side);
  float contrast=back*(0.63-0.32*haze);
  vec3 col=mix(vec3(0.005,0.014,0.036),vec3(0.024,0.052,0.087),0.63*haze+0.36*ink);
  float alpha=uMist*contrast*v.w;
  if (uDay>0.) {
    vec3 grove;
    if (brush.z>1.5) {
      // Break up each bank of leaves into clumps with a sunlit upper edge.
      vec2 q=brush.xy*2.-1.;
      vec2 chips=texture(uPaint,q*vec2(0.64,0.38)+v.w).rg-0.5;
      float edge=length(q)+0.58*chips.y+0.22*chips.x;
      if (edge>0.80) discard;
      float top=q.y+0.68*chips.y+0.46*v.w;
      grove=mix(vec3(0.026,0.135,0.103),vec3(0.10,0.29,0.12),step(0.37,top));
      grove=mix(grove,vec3(0.38,0.56,0.14),step(0.86,top));
      alpha=0.;
    } else if (brush.z>0.5) {
      grove=mix(vec3(0.018,0.084,0.079),vec3(0.14,0.32,0.095),step(0.85,ink+v.w*0.56));
      grove*=0.74+0.47*step(0.5,brush.x);
    } else {
      float sun=brush.x+0.36*ink+0.18*v.w;
      grove=mix(vec3(0.033,0.058,0.064),vec3(0.144,0.137,0.084),step(0.84,sun));
      grove+=vec3(0.18,0.13,0.056)*step(1.18,sun);
    }
    grove=mix(grove,vec3(0.33,0.60,0.54),0.09+0.62*haze+0.19*uMist);
    col=mix(col,grove,uDay);
    alpha=mix(alpha,back*(0.97-0.34*haze-0.28*uMist),uDay);
  }
  o=vec4(col,alpha);
  oG=vec4(0.);
}
"#;
