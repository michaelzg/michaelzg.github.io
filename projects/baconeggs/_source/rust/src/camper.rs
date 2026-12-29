//! The hand poses and facial expressions share shape keys across the colour,
//! ink and shadow passes.

use glam::{Mat3, Mat4, Quat, Vec2, Vec3, Vec4};
use web_sys::WebGl2RenderingContext as GL;

use crate::{gfx, Piece, Pose};

pub fn load(gl: &GL, bytes: &[u8], props: &[&str]) -> Result<Vec<Piece>, String> {
    let file = gltf::Gltf::from_slice(bytes).map_err(|e| e.to_string())?;
    let blob = file.blob.as_deref().ok_or("camper has no binary chunk")?;
    let mut pieces = Vec::new();
    for mesh in file.meshes() {
        for p in mesh.primitives() {
            let part = match p.material().name() {
                Some("M_Skin") => 0.,
                Some("M_Nail") => 1.,
                Some("M_Jacket") => 2.,
                Some("M_Cuff") => 3.,
                Some("M_Piping") => 4.,
                Some("M_Stitch") => 5.,
                Some(name) => {
                    let Some(i) = props.iter().position(|&n| n == name) else { continue };
                    6. + i as f32
                }
                _ => continue,
            };
            let read = p.reader(|b| (b.index() == 0).then_some(blob));
            let mut pos: Vec<_> = read.read_positions().ok_or("missing vertices")?.collect();
            if let Some(name @ ("M_Knife" | "M_Fork")) = p.material().name() {
                for v in &mut pos {
                    crate::toast::fit_handle(name, v);
                }
            }
            let nrm: Vec<_> = read.read_normals().ok_or("missing normals")?.flatten().collect();
            let uv: Vec<_> = read.read_tex_coords(0).ok_or("missing UVs")?.into_f32().flatten().collect();
            let idx: Vec<_> = read.read_indices().ok_or("missing triangles")?.into_u32().collect();
            let keys: Vec<(Vec<f32>, Vec<f32>)> = read
                .read_morph_targets()
                .filter_map(|(p, n, _)| Some((p?.flatten().collect(), n?.flatten().collect())))
                .collect();
            if part < 2. && keys.len() != 4 {
                return Err(format!("expected four camper hand shapes, found {}", keys.len()));
            }
            let name = p.material().name().unwrap_or_default();
            let mut attrs = vec![(0, 3, pos.as_flattened()), (1, 3, &nrm[..]), (2, 2, &uv[..])];
            if matches!(name, "M_Face" | "M_Ink" | "M_Eye") {
                let expected = if name == "M_Face" { 2 } else { 1 };
                if keys.len() != expected {
                    return Err(format!("missing expression on {name}"));
                }
            }
            let colors: Vec<_>;
            if matches!(name, "M_Face" | "M_Eye" | "M_Hair") {
                colors = read.read_colors(0).ok_or("missing portrait colours")?.into_rgb_f32().flatten().collect();
                attrs.push((11, 3, &colors[..]));
            }
            for (i, (dp, dn)) in keys.iter().enumerate() {
                attrs.push((3 + 2 * i as u32, 3, dp));
                attrs.push((4 + 2 * i as u32, 3, dn));
            }
            pieces.push(Piece { mesh: gfx::mesh(gl, &attrs, Some(&idx)), part });
        }
    }
    if (0..6 + props.len()).any(|i| !pieces.iter().any(|p| p.part == i as f32)) {
        return Err("incomplete camper model".into());
    }
    Ok(pieces)
}

// The standing and kneeling camper use the same sleeves, wrist pivots and portrait.
// The two free-hand keys are already smaller than the prop-space keys.
// Keep the wrist fixed for free hands and the contact point fixed for grips.
pub const FREE_SCALE: f32 = 0.83;
pub const GRIP_SCALE: f32 = 0.66;
pub const FOREARM: f32 = 1.48;
pub const UPPER: f32 = 1.68;
pub const WRIST: Vec3 = Vec3::new(1.74, 0.365, -0.14);

pub struct Arm {
    pub hand: Mat4,
    pub open: f32,
    pub forearm: Mat4,
    pub upper: Mat4,
    pub cuff: Mat4,
    pub bend: Quat,
}

impl Arm {
    pub fn palm(&self) -> Vec3 {
        self.hand.transform_point3(Vec3::new(-0.27, 0.018, 0.))
    }

    pub fn new(hand: Mat4, open: f32, forearm: Mat4, upper: Mat4, bend: Quat) -> Self {
        // The original cuff is in log space (WRIST and ALONG in camper.py).
        let cuff = forearm * Mat4::from_translation(Vec3::X * 0.052) * Mat4::from_scale(Vec3::splat(0.81))
            * Mat4::from_quat(Quat::from_rotation_arc(Vec3::new(1., 0.48, -0.11).normalize(), Vec3::X))
            * Mat4::from_translation(-WRIST);
        let hand = hand * Mat4::from_scale(Vec3::splat(FREE_SCALE));
        Arm { hand, open, forearm, upper, cuff, bend }
    }

    /// Solve in coat space so the elbow stays outside the ribs even on
    /// reflected stages. A grip is specified by the prop, a free hand by its wrist.
    pub fn reach(coat: Mat4, side: f32, wrist: Vec3) -> Self {
        let wrist = coat.inverse().transform_point3(wrist);
        let shoulder = Vec3::new(-0.06, 2.11, 0.94 * side);
        let span = shoulder - wrist;
        let axis = span.normalize_or(Vec3::X);
        let distance = span.length();
        let pole = Vec3::new(0.48, -1., 0.48 * side);
        let outside = pole.reject_from_normalized(axis).normalize_or(Vec3::X);
        let along = (FOREARM * FOREARM + distance * distance - UPPER * UPPER) / (2. * distance.max(0.001));
        let elbow = if distance > FOREARM + UPPER {
            wrist + span * (FOREARM / (FOREARM + UPPER))
        } else {
            wrist + axis * along + outside * (FOREARM * FOREARM - along * along).max(0.).sqrt()
        };
        let sleeve = |a: Vec3, b: Vec3, length: f32| {
            let direction = (b - a).normalize();
            let z = direction.cross(Vec3::Y).normalize_or(Vec3::Z);
            let frame = Mat3::from_cols((b - a) / length, z.cross(direction), z);
            coat * Mat4::from_translation(a) * Mat4::from_mat3(frame)
        };
        let upper = sleeve(elbow, shoulder, UPPER);
        let forearm = sleeve(wrist, elbow, FOREARM);
        Self::new(forearm, 0.2, forearm, upper, Quat::IDENTITY)
    }

    pub fn cast_grip<'a>(
        &self, hand: Mat4, deform: Vec4, hand_kit: &'a [Piece], camper_kit: &'a [Piece],
        out: &mut Vec<(&'a Piece, Pose)>,
    ) {
        // Keep the fingertips on their prop. Turn only the base of the
        // wrist into the cuff, including a mirrored tarp grip.
        let mut axis = hand.inverse().transform_vector3(self.forearm.x_axis.truncate()).normalize();
        let along = if deform.x == 9. {
            Vec3::X
        } else {
            axis.z *= deform.z;
            Vec3::new(1., 0.48, -0.11).normalize()
        };
        let limb = Mat3::from_quat(Quat::from_rotation_arc(along, axis));
        for p in hand_kit.iter().filter(|p| p.part < 2.) {
            out.push((p, Pose { deform, limb, ..rigid(hand) }));
        }
        self.sleeves(camper_kit, out);
    }

    pub fn cast<'a>(&self, side: f32, kit: &'a [Piece], out: &mut Vec<(&'a Piece, Pose)>) {
        for p in kit.iter().filter(|p| p.part < 2.) {
            let pose = Pose { deform: Vec4::new(7., self.open, side, -1.), limb: Mat3::from_quat(self.bend), ..rigid(self.hand) };
            out.push((p, pose));
        }
        self.sleeves(kit, out);
    }

    fn sleeves<'a>(&self, kit: &'a [Piece], out: &mut Vec<(&'a Piece, Pose)>) {
        for p in kit {
            let pose = match p.part as usize {
                3 | 4 => rigid(self.cuff),
                6 => rigid(self.forearm),
                7 => rigid(self.upper),
                _ => continue,
            };
            out.push((p, pose));
        }
    }
}

fn rigid(model: Mat4) -> Pose {
    Pose { model, deform: Vec4::ZERO, wob: Vec2::ZERO, flop: Vec3::ZERO, limb: Mat3::IDENTITY }
}

pub struct Expression {
    pub sway: f32,
    pub smile: f32,
    pub blink: f32,
}

pub fn cast_body<'a>(
    kit: &'a [Piece], out: &mut Vec<(&'a Piece, Pose)>, coat: Mat4, head: Mat4,
    kneeling: Option<Mat4>, Expression { sway, smile, blink }: Expression,
) {
    for p in kit.iter().filter(|p| p.part >= 8.) {
        let model = match p.part as usize {
            8..=10 => coat,
            11..=12 => if let Some(legs) = kneeling { legs } else { continue },
            _ => head,
        };
        let mut pose = rigid(model);
        pose.deform = match p.part as usize {
            14 => Vec4::new(11., sway, 0., 0.),
            13 => Vec4::new(10., smile, blink, 0.),
            15 | 18 => Vec4::new(10., blink, 0., 0.),
            _ => Vec4::ZERO,
        };
        out.push((p, pose));
    }
}

// Base grip followed by the four exported poses. Keep these measurements
// independent of both the Blender source and the authored fingertip centres.
#[cfg(test)]
pub fn hand_shapes(bytes: &[u8]) -> [Vec<Vec3>; 5] {
    let file = gltf::Gltf::from_slice(bytes).unwrap();
    let skin = file.meshes().flat_map(|m| m.primitives())
        .find(|p| p.material().name() == Some("M_Skin")).unwrap();
    let read = skin.reader(|_| file.blob.as_deref());
    let grip: Vec<_> = read.read_positions().unwrap().map(Vec3::from).collect();
    let mut shapes = read.read_morph_targets();
    let poses: [Vec<Vec3>; 4] = std::array::from_fn(|_| {
        shapes.next().unwrap().0.unwrap().zip(&grip).map(|(d, p)| *p + Vec3::from(d)).collect()
    });
    let [a, b, c, d] = poses;
    [grip, a, b, c, d]
}
