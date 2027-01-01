//! Spent wood splits across the grain, then the unsupported strips fall. Cut
//! the actual Blender surface once so every grain line survives the break.
//! The depth, ink and colour passes all use the same rigid transformations.

use glam::{Mat4, Quat, Vec3};
use std::collections::HashMap;
use web_sys::WebGl2RenderingContext as GL;

use crate::{assets, gfx, Kind, Prim, Rng};

const SEAMS: [f32; 7] = [-1.39, -0.96, -0.38, -0.09, 0.42, 0.76, 1.32];
const COLS: usize = SEAMS.len() + 1;
pub const COUNT: usize = 6 * COLS;

// The first failure is off centre. The two ends hold for different lengths
// of time. Pieces belonging to one span start to tip together.
const RELEASE: [f32; COLS] = [2.56, 2.26, 1.88, 0.93, 1.22, 1.50, 1.62, 2.88];

/// Index an irregular transverse fracture and a strip around the section.
/// The waves are smaller than the narrowest gap between adjacent cuts.
fn piece(p: Vec3) -> usize {
    let x = p.x + 0.061 * (p.z * 14. + p.x * 4.).sin() + 0.024 * (p.z * 34. + 8. * p.y).sin() + 0.15 * p.y;
    let a = p.z.atan2(p.y + 0.080);
    let split = a + 0.094 * (5. * p.x + 2. * a).sin() + 0.033 * (p.x * 19.).sin();
    let row = if p.y < -0.185 && a.abs() > 1.98 {
        0
    } else if split < -0.91 {
        1
    } else if split < -0.27 {
        2
    } else if split < 0.58 {
        3
    } else if split < 1.26 {
        4
    } else {
        5
    };
    let skew = [-0.05, 0.08, -0.06, 0., 0.1, -0.12][row] * (x * 3.4 + 1.).cos();
    row * COLS + SEAMS.partition_point(|&cut| x + skew > cut)
}

#[derive(Default)]
struct Surface {
    pos: Vec<f32>,
    nrm: Vec<f32>,
    uv: Vec<f32>,
    id: Vec<f32>,
    pivot: Vec<f32>,
    idx: Vec<u32>,
}

impl Surface {
    fn vertex(&mut self, p: Vec3, n: Vec3, material: f32, edge: f32, id: usize) -> u32 {
        let i = self.id.len() as u32;
        self.pos.extend(p.to_array());
        self.nrm.extend(n.to_array());
        self.uv.extend([material, edge]);
        self.id.push(id as f32);
        i
    }
}

#[derive(Default)]
struct Chip {
    centre: Vec3,
    points: Vec<Vec3>,
    roll: f32,
    yaw: f32,
    pitch: f32,
    offset: Vec3,
    delay: f32,
    rest: f32,
}

/// Indices split at material boundaries in the GLB. Match edges by
/// position, so bark adjoining the split face stays part of one chip.
fn key(p: Vec3) -> [i32; 3] {
    (p * 100000.).round().as_ivec3().to_array()
}

pub struct Timber {
    pub whole: usize,
    pub broken: usize,
    chips: Vec<Chip>,
}

impl Timber {
    #[cfg(test)]
    pub fn fixture(source: &[assets::Prim]) -> Self {
        Self { whole: 0, broken: 1, chips: cut(source).1 }
    }

    pub fn new(gl: &GL, whole: usize, source: &[assets::Prim], meshes: &mut Vec<Vec<Prim>>) -> Self {
        let (s, chips) = cut(source);
        let mesh = gfx::mesh(
            gl,
            &[(0, 3, &s.pos), (1, 3, &s.nrm), (2, 2, &s.uv), (3, 1, &s.id), (4, 3, &s.pivot)],
            Some(&s.idx),
        );
        let broken = meshes.len();
        meshes.push(vec![Prim { mesh, kind: Kind::Wood(5.), half: Vec3::ZERO }]);
        Self { whole, broken, chips }
    }
}

fn cut(source: &[assets::Prim]) -> (Surface, Vec<Chip>) {
    let mut s = Surface::default();
    let mut faces: Vec<Vec<_>> = (0..COUNT).map(|_| Vec::new()).collect();
    for prim in source {
        let mat = match prim.material.as_str() {
            "M_Bark" => 0.,
            "M_Split" => 1.,
            _ => 2.,
        };
        for tri in prim.idx.as_chunks::<3>().0 {
            let v =
                [tri[0], tri[1], tri[2]].map(|i| (Vec3::from(prim.pos[i as usize]), Vec3::from(prim.nrm[i as usize])));
            let id = piece((v[0].0 + v[1].0 + v[2].0) / 3.);
            faces[id].push((v, mat));
        }
    }
    let mut rng = Rng(0x3141592);
    let mut chips = Vec::new();
    for (id, tris) in faces.into_iter().enumerate() {
        let (row, col) = (id / COLS, id % COLS);
        let mut chip = Chip::default();
        let start_uv = s.uv.len();
        let mut border = HashMap::new();
        let mut vertices = HashMap::new();
        for (v, mat) in tris {
            let ids = v.map(|(p, n)| {
                *vertices.entry((key(p), mat as u8)).or_insert_with(|| {
                    chip.points.push(p);
                    s.vertex(p, n, mat, 1., id)
                })
            });
            s.idx.extend(ids);
            for i in 0..3 {
                let j = (i + 1) % 3;
                let (a, b) = (v[i].0, v[j].0);
                if border.remove(&(key(b), key(a))).is_none() {
                    border.insert((key(a), key(b)), (a, b, ids[i], ids[j]));
                }
            }
        }
        // Close each char plate with rough, tapered interior faces. The
        // brightest hairlines follow precisely the edges about to separate.
        let c = chip.points.iter().sum::<Vec3>() / chip.points.len().max(1) as f32;
        let inward = Vec3::new(0., -c.y - 0.08, -c.z).normalize_or_zero();
        let depth = rng.range(0.075, 0.153);
        let inner = if row == 0 { c } else { c + inward * depth };
        chip.points.push(inner);
        for &(a, b, i, j) in border.values() {
            s.uv[2 * i as usize + 1] = 0.;
            s.uv[2 * j as usize + 1] = 0.;
            // A blunt lip, with one recessed face on the hot side. Keep
            // the ash-dark outside even on a chip that comes to rest on edge.
            let lip = |p: Vec3| p.lerp(inner, 0.34) + (inner - c) * 0.42;
            let (u, v) = (lip(a), lip(b));
            let n = (a - b).cross(u - b).normalize_or(Vec3::Y);
            let start = s.vertex(b, n, 3., 0., id);
            s.vertex(a, n, 3., 0., id);
            s.vertex(u, n, 3., 0.63, id);
            s.vertex(v, n, 3., 0.63, id);
            s.vertex(inner, (u - v).cross(inner - v).normalize_or(n), 3., 1., id);
            s.idx.extend([start, start + 1, start + 2, start, start + 2, start + 3, start + 3, start + 2, start + 4]);
            chip.points.extend([u, v]);
        }
        chip.centre = c.lerp(inner, 0.34);
        // Bark at the lips can lever outward and land flat. Broad pieces on
        // the crown hinge into the first gap before their other end gives way.
        let outer = row == 1 || row == 5;
        let sign = if row <= 2 { -1. } else { 1. };
        let at_end = col == 0 || col == COLS - 1;
        chip.delay = RELEASE[col] + [0., 0.15, 0.18, 0., 0.07, -0.23][row] + rng.range(-0.065, 0.065);
        // Fractional material encodes seconds to failure for the scorch
        // front. All vertices on a triangle belong to the same piece.
        for uv in s.uv[start_uv..].as_chunks_mut::<2>().0 {
            uv[0] += chip.delay * 0.1;
            s.pivot.extend(chip.centre.to_array());
        }
        chip.roll = if outer { -sign * rng.range(0.52, 2.25) } else { rng.range(-0.94, 0.91) };
        chip.yaw = rng.range(-0.89, 0.91);
        chip.pitch = rng.range(-0.32, 0.34);
        chip.offset = Vec3::new(
            -c.x * (if at_end { 0.179 } else { 0.105 }) + rng.range(-0.14, 0.16),
            0.,
            sign * rng.range(
                -0.07,
                if at_end {
                    0.16
                } else if outer {
                    0.37
                } else {
                    0.22
                },
            ),
        );
        chip.rest = if outer { -0.015 } else { rng.range(-0.018, 0.019) };
        chips.push(chip);
    }
    (s, chips)
}

impl Chip {
    /// The floor is measured in the log's frame. Find the actual lowest
    /// corner as a piece rolls. Never hoist an already embedded edge.
    fn floor(&self, rot: Quat, ground: f32) -> f32 {
        let up = rot.inverse() * Vec3::Y;
        let low = self.points.iter().map(|p| up.dot(*p - self.centre)).fold(f32::MAX, f32::min);
        ground + self.rest - low - self.centre.y
    }

    fn pose(&self, id: usize, time: f32, ground: f32, motion: f32, variation: f32) -> (Mat4, f32) {
        let (row, col) = (id / COLS, id % COLS);
        if row == 0 {
            return (Mat4::IDENTITY, f32::INFINITY);
        }
        let side = if col < 4 { -1. } else { 1. };
        let release = self.delay + 0.094 * side * variation;
        let dt = time - release;
        if dt <= 0. {
            return (Mat4::IDENTITY, f32::INFINITY);
        }

        let peel = row == 1 || row == 5;
        let tip = if peel { 0.055 } else { 0.145 };
        let duration = if peel { 0.18 } else { 0.22 } + (1. - motion) * 0.13;
        let fall = ((dt - tip) / duration).clamp(0., 1.);
        let after = (dt - tip - duration).max(0.);
        // Tip toward the fault, then snap free. Only a small, rapidly
        // damped second contact. Lateral motion loses speed in the ash.
        let hinge = (dt / tip).clamp(0., 1.).powi(2);
        let swing = hinge * (1. - fall);
        let rock = (after * 24.).sin() * (-12. * after).exp() * motion;
        let turn = 0.17 * hinge + 0.83 * fall + 0.19 * rock;
        let slip = 0.07 * hinge + 0.66 * fall + 0.27 * (1. - (-13. * after).exp());
        let rot = Quat::from_rotation_y(self.yaw * turn)
            * Quat::from_rotation_z(side * 0.21 * swing + self.pitch * turn)
            * Quat::from_rotation_x(self.roll * turn);
        let mut delta = self.offset * slip * (0.58 + 0.42 * motion);
        let limit = self.floor(rot, ground);
        let clearance = (-limit).max(0.);
        let tipped = (0.053 * hinge).min(clearance);
        delta.y = -tipped - (clearance - tipped) * fall * fall + 0.038 * rock.abs();
        (Mat4::from_rotation_translation(rot, self.centre + delta - rot * self.centre), release + tip + duration)
    }
}

pub struct Impact {
    pub at: Vec3,
    pub audible: bool,
}

/// One batch of fragments per generation. Keep the fallen coals in place
/// when the new split arrives. A second batch allows early manual replays.
pub struct Batch {
    pub node: usize,
    pub transforms: Vec<f32>,
    pub fuel: glam::Vec4,
    pub time: f32,
    pub age: f32,
    pub ground: f32,
}

impl Batch {
    pub fn new(node: usize) -> Self {
        Self { node, transforms: vec![0.; COUNT * 16], fuel: glam::Vec4::ZERO, time: 0., age: 0., ground: 0. }
    }

    pub fn fracture(&mut self, timber: &Timber, t: f32, ground: f32, motion: f32, variation: f32) -> Option<Impact> {
        let before = self.time;
        let mut impact = None;
        self.time = t;
        self.ground = ground;
        for (id, (chip, dest)) in timber.chips.iter().zip(self.transforms.as_chunks_mut::<16>().0).enumerate() {
            let (m, contact) = chip.pose(id, t, ground, motion, variation);
            dest.copy_from_slice(&m.to_cols_array());
            // A few distinct taps suffice. Fire on the exact frame a
            // chosen piece touches down, even when the timing varies.
            if before < contact && contact <= t {
                let (row, col) = (id / COLS, id % COLS);
                if matches!((row, col), (5, 3) | (4, 5) | (4, 1) | (3, 7)) {
                    impact = Some(Impact { at: m.transform_point3(chip.centre), audible: col == 3 || col == 1 });
                }
            }
        }
        impact
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_logs_keep_their_surface_and_each_piece_is_closed() {
        let scene = assets::load(include_bytes!("../../../models/campfire.bin")).unwrap();
        for name in ["Log1", "Log2"] {
            let log = scene.nodes.iter().find(|n| n.name == name).unwrap();
            let source = &scene.meshes[log.mesh.unwrap()];
            let (mesh, chips) = cut(source);
            assert_eq!(chips.len(), COUNT);
            assert_eq!(mesh.pivot.len(), mesh.pos.len());
            let mut exterior = 0;
            let mut edges = HashMap::new();
            let pos = mesh.pos.as_chunks::<3>().0;
            for tri in mesh.idx.as_chunks::<3>().0 {
                let id = mesh.id[tri[0] as usize];
                if mesh.uv[2 * tri[0] as usize] < 2.5 {
                    exterior += 3;
                }
                for i in 0..3 {
                    let a = tri[i] as usize;
                    let b = tri[(i + 1) % 3] as usize;
                    assert_eq!(mesh.id[a], id);
                    let (a, b) = (key(pos[a].into()), key(pos[b].into()));
                    *edges.entry((id as usize, a.min(b), a.max(b))).or_insert(0) += if a == b {
                        0
                    } else if a < b {
                        1
                    } else {
                        -1
                    };
                }
            }
            assert_eq!(exterior, source.iter().map(|p| p.idx.len()).sum::<usize>());
            assert!(edges.values().all(|v| *v == 0), "unsealed edge on {name}");
        }
    }

    #[test]
    fn chips_are_rigid_staggered_and_grounded_with_matching_impacts() {
        let scene = assets::load(include_bytes!("../../../models/campfire.bin")).unwrap();
        for name in ["Log1", "Log2"] {
            let log = scene.nodes.iter().find(|n| n.name == name).unwrap();
            let wood = Timber::fixture(&scene.meshes[log.mesh.unwrap()]);
            for (floor, motion, seed) in [(-0.14, 1., -1.), (-0.31, 0.18, 1.)] {
                let mut batch = Batch::new(0);
                let mut taps = Vec::new();
                for tick in 0..=80 {
                    let t = tick as f32 / 20.;
                    if let Some(hit) = batch.fracture(&wood, t, floor, motion, seed) {
                        assert!(hit.at.is_finite());
                        taps.push(hit.audible);
                    }
                    let mut moved = 0;
                    for (chip, cols) in wood.chips.iter().zip(batch.transforms.as_chunks::<16>().0) {
                        let m = Mat4::from_cols_array(cols);
                        if m == Mat4::IDENTITY {
                            continue;
                        }
                        moved += 1;
                        let r = glam::Mat3::from_mat4(m);
                        assert!((r.transpose() * r).abs_diff_eq(glam::Mat3::IDENTITY, 0.00001));
                        if tick == 80 {
                            let low = chip.points.iter().map(|&p| m.transform_point3(p).y).fold(f32::MAX, f32::min);
                            assert!(low <= floor + 0.025, "{name}: bottom {low} ground {floor}");
                        }
                    }
                    match tick {
                        0 => assert_eq!(moved, 0),
                        32 => assert!((4..30).contains(&moved)),
                        80 => assert_eq!(moved, COUNT - COLS),
                        _ => (),
                    }
                }
                assert_eq!(taps, [true, false, true, false]);
            }
        }
    }
}
