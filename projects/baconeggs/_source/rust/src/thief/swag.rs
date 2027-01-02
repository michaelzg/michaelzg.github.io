//! What the raccoons bring with them. Modelled here rather than in Blender, so there is nothing more to download.

use glam::{vec2, vec3, Mat3, Mat4, Quat, Vec2, Vec3, Vec4};
use web_sys::WebGl2RenderingContext as GL;

use crate::fish::body::Skin;
use crate::gfx::{self, Prog};
use crate::{shaders, smooth, Piece, Pose, PI, TAU};

/// Parts from here up are painted by `swag.glsl`.
pub const FIRST: f32 = 20.;
/// How long the fishing rod is, and how far out the marshmallow sits.
pub const ROD: f32 = 2.55;
pub const FORK: f32 = 1.62;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Cone,
    Berry,
    Daisy,
    Spoon,
    Toadstool,
    /// An acorn's, for somebody small enough to wear it.
    Cap,
    Rod,
    /// A stick with a marshmallow on the end.
    Fork,
    Line,
}

const KINDS: usize = 9;

impl Kind {
    /// From where it's held to the ground, when it stands by itself.
    pub fn foot(self) -> f32 {
        match self { Kind::Cone => 0.155, Kind::Berry => 0.15, Kind::Daisy => 0.0, Kind::Spoon => 0.0, Kind::Toadstool => 0.165, _ => 0. }
    }

    /// Whether it lies down when it's put down.
    pub fn long(self) -> bool {
        matches!(self, Kind::Rod | Kind::Fork | Kind::Spoon | Kind::Daisy)
    }

    pub fn size(self) -> f32 {
        if self == Kind::Spoon { 1.3 } else { 1. }
    }
}

/// One of them, where it is now.
pub struct Prop {
    pub kind: Kind,
    pub model: Mat4,
    /// How done the marshmallow is: 1 golden, 2 a cinder, 3 eaten.
    pub toast: f32,
    pub bend: Option<Mat3>,
    /// How far out of the light it is, 1 being unseen.
    pub dim: f32,
}

/// What each part is made of. The shader goes by these.
const BARK: usize = 0;
const SCALES: usize = 1;
const BERRY: usize = 2;
const LEAF: usize = 3;
const PETAL: usize = 4;
const YOLK: usize = 5;
const METAL: usize = 6;
const SPOTS: usize = 7;
const STEM: usize = 8;
const ACORN: usize = 9;
const MALLOW: usize = 10;
const TWINE: usize = 11;

/// The pen each is drawn with.
pub const INK: [(f32, u32); 12] = [(1.6, 0x1c0e0c), (1.5, 0x1e0f0c), (1.6, 0x45060f), (1.2, 0x10260f), (1.2, 0x4a3a52), (1.2, 0x5a2a06), (1.5, 0x17151f), (1.7, 0x45060f), (1.5, 0x3a2420), (1.6, 0x24120a), (1.5, 0x4a2c24), (0.7, 0x2a1d1a)];

fn turn(a: f32) -> Quat {
    Quat::from_rotation_y(a)
}

/// Round about the y axis, from a profile of (radius, height) going up.
fn lathe(s: &mut Skin, rows: usize, sides: usize, profile: impl Fn(f32) -> Vec2) {
    s.sheet(rows, sides, true, |j, i| {
        let v = j as f32 / rows as f32;
        let (sn, c) = (TAU * i as f32 / sides as f32).sin_cos();
        let p = profile(v);
        (vec3(c * p.x, p.y, sn * p.x), vec2(i as f32 / sides as f32, v))
    });
}

/// A flattened lump, pushed out along x from a place on something and turned.
fn flake(s: &mut Skin, at: Vec3, rot: Quat, r: Vec3, sides: usize) {
    let first = s.pos.len();
    s.ball(Vec3::ZERO, Vec3::ONE, sides, |p| vec2(p.x * 0.5 + 0.5, p.z * 0.5 + 0.5));
    for p in s.pos[first..].chunks_exact_mut(3) {
        let v = at + rot * (Vec3::from_slice(p) * r);
        p.copy_from_slice(&v.to_array());
    }
}

impl Kind {
    fn build(self) -> Vec<(usize, Skin)> {
        let mut out: Vec<(usize, Skin)> = vec![];
        let mut part = |id: usize, make: &dyn Fn(&mut Skin)| {
            let mut s = Skin::default();
            make(&mut s);
            out.push((id, s.finish()));
        };
        // a stick is never quite straight
        let stick = |s: &mut Skin, long: f32, r: f32, bow: f32| {
            s.tube(18, 9, |t| vec3(bow * (PI * t).sin() + 0.012 * (t * 17.).sin(), long * t - 0.16, 0.008 * (t * 23.).cos()), |t| {
                r * (1. - 0.55 * t) * (1. + 0.10 * (t * 41.).sin()) * smooth(0., 0.012, t).max(0.02) * (1. - smooth(0.985, 1., t)).max(0.02)
            });
        };
        match self {
            Kind::Cone => part(SCALES, &|s| {
                lathe(s, 8, 12, |v| vec2(0.105 * (PI * v).sin().max(0.).powf(0.6), -0.15 + 0.32 * v));
                // scales in a spiral, each lapping the ones above
                for k in 0..62 {
                    let v = (k as f32 + 0.5) / 62.;
                    let a = k as f32 * 2.399_963;
                    let r = 0.128 * (PI * (0.10 + 0.84 * v)).sin().powf(0.62);
                    let flare = 0.35 - 1.0 * v;
                    let big = 0.055 * (1.05 - 0.55 * v);
                    flake(s, turn(a) * vec3(r, -0.135 + 0.285 * v, 0.), turn(a) * Quat::from_rotation_z(flare), vec3(big, 0.016, big * 0.86), 8);
                }
            }),
            Kind::Berry => {
                part(BERRY, &|s| lathe(s, 18, 22, |v| {
                    // pointed below, broad in the shoulder
                    let r = (PI * v).sin().max(0.).powf(0.55) * (0.55 + 0.60 * v);
                    vec2(0.142 * r, -0.155 + 0.285 * v - 0.03 * smooth(0.85, 1., v))
                }));
                part(LEAF, &|s| {
                    for k in 0..7 {
                        let a = TAU * k as f32 / 7. + 0.2;
                        flake(s, turn(a) * vec3(0.066, 0.118 - 0.008 * (k % 2) as f32, 0.), turn(a) * Quat::from_rotation_z(-0.30 - 0.16 * (k % 3) as f32), vec3(0.074, 0.009, 0.026), 8);
                    }
                    s.tube(5, 7, |t| vec3(0.03 * t * t, 0.11 + 0.10 * t, 0.), |t| 0.011 * (1. - smooth(0.93, 1., t)).max(0.05));
                });
            }
            Kind::Daisy => {
                part(LEAF, &|s| {
                    s.tube(12, 7, |t| vec3(0.03 * (t * 3.).sin(), -0.20 + 0.50 * t, 0.), |t| 0.013 * (1. - 0.25 * t) * smooth(0., 0.02, t).max(0.05));
                    flake(s, vec3(0.06, -0.06, 0.02), turn(0.4) * Quat::from_rotation_z(0.6), vec3(0.085, 0.008, 0.028), 8);
                    flake(s, vec3(-0.045, 0.02, 0.), turn(2.9) * Quat::from_rotation_z(0.7), vec3(0.07, 0.008, 0.024), 8);
                });
                // the face of it tips forward
                let face = Mat4::from_rotation_translation(Quat::from_rotation_x(0.95), vec3(0.005, 0.315, 0.015));
                part(PETAL, &|s| {
                    for k in 0..13 {
                        let a = TAU * k as f32 / 13.;
                        let first = s.pos.len();
                        flake(s, turn(a) * vec3(0.108, 0.005 * (k % 2) as f32, 0.), turn(a) * Quat::from_rotation_z(0.16 + 0.10 * (k % 3) as f32), vec3(0.082, 0.009, 0.029), 8);
                        for p in s.pos[first..].chunks_exact_mut(3) { let v = face.transform_point3(Vec3::from_slice(p)); p.copy_from_slice(&v.to_array()); }
                    }
                });
                part(YOLK, &|s| {
                    s.ball(Vec3::ZERO, vec3(0.052, 0.030, 0.052), 14, |p| vec2(p.x, p.z));
                    for p in s.pos.chunks_exact_mut(3) { let v = face.transform_point3(Vec3::from_slice(p) + Vec3::Y * 0.010); p.copy_from_slice(&v.to_array()); }
                });
            }
            Kind::Spoon => part(METAL, &|s| {
                // somebody at the campsite will be missing this
                s.sheet(16, 12, true, |j, i| {
                    let t = j as f32 / 16.;
                    let (sn, c) = (TAU * i as f32 / 12.).sin_cos();
                    let w = (0.012 + 0.014 * smooth(0.35, 0., t) + 0.006 * t) * smooth(0., 0.03, t).max(0.05);
                    (vec3(c * w, -0.26 + 0.34 * t, sn * 0.008 + 0.02 * (t * 3.1).sin()), vec2(3., t))
                });
                let bowl = |p: Vec3| vec3(p.x * 0.072 * (1. - 0.14 * p.y), 0.175 + p.y * 0.105, 0.03 - 0.042 * (1. - p.x * p.x - p.y * p.y).max(0.).sqrt());
                s.sheet(10, 22, true, |j, i| {
                    // out along the inside, over the rim and back along the outside
                    let v = j as f32 / 10. * 2.;
                    let (r, back) = if v <= 1. { (v, 0.) } else { (2. - v, 1.) };
                    let (sn, c) = (TAU * i as f32 / 22.).sin_cos();
                    (bowl(vec3(c * r, sn * r, 0.)) - Vec3::Z * 0.010 * back * (1. - 0.3 * r), vec2(r, 1. - back))
                });
            }),
            Kind::Toadstool => {
                part(STEM, &|s| lathe(s, 10, 14, |v| vec2((0.062 - 0.022 * smooth(0., 0.5, v) + 0.012 * smooth(0.7, 1., v)) * (PI * (0.06 + 0.5 * v)).sin().min(1.).max(0.2), -0.165 + 0.22 * v)));
                part(SPOTS, &|s| lathe(s, 14, 26, |v| {
                    // gills below, a dome above
                    if v < 0.3 { vec2(0.045 + 0.125 * (v / 0.3), 0.045 - 0.012 * (v / 0.3)) } else {
                        let a = (v - 0.3) / 0.7 * PI * 0.5;
                        vec2(0.175 * a.cos(), 0.038 + 0.120 * a.sin())
                    }
                }));
            }
            Kind::Cap => part(ACORN, &|s| {
                lathe(s, 14, 24, |v| {
                    if v < 0.25 { vec2(0.10 + 0.118 * (v / 0.25), 0.006 - 0.022 * (v / 0.25)) } else {
                        let a = (v - 0.25) / 0.75 * PI * 0.5;
                        vec2(0.218 * a.cos().max(0.).powf(0.8), -0.016 + 0.118 * a.sin())
                    }
                });
                s.tube(6, 8, |t| vec3(0.045 * t * t, 0.09 + 0.13 * t, 0.), |t| 0.024 * (1. - 0.25 * t) * (1. - smooth(0.94, 1., t)).max(0.05));
            }),
            Kind::Rod => part(BARK, &|s| {
                stick(s, ROD + 0.16, 0.036, 0.05);
                // a twig nobody trimmed
                s.tube(6, 7, |t| vec3(0.03 + 0.14 * t, 0.95 + 0.17 * t, 0.02), |t| 0.016 * (1. - 0.5 * t) * (1. - smooth(0.9, 1., t)).max(0.05));
            }),
            Kind::Fork => {
                part(BARK, &|s| {
                    stick(s, FORK + 0.26, 0.027, 0.04);
                    s.tube(6, 7, |t| vec3(0.03 - 0.10 * t, 0.62 + 0.13 * t, 0.), |t| 0.012 * (1. - 0.5 * t) * (1. - smooth(0.9, 1., t)).max(0.05));
                });
                part(MALLOW, &|s| lathe(s, 12, 18, |v| {
                    let y = 2. * v - 1.;
                    let y = y.signum() * y.abs().powf(0.7);
                    vec2(0.088 * (1. - y.abs().powf(6.)).max(0.).powf(0.34), FORK + 0.092 * y)
                }));
            }
            Kind::Line => {
                part(TWINE, &|s| s.sheet(22, 5, true, |j, i| {
                    let (sn, c) = (TAU * i as f32 / 5.).sin_cos();
                    (vec3(c, sn, j as f32 / 22.), vec2(3., j as f32 / 22.))
                }));
                // a bent twig for a hook, and the knot above it
                part(BARK, &|s| s.tube(16, 7, |t| {
                    let a = PI * 1.35 * smooth(0.35, 1., t);
                    vec3(0.045 - 0.045 * a.cos(), 0.06 - 0.10 * (t / 0.35).min(1.) - 0.050 * a.sin(), 0.)
                }, |t| 0.011 * (1. - 0.6 * smooth(0.5, 1., t)) * smooth(0., 0.03, t).max(0.05)));
            }
        }
        out
    }
}

/// The meshes, made the first time they're wanted, and the paint for them.
#[derive(Default)]
pub struct Swag {
    made: [Vec<Piece>; KINDS],
    prog: Option<Prog>,
}

impl Swag {
    pub fn unpack(&mut self, gl: &GL, kinds: impl IntoIterator<Item = Kind>) -> Result<(), String> {
        if self.prog.is_none() {
            self.prog = Some(gfx::program(gl, "swag", &shaders::cel_vs(), &shaders::swag_fs())?);
        }
        for kind in kinds {
            let made = &mut self.made[kind as usize];
            if made.is_empty() {
                made.extend(kind.build().iter().map(|(id, s)| Piece {
                    mesh: gfx::mesh(gl, &[(0, 3, &s.pos), (1, 3, &s.nrm), (2, 2, &s.uv)], Some(&s.idx)),
                    part: FIRST + *id as f32,
                }));
            }
        }
        Ok(())
    }

    pub fn paint<'a>(&'a self, gl: &'a GL) -> Option<gfx::U<'a>> {
        Some(self.prog.as_ref()?.bind(gl))
    }

    pub fn cast<'a>(&'a self, p: &Prop, out: &mut Vec<(&'a Piece, Pose)>) {
        for piece in &self.made[p.kind as usize] {
            let id = (piece.part - FIRST) as usize;
            if id == MALLOW && p.toast > 2.5 { continue; }
            // `wob` is free on anything that doesn't bend, so it says how done it is and how far out of the light
            let still = Pose { model: p.model, deform: Vec4::ZERO, wob: vec2(p.toast, p.dim), flop: Vec3::ZERO, limb: Mat3::IDENTITY };
            out.push((piece, match p.bend {
                Some(limb) if id == TWINE => Pose { deform: Vec4::new(4., 0.012, 0., 0.), limb, ..still },
                Some(limb) => {
                    let way = (limb.z_axis - limb.y_axis).normalize_or(Vec3::NEG_Y);
                    Pose { model: Mat4::from_rotation_translation(Quat::from_rotation_arc(Vec3::NEG_Y, way), limb.z_axis), ..still }
                }
                None => still,
            }));
        }
    }
}

/// How far out of the light something is.
pub fn dusk(at: Vec3) -> f32 {
    smooth(5.9, 9.0, at.with_y(0.).length())
}

#[cfg(test)]
#[test]
fn everything_they_bring_is_solid_and_the_right_way_out() {
    for kind in [Kind::Cone, Kind::Berry, Kind::Daisy, Kind::Spoon, Kind::Toadstool, Kind::Cap, Kind::Rod, Kind::Fork, Kind::Line] {
        for (id, s) in kind.build() {
            assert!(s.pos.iter().chain(&s.nrm).all(|v| v.is_finite()), "{kind:?} {id}");
            assert!(s.idx.len() / 3 < 8000, "{kind:?} {id} has {} triangles", s.idx.len() / 3);
            let p = |i: u32| Vec3::from_slice(&s.pos[i as usize * 3..]);
            let volume: f32 = s.idx.chunks_exact(3).map(|t| p(t[0]).dot(p(t[1]).cross(p(t[2])))).sum();
            assert!(volume > 0., "{kind:?} {id} is inside out");
        }
        if !kind.long() && kind.foot() > 0. {
            let low = kind.build().iter().flat_map(|(_, s)| s.pos.iter().skip(1).step_by(3).copied().collect::<Vec<_>>()).fold(f32::MAX, f32::min);
            assert!((low + kind.foot()).abs() < 0.02, "{kind:?} stands at {low}");
        }
    }
}
