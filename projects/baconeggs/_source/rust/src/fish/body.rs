//! The shoal. Each fish is lofted from a few profile points, with its nose toward +x and its back toward +y.
//! Fins are thin closed blades, so the same mesh works for the paint, ink and shadow passes.

use std::collections::HashMap;

use glam::{vec2, vec3, Vec2, Vec3};

use crate::{PI, TAU};

/// Colours of one coat: back, sides, belly, markings and fins.
pub type Coat = [u32; 5];

pub struct Species {
    #[cfg_attr(not(test), allow(dead_code))]
    pub name: &'static str,
    /// Nose to the root of the tail.
    pub len: f32,
    /// Distance from the nose (0 to 1), back, belly and half width.
    profile: &'static [[f32; 4]],
    /// Distance from the nose, height and radius.
    eye: [f32; 3],
    mouth: f32,
    /// Length, half angle and how deeply it forks. `veil` splits it into two drifting halves.
    tail: [f32; 3],
    veil: f32,
    /// Start, end, height and number of spines.
    dorsal: [f32; 4],
    anal: [f32; 3],
    pectoral: f32,
    /// Number on each side, and their length.
    whiskers: (usize, f32),
    spikes: bool,
    /// How far it swells when it gets a fright.
    pub puff: f32,
    pub coats: &'static [Coat],
}

pub const SPECIES: [Species; 7] = [
    Species {
        name: "trout",
        len: 1.04,
        profile: &[[0., 0.05, 0.05, 0.045], [0.14, 0.125, 0.115, 0.095], [0.40, 0.175, 0.170, 0.120], [0.72, 0.115, 0.115, 0.070], [0.93, 0.056, 0.056, 0.030], [1., 0.060, 0.060, 0.022]],
        eye: [0.155, 0.050, 0.068],
        mouth: 0.058,
        tail: [0.30, 0.66, 0.32],
        veil: 0.,
        dorsal: [0.38, 0.60, 0.15, 0.],
        anal: [0.66, 0.82, 0.10],
        pectoral: 0.21,
        whiskers: (0, 0.),
        spikes: false,
        puff: 0.07,
        coats: &[[0x5c7a45, 0xb9c39a, 0xf6ecd4, 0xf0708a, 0xd98a52], [0x6b5330, 0xd9a24e, 0xffe9b4, 0xd6402c, 0xc96a36]],
    },
    Species {
        name: "koi",
        len: 1.02,
        profile: &[[0., 0.05, 0.05, 0.05], [0.14, 0.140, 0.120, 0.125], [0.38, 0.190, 0.180, 0.160], [0.70, 0.125, 0.125, 0.090], [0.93, 0.060, 0.060, 0.034], [1., 0.062, 0.062, 0.024]],
        eye: [0.165, 0.050, 0.066],
        mouth: 0.066,
        tail: [0.38, 0.60, 0.50],
        veil: 0.,
        dorsal: [0.30, 0.68, 0.15, 0.],
        anal: [0.68, 0.82, 0.13],
        pectoral: 0.28,
        whiskers: (1, 0.13),
        spikes: false,
        puff: 0.07,
        coats: &[[0xfff3df, 0xfff8ea, 0xfffaf0, 0xf0501c, 0xffe3c8], [0xffb52e, 0xffcf55, 0xffefb4, 0x35222c, 0xffc55e], [0x2f2a3a, 0xf7efe4, 0xfffaf0, 0xe8401c, 0xd8cfd6]],
    },
    Species {
        name: "bluegill",
        len: 0.84,
        profile: &[[0., 0.05, 0.05, 0.045], [0.14, 0.170, 0.150, 0.090], [0.42, 0.290, 0.265, 0.125], [0.72, 0.185, 0.175, 0.075], [0.93, 0.065, 0.065, 0.030], [1., 0.068, 0.068, 0.022]],
        eye: [0.185, 0.060, 0.076],
        mouth: 0.056,
        tail: [0.27, 0.62, 0.28],
        veil: 0.,
        dorsal: [0.30, 0.82, 0.14, 8.],
        anal: [0.58, 0.82, 0.14],
        pectoral: 0.24,
        whiskers: (0, 0.),
        spikes: false,
        puff: 0.08,
        coats: &[[0x2f5a78, 0x5aa9b8, 0xff9a3c, 0x1d3550, 0x467f9c], [0x4b6a35, 0xa5bd4e, 0xffc94a, 0x2a4530, 0x8a9a3c]],
    },
    Species {
        name: "pufferfish",
        len: 0.76,
        profile: &[[0., 0.06, 0.06, 0.06], [0.14, 0.160, 0.150, 0.160], [0.42, 0.225, 0.255, 0.225], [0.74, 0.130, 0.130, 0.110], [0.93, 0.060, 0.060, 0.040], [1., 0.060, 0.060, 0.024]],
        eye: [0.215, 0.085, 0.094],
        mouth: 0.062,
        tail: [0.21, 0.50, 0.],
        veil: 0.,
        dorsal: [0.66, 0.84, 0.12, 0.],
        anal: [0.68, 0.84, 0.09],
        pectoral: 0.20,
        whiskers: (0, 0.),
        spikes: true,
        puff: 0.72,
        coats: &[[0xc98a2c, 0xf2c75a, 0xfff7e2, 0x54351f, 0xffb43c], [0x4b7f78, 0x9fd0b0, 0xfffbe8, 0x24443f, 0xffc35c]],
    },
    Species {
        name: "catfish",
        len: 1.06,
        profile: &[[0., 0.055, 0.050, 0.100], [0.10, 0.115, 0.095, 0.185], [0.27, 0.155, 0.130, 0.195], [0.52, 0.145, 0.145, 0.125], [0.80, 0.090, 0.090, 0.060], [0.94, 0.060, 0.060, 0.032], [1., 0.062, 0.062, 0.022]],
        eye: [0.160, 0.062, 0.058],
        mouth: 0.086,
        tail: [0.30, 0.62, 0.45],
        veil: 0.,
        dorsal: [0.32, 0.46, 0.18, 0.],
        anal: [0.54, 0.86, 0.11],
        pectoral: 0.22,
        whiskers: (3, 0.44),
        spikes: false,
        puff: 0.07,
        coats: &[[0x4b4a60, 0x7d7f92, 0xf0e4d8, 0x2d2b40, 0x5d5a70], [0x6e4a34, 0xb08455, 0xf7e6c4, 0x41281f, 0x855a3c]],
    },
    Species {
        name: "goldfish",
        len: 0.72,
        profile: &[[0., 0.055, 0.055, 0.055], [0.14, 0.160, 0.150, 0.135], [0.42, 0.255, 0.265, 0.205], [0.74, 0.140, 0.140, 0.095], [0.93, 0.066, 0.066, 0.036], [1., 0.068, 0.068, 0.024]],
        eye: [0.205, 0.055, 0.092],
        mouth: 0.058,
        tail: [0.52, 0.66, 0.46],
        veil: 0.34,
        dorsal: [0.30, 0.66, 0.23, 0.],
        anal: [0.66, 0.84, 0.16],
        pectoral: 0.20,
        whiskers: (0, 0.),
        spikes: false,
        puff: 0.09,
        coats: &[[0xe8541a, 0xff8f26, 0xffd873, 0xffc04a, 0xffa94a], [0x2c2634, 0x55485c, 0xc98a4c, 0x191420, 0x4a3f52], [0xe23a24, 0xfff4ea, 0xfff9f0, 0xe8421f, 0xffe0d2]],
    },
    Species {
        name: "clownfish",
        len: 0.82,
        profile: &[[0., 0.05, 0.05, 0.05], [0.14, 0.155, 0.140, 0.105], [0.42, 0.235, 0.225, 0.145], [0.74, 0.160, 0.160, 0.088], [0.93, 0.082, 0.082, 0.036], [1., 0.080, 0.080, 0.024]],
        eye: [0.180, 0.055, 0.074],
        mouth: 0.060,
        tail: [0.24, 0.56, 0.],
        veil: 0.,
        dorsal: [0.30, 0.84, 0.13, 2.],
        anal: [0.62, 0.84, 0.13],
        pectoral: 0.24,
        whiskers: (0, 0.),
        spikes: false,
        puff: 0.08,
        coats: &[[0xe85512, 0xff7d1e, 0xffa53e, 0xfff8ee, 0xff8a26], [0x3a2434, 0x59354a, 0x8a4a4a, 0xfff8ee, 0xffb43c]],
    },
];

/// The parts, in drawing order. Each has its own pen and a few have their own movement.
pub const BODY: usize = 0;
pub const FINS: usize = 1;
pub const PADDLES: usize = 2;
pub const EYES: usize = 3;
pub const LIPS: usize = 4;
pub const TRIM: usize = 5;
pub const PARTS: usize = 6;

/// The middle of the body sits a little behind the origin, where a fish balances.
const NOSE: f32 = 0.52;

#[derive(Default)]
pub struct Skin {
    pub pos: Vec<f32>,
    pub nrm: Vec<f32>,
    pub uv: Vec<f32>,
    pub idx: Vec<u32>,
}

impl Skin {
    fn at(&self, i: usize) -> Vec3 {
        Vec3::from_slice(&self.pos[i * 3..])
    }

    /// A grid of points, closed round `cols` when `wrap` is set. Turned so its faces look outward.
    pub fn sheet(&mut self, rows: usize, cols: usize, wrap: bool, point: impl Fn(usize, usize) -> (Vec3, Vec2)) {
        let (base, first) = ((self.pos.len() / 3) as u32, self.idx.len());
        for j in 0..=rows {
            for i in 0..=cols {
                let (p, uv) = point(j, if wrap { i % cols } else { i });
                self.pos.extend(p.to_array());
                self.uv.extend(uv.to_array());
            }
        }
        let w = cols as u32 + 1;
        for j in 0..rows as u32 {
            for i in 0..cols as u32 {
                let a = base + j * w + i;
                self.idx.extend([a, a + 1, a + w, a + w, a + 1, a + w + 1]);
            }
        }
        let volume: f32 = self.idx[first..].chunks_exact(3).map(|t| {
            let [a, b, c] = [0, 1, 2].map(|k| self.at(t[k] as usize));
            a.dot(b.cross(c))
        }).sum();
        // measured from the middle, so a part off to one side doesn't fool the sign
        let n = (self.pos.len() / 3) as u32 - base;
        let mid = (base..base + n).map(|i| self.at(i as usize)).sum::<Vec3>() / n as f32;
        let drift: Vec3 = self.idx[first..].chunks_exact(3).map(|t| {
            let [a, b, c] = [0, 1, 2].map(|k| self.at(t[k] as usize));
            (b - a).cross(c - a)
        }).sum();
        if volume - mid.dot(drift) < 0. {
            for t in self.idx[first..].chunks_exact_mut(3) { t.swap(1, 2); }
        }
    }

    /// Two faces that meet along their free edges. `mid` gives the middle of the blade; `side` is its normal.
    pub fn blade(&mut self, n: usize, m: usize, side: Vec3, thick: f32, mid: impl Fn(f32, f32) -> Vec3) {
        // the far half of the columns runs back along the other face
        self.sheet(m, 2 * n, true, |k, i| {
            let v = (PI * 0.5 * k as f32 / m as f32).sin();
            let (i, s) = if i <= n { (i, 1.) } else { (2 * n - i, -1.) };
            let u = i as f32 / n as f32;
            let fat = thick * (1. - v * v).max(0.).sqrt() * (PI * u).sin().max(0.).sqrt();
            (mid(u, v) + side * (s * fat), vec2(u, v))
        });
    }

    pub fn ball(&mut self, c: Vec3, r: Vec3, sides: usize, uv: impl Fn(Vec3) -> Vec2) {
        self.sheet(sides / 2, sides, true, |j, i| {
            let (s, y) = (PI * 2. * j as f32 / sides as f32).sin_cos();
            let (a, b) = (TAU * i as f32 / sides as f32).sin_cos();
            let p = vec3(b * s, y, a * s);
            (c + p * r, uv(p))
        });
    }

    pub fn tube(&mut self, rows: usize, sides: usize, path: impl Fn(f32) -> Vec3, radius: impl Fn(f32) -> f32) {
        self.sheet(rows, sides, true, |j, i| {
            let t = j as f32 / rows as f32;
            let way = (path((t + 0.02).min(1.)) - path((t - 0.02).max(0.))).normalize_or(Vec3::X);
            let a = way.any_orthonormal_vector();
            let (s, c) = (TAU * i as f32 / sides as f32).sin_cos();
            (path(t) + (a * c + way.cross(a) * s) * radius(t), vec2(3., t))
        });
    }

    /// Smooth normals. Points in the same place share one, so there are no seams.
    pub fn finish(mut self) -> Skin {
        let key = |p: Vec3| (p * 20_000.).round().as_ivec3();
        let mut sums: HashMap<glam::IVec3, Vec3> = HashMap::new();
        for t in self.idx.chunks_exact(3) {
            let p = [0, 1, 2].map(|k| self.at(t[k] as usize));
            let n = (p[1] - p[0]).cross(p[2] - p[0]);
            for v in p { *sums.entry(key(v)).or_default() += n; }
        }
        self.nrm = (0..self.pos.len() / 3).flat_map(|i| sums.get(&key(self.at(i))).copied().unwrap_or(Vec3::Y).normalize_or(Vec3::Y).to_array()).collect();
        self
    }
}

impl Species {
    /// Back, belly and half width at a distance `t` from the nose, through the profile points without a kink.
    pub fn girth(&self, t: f32) -> Vec3 {
        let p = self.profile;
        let i = p.iter().rposition(|k| t >= k[0]).unwrap_or(0).min(p.len() - 2);
        let at = |k: usize| Vec3::new(p[k][1], p[k][2], p[k][3]);
        let slope = |k: usize| {
            let (a, b) = (k.saturating_sub(1), (k + 1).min(p.len() - 1));
            (at(b) - at(a)) / (p[b][0] - p[a][0])
        };
        let h = p[i + 1][0] - p[i][0];
        let u = ((t - p[i][0]) / h).clamp(0., 1.);
        let (a, b, c) = (2. * u * u * u - 3. * u * u + 1., u * u * u - 2. * u * u + u, u * u * u - u * u);
        at(i) * a + slope(i) * (h * b) + at(i + 1) * (1. - a) + slope(i + 1) * (h * c)
    }

    pub fn x(&self, t: f32) -> f32 {
        self.len * (NOSE - t)
    }

    /// Half its thickness when it is lying on its side.
    pub fn flat(&self) -> f32 {
        self.girth(0.4).z
    }

    pub fn eye(&self) -> Vec3 {
        let [t, y, r] = self.eye;
        vec3(self.x(t), y, self.girth(t).z - 0.30 * r)
    }

    pub fn paddle(&self) -> Vec3 {
        let g = self.girth(0.32);
        vec3(self.x(0.32), -0.34 * g.y, g.z * 0.90)
    }

    pub fn mouth(&self) -> Vec3 {
        vec3(self.x(0.) - 0.010, -0.012, 0.)
    }

    pub fn build(&self) -> [Skin; PARTS] {
        let mut parts: [Skin; PARTS] = Default::default();
        // The ends are rounded off rather than brought to a point.
        parts[BODY].sheet(52, 32, true, |j, i| {
            let u = j as f32 / 52.;
            let t = u * (0.45 + 0.55 * u);
            let nose = (1. - (1. - (t / 0.085).min(1.)).powi(2)).max(0.).sqrt();
            let end = (1. - ((t - 0.975).max(0.) / 0.025).powi(2)).max(0.).sqrt();
            let g = self.girth(t) * nose * end;
            let (s, c) = (TAU * i as f32 / 32.).sin_cos();
            (vec3(self.x(t), if c > 0. { g.x } else { g.y } * c, g.z * s), vec2(t, c))
        });

        let root = self.girth(0.97);
        let [length, spread, fork] = self.tail;
        let lobes: &[f32] = if self.veil > 0. { &[-1., 1.] } else { &[0.] };
        for lobe in lobes {
            let side = vec3(0., -self.veil * lobe, 1.).normalize();
            parts[FINS].blade(20, 9, side, 0.014, |u, v| {
                let a = u * 2. - 1.;
                let reach = length * (1. - fork * (1. - a.abs().powf(1.35)));
                let angle = a * spread;
                let flow = self.veil * lobe * v * (0.20 + 0.28 * v) * (1. - 0.45 * a * a);
                vec3(self.x(0.965) - angle.cos() * reach * v, a * root.x * 0.86 + angle.sin() * reach * v, flow)
            });
        }
        let crest = |parts: &mut [Skin; PARTS], [from, to, height, spines]: [f32; 4], up: f32| {
            parts[FINS].blade(26, 6, Vec3::Z, 0.013, |u, v| {
                let t = from + (to - from) * u;
                let g = self.girth(t);
                let foot = if up > 0. { g.x } else { g.y };
                let lobe = (PI * u.powf(0.72)).sin().max(0.).powf(0.6);
                let jag = if spines > 0. { 0.72 + 0.28 * (PI * (u * spines).fract()).sin().abs() } else { 1. };
                let h = height * lobe * jag;
                vec3(self.x(t) - 0.62 * h * v, up * (foot * 0.90 + h * v), 0.)
            });
        };
        crest(&mut parts, self.dorsal, 1.);
        crest(&mut parts, [self.anal[0], self.anal[1], self.anal[2], 0.], -1.);

        let hinge = self.paddle();
        for s in [-1., 1.] {
            parts[PADDLES].blade(12, 7, vec3(0.34, 0.20, s).normalize(), 0.012, |u, v| {
                let a = -0.62 + 1.18 * u;
                let r = self.pectoral * v * (0.72 + 0.28 * (PI * u).sin());
                let out = vec3(-a.cos(), a.sin() - 0.34, 0.);
                hinge * vec3(1., 1., s) + vec3(0., (u - 0.5) * 0.07 * (1. - v), 0.) + out * r + Vec3::Z * (s * 0.36 * r)
            });
            let eye = self.eye();
            let r = self.eye[2];
            parts[EYES].ball(eye * vec3(1., 1., s), vec3(r, r, r * 0.86), 20, |p| vec2(p.x, p.y));
            for k in 0..self.whiskers.0 {
                let (m, k) = (self.mouth(), k as f32);
                let start = vec3(m.x - 0.05 - 0.035 * k, m.y + 0.02 - 0.03 * k, s * self.girth(0.05 + 0.03 * k).z * 0.72);
                let length = self.whiskers.1 * (1. - 0.24 * k);
                parts[TRIM].tube(14, 7, |t| start + vec3(0.10 - 0.52 * t * t, -0.10 * (PI * t).sin() - 0.18 * k * t, s * 0.66 * t) * length, |t| 0.016 * (1. - 0.82 * t));
            }
        }

        // a fat pair of lips round a dark O
        let (m, r) = (self.mouth(), self.mouth);
        parts[LIPS].sheet(20, 12, true, |j, i| {
            let (s, c) = (TAU * j as f32 / 20.).sin_cos();
            let (b, a) = (TAU * i as f32 / 12.).sin_cos();
            let ring = r * (1. + 0.40 * a);
            (m + vec3(r * 0.46 * b, c * ring, s * ring * 1.08), vec2(0., a))
        });
        parts[LIPS].ball(m - Vec3::X * 0.004, vec3(0.012, r * 0.92, r), 14, |_| vec2(2., 0.));

        if self.spikes {
            for k in 0..78 {
                // an even scatter, leaving the face alone
                let t = 0.25 + 0.54 * ((k as f32 * 0.618_034).fract());
                let a = k as f32 * 2.399_963;
                let g = self.girth(t);
                let (s, c) = a.sin_cos();
                let foot = vec3(self.x(t), if c > 0. { g.x } else { g.y } * c, g.z * s);
                let out = vec3(-0.25, c / g.x.max(0.05), s / g.z.max(0.05)).normalize();
                parts[TRIM].tube(3, 5, |q| foot + out * (0.066 * q - 0.008), |q| 0.015 * (1. - q));
            }
        }
        parts.map(Skin::finish)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_fish_is_closed_faces_outward_and_fits_in_the_pan() {
        for s in &SPECIES {
            let parts = s.build();
            let (mut lo, mut hi) = (Vec3::MAX, Vec3::MIN);
            for (k, skin) in parts.iter().enumerate() {
                assert!(skin.pos.iter().chain(&skin.nrm).all(|v| v.is_finite()), "{} {k}", s.name);
                assert_eq!(skin.pos.len(), skin.nrm.len());
                assert_eq!(skin.pos.len() / 3, skin.uv.len() / 2);
                for i in 0..skin.pos.len() / 3 {
                    lo = lo.min(skin.at(i));
                    hi = hi.max(skin.at(i));
                }
            }
            assert!((0.9..1.62).contains(&(hi.x - lo.x)), "{}: {}", s.name, hi.x - lo.x);
            // the body's normals point away from its axis
            let body = &parts[BODY];
            let out = (0..body.pos.len() / 3).filter(|&i| {
                let (p, n) = (body.at(i), Vec3::from_slice(&body.nrm[i * 3..]));
                p.with_x(0.).length() > 0.05 && n.with_x(0.).dot(p.with_x(0.)) < 0.
            }).count();
            assert_eq!(out, 0, "{}", s.name);
            for (c, skin) in [(s.eye(), &parts[EYES])] {
                let right: Vec<_> = (0..skin.pos.len() / 3).filter(|&i| skin.at(i).z > 0.).collect();
                assert!(right.iter().all(|&i| Vec3::from_slice(&skin.nrm[i * 3..]).dot(skin.at(i) - c) > 0.), "{}", s.name);
            }
        }
    }
}
