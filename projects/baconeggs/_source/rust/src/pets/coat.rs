//! Loft rings along the spine, legs and tail. The same vertices go to the
//! depth, paint and ink passes. UV.x identifies the run and distance along
//! it, UV.y goes from the underside to the crest of the coat.

use super::{Animal, Fur, PI, TAU};
use glam::{vec3, Vec3, Vec4};

pub(super) struct Coat {
    pub vertices: Vec<[f32; 8]>,
    pub indices: Vec<u32>,
    topology: bool,
}

impl Coat {
    fn sweep(&mut self, tag: f32, rows: usize, sides: usize, axis: Vec3, shape: impl Fn(f32) -> Vec4) {
        let base = self.vertices.len();
        let mut up = axis;
        let dt = 1. / rows as f32;
        for j in 0..=rows {
            let t = j as f32 * dt;
            let p = shape(t);
            let way = (shape((t + dt).min(1.)) - shape((t - dt).max(0.))).truncate().normalize_or(Vec3::X);
            let across = way.cross(up).normalize_or(way.any_orthonormal_vector());
            up = across.cross(way);
            for i in 0..sides {
                let (s, c) = (TAU * i as f32 / sides as f32).sin_cos();
                let radial = up * c + across * s;
                // Break the silhouette in scallops along the back and the brush.
                let tuft = if tag == 0. || tag == 4. {
                    0.052 * (t * 37. + s * 9. + c * 13.).sin().max(0.).powi(3)
                } else {
                    0.
                };
                let at = p.truncate() + radial * p.w.max(0.001) * (1. + tuft);
                self.vertices.push([at.x, at.y.max(-0.004), at.z, 0., 0., 0., tag + t * 0.999, c]);
            }
        }
        // Use the actual profile for normals, including the folds near the ankles.
        let index = |row: usize, i: usize| base + row * sides + i % sides;
        for j in 0..=rows {
            for i in 0..sides {
                let pos = |j, i| Vec3::from_slice(&self.vertices[index(j, i)]);
                let round = pos(j, i + 1) - pos(j, i + sides - 1);
                let along = pos((j + 1).min(rows), i) - pos(j.saturating_sub(1), i);
                let n = round.cross(along).normalize_or(Vec3::Y);
                let a = index(j, i);
                self.vertices[a][3..6].copy_from_slice(&n.to_array());
                if j < rows && self.topology {
                    let (a, b, s) = (a as u32, index(j, i + 1) as u32, sides as u32);
                    self.indices.extend([a, b, a + s, a + s, b, b + s]);
                }
            }
        }
    }

    pub fn pose(pet: &Animal, fur: Fur, topology: bool) -> Self {
        let mut skin = Self {
            topology,
            vertices: Vec::with_capacity(3600),
            indices: if topology { Vec::with_capacity(21000) } else { Vec::new() },
        };
        let (hip, chest, curl) = (pet.hip, pet.chest, pet.curl);
        let at = pet.head.w_axis.truncate();
        // The ribcage swings back from the paws, rounding into a crescent.
        skin.sweep(0., 40, 28, Vec3::Y, |t| {
            let u = (t - 0.2) / 0.6;
            let k = u.clamp(0., 1.);
            let (cap, taper) = ((u - k) * (1.5 * PI)).sin_cos();
            let angle = -1.30 + 2.23 * k;
            let (s, c) = angle.sin_cos();
            let mut p = hip.lerp(chest, k);
            // Continue along each tangent to round the ends of the spine.
            p.x = (1. - curl) * (-0.39 + (0.75 + 0.105 * pet.stretch) * k + 0.25 * cap)
                + curl * (0.05 + 0.415 * s + 0.27 * cap * c) - 0.16 * pet.sitting * k;
            p.z = curl * (0.343 - 0.415 * c + 0.27 * cap * s);
            let arch = (PI * k).sin();
            p.y += (0.025 + 0.027 * curl) * arch * arch;
            let r = 0.272 + 0.055 * curl + 0.012 * pet.breath + 0.016 * (t * TAU).sin();
            p.extend(r * taper.max(0.))
        });
        // Throat under the chin, broad at the shoulder.
        skin.sweep(1., 12, 20, Vec3::Z, |t| {
            let p = chest.lerp(at, t);
            p.extend((0.25 - 0.048 * t) * (1. - (2. * t - 1.).powi(6)).max(0.).sqrt())
        });
        for side in [-1., 1.] {
            for front in [false, true] {
                let joint = if front { chest } else { hip };
                let paw = pet.paw(front, side);
                let reach = joint + vec3(0., 0.04, side * 0.144);
                // A round thigh, high hock and narrow ankle. The front elbow
                // bends the opposite way as the wrist folds under the chin.
                skin.sweep(2., 18, 12, Vec3::Z, |t| {
                    let mut p = reach.lerp(paw, t);
                    let bow = (t * PI).sin();
                    p.x += if front { -0.068 * bow } else { 0.086 * (TAU * t).sin() * bow * (1. - curl) };
                    p.z += side * 0.043 * bow * (1. - curl);
                    let r = 0.068 + (if front { 0.064 } else { 0.121 }) * (1. - super::smooth(0.18, 0.77, t));
                    p.extend(r * (1. - (t * 2. - 1.).powi(8)).max(0.).sqrt())
                });
                skin.sweep(3., 10, 12, Vec3::Y, |t| {
                    let a = (t - 0.5) * PI;
                    let dir = if front { vec3(1. - curl, 0., curl).normalize() } else { Vec3::X };
                    let p = paw + dir * (0.029 + 0.13 * a.sin());
                    p.extend(0.084 * a.cos())
                });
            }
        }
        let tail = tail(pet);
        skin.sweep(4., 40, 16, Vec3::Z, |u| {
            let plume = (PI * u).sin();
            let r = match fur {
                Fur::Ragdoll | Fur::Snow | Fur::Van => 0.09 + 0.061 * plume,
                Fur::SealPoint | Fur::Bengal => 0.072,
                Fur::Golden | Fur::Husky | Fur::Shiba => 0.094 + 0.091 * plume,
                Fur::Dalmatian | Fur::Beagle => 0.091 - 0.042 * u,
                Fur::Pied => 0.079 + 0.069 * plume,
                _ => 0.09,
            };
            tail[(u * 40.).round() as usize].extend(r * (1. - u.powi(12)).max(0.).sqrt())
        });
        skin
    }
}

// The resting curve goes round the hip to the toes. Turn each link toward
// its tangent in sequence so a full wag can fold without shortening the tail.
fn tail(pet: &Animal) -> [Vec3; 41] {
    let root = pet.hip + vec3(-0.15, 0.085, 0.);
    let twitch = 0.015 * pet.breath;
    let tucked = |u: f32| {
        let a = 1. - u;
        root * a.powi(3)
            + vec3(-0.64, 0.035, 0.7) * (3. * a * a * u)
            + vec3(-0.08, 0.116, 0.73) * (3. * a * u * u)
            + vec3(0.42, 0.137 + twitch, 0.83) * u.powi(3)
    };
    let perk = super::hold(pet.t, 4.5, 5.9, 8.8, 10.);
    let mut points = [root; 41];
    for j in 1..points.len() {
        let u = j as f32 / 40.;
        let wrap = super::smooth(0.12 * u, 0.9 + 0.1 * u, pet.tail);
        let wag = pet.wag * (pet.t * if pet.dog { 8.8 } else { 3.1 } - 2.1 * u).sin();
        let (yaw, lift) = if pet.dog {
            (0.73 * wag, 0.36 + (0.58 + 0.42 * perk) * u + 0.13 * wag)
        } else {
            (0.24 * wag, 0.84 + 1.48 * u + 0.12 * wag)
        };
        let link = tucked(u) - tucked(u - 0.025);
        let angle = yaw + (link.z.atan2(-link.x) - yaw) * wrap;
        let pitch = lift + (link.y.atan2(link.x.hypot(link.z)) - lift) * wrap;
        let length = 0.034 + (link.length() - 0.034) * wrap;
        let dir = vec3(-angle.cos() * pitch.cos(), pitch.sin(), angle.sin() * pitch.cos());
        points[j] = points[j - 1] + dir * length;
    }
    points
}
