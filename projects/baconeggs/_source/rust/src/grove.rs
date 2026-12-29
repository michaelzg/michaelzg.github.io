//! Low-contrast trunks and undergrowth just beyond the ring of firelight.
//! Cut paper shapes stand in two circles, visible by day or in the rain.

use crate::{gfx, guest::GROUND, shaders::HEAD, Rng, TAU};
use glam::{Mat4, Vec3};
use web_sys::WebGl2RenderingContext as GL;

const BARK: f32 = 0.;
const LEAF: f32 = 1.;
const CROWN: f32 = 2.;

pub struct Grove {
    mesh: gfx::Mesh,
    paint: gfx::Prog,
}

impl Grove {
    pub fn new(gl: &GL) -> Result<Self, String> {
        let (mut data, mut brush) = (Vec::new(), Vec::new());
        Self::plant(|a, b, wa, wb, tint, kind| {
            let corners = [a - wa, a + wa, b - wb, b + wb];
            for i in [0, 1, 3, 0, 3, 2] {
                let p = corners[i];
                data.extend([p.x, p.y, p.z, tint]);
                brush.extend([(i % 2) as f32, (i / 2) as f32, kind]);
            }
        });
        Ok(Self {
            mesh: gfx::mesh(gl, &[(0, 4, &data), (1, 3, &brush)], None),
            paint: gfx::program(gl, "grove", &(HEAD.to_owned() + VS), &(HEAD.to_owned() + FS))?,
        })
    }

    fn plant(mut strip: impl FnMut(Vec3, Vec3, Vec3, Vec3, f32, f32)) {
        let mut rng = Rng(0x1ba5c81);
        // A separate stream keeps the roots and the undergrowth in place.
        let mut foliage = Rng(0x62c72);
        for (r, n) in [(14.2, 46), (9.7, 29)] {
            for i in 0..n {
                let angle = TAU * (i as f32 + rng.next() * 0.86) / n as f32;
                let out = Vec3::new(angle.sin(), 0., angle.cos());
                let right = Vec3::Y.cross(out);
                let base = out * (r + rng.range(-1.3, 1.2)) + Vec3::Y * GROUND;
                // A standing visitor is about nine units high. In the opening
                // view only the foot of the tree shows above the ground.
                let width = right * rng.range(0.36, 0.84);
                let top = base + right * rng.range(-2.6, 2.6) + Vec3::Y * foliage.range(27., 39.);
                let tint = rng.range(0.3, 0.9);
                let flare = base.lerp(top, 0.045);
                let fork = base.lerp(top, foliage.range(0.18, 0.29)) + right * rng.range(-0.42, 0.42);
                strip(base, flare, width * 1.48, width, tint, BARK);
                strip(flare, fork, width, width * 0.84, tint, BARK);
                strip(fork, top, width * 0.84, Vec3::ZERO, tint, BARK);
                let side = if i % 2 == 0 { 1. } else { -1. };
                let tip = fork + right * foliage.range(2.6, 4.1) * side + Vec3::Y * rng.range(2.3, 4.9);
                strip(fork, tip, width * 0.56, Vec3::ZERO, tint, BARK);
                // Broad strokes for the crowns and the lower bank of shrubs.
                for (center, span) in [(top, 5.8), (tip, 3.7), (base + right * side * 0.8, 1.2)] {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_wide_hiker_shot_keeps_tree_roots_inside_the_far_plane() {
        use crate::{hiker::{Stone, Visit}, DEFAULT_TARGET, NEAR_FAR, PHI, SOCKETS, ZOOM};
        use glam::{Quat, Vec2};

        let mut roots = Vec::new();
        Grove::plant(|a, _, width, _, _, kind| {
            if kind == BARK && a.y == GROUND {
                roots.extend([a - width, a + width]);
            }
        });
        // The camera can retreat well beyond the manual zoom limit as
        // it follows the departing walker, especially near the horizon.
        let mut walk = Visit::new(Stone {
            node: 0, home: SOCKETS[1], rot: Quat::IDENTITY, shape: vec![Vec3::ZERO],
        }, 1., 0);
        for aspect in [1040. / 700., 1., 0.46] {
            for yaw in (0..16).map(|i| TAU * i as f32 / 16.) {
                let angles = Vec2::new(yaw, PHI.1);
                let eye = Quat::from_rotation_y(yaw) * Vec3::new(0., PHI.1.cos(), PHI.1.sin());
                for frame in 0..=83 {
                    walk.t = frame as f32 * 0.1;
                    let (at, r) = walk.framing(aspect, DEFAULT_TARGET, ZOOM.1 * 1.17, angles);
                    for root in &roots {
                        let depth = r + eye.dot(at - *root);
                        assert!(depth < NEAR_FAR.y, "tree at {root:?} clipped at t={} depth={depth}", walk.t);
                    }
                }
            }
        }
    }

    #[test]
    fn trees_dwarf_the_walker_and_flare_out_beyond_the_width_of_a_campfire_log() {
        let mut roots = 0;
        let mut tall = 0;
        Grove::plant(|a, b, wa, wb, _, kind| {
            if kind == BARK {
                if a.y == GROUND {
                    roots += 1;
                    assert!(wa.length() > 0.4 && wa.length() > wb.length());
                }
                if b.y - GROUND >= 2.5 * 9. {
                    tall += 1;
                }
            }
        });
        assert!(roots > 0);
        assert_eq!(tall, roots);
    }

    #[test]
    fn branches_join_the_trunk_and_taper_into_crowns() {
        let mut bark = Vec::new();
        let mut crowns = Vec::new();
        Grove::plant(|a, b, _, wb, _, kind| {
            if kind == BARK {
                bark.push((a, b, wb));
            } else if kind == CROWN {
                crowns.push(a.lerp(b, 0.5));
            }
        });
        for &(a, b, width) in &bark {
            assert!(a.y < b.y);
            assert!(a.y == GROUND || bark.iter().any(|&(_, end, _)| end == a));
            if !bark.iter().any(|&(start, _, _)| start == b) {
                assert_eq!(width, Vec3::ZERO);
                assert!(crowns.iter().any(|p| p.distance(b) < 0.0001));
            }
        }
    }
}
