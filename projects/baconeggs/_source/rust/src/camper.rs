//! The hand poses and facial expressions share shape keys across the colour,
//! ink and shadow passes.

use glam::{Mat3, Mat4, Quat, Vec2, Vec3, Vec4};
use web_sys::WebGl2RenderingContext as GL;

use crate::{assets, Piece, Pose};

pub fn load(gl: &GL, bytes: &[u8], props: &[&str]) -> Result<Vec<Piece>, String> {
    let mut pieces = Vec::new();
    for mut p in assets::load(bytes)?.meshes.into_iter().flatten() {
        let name = p.material.as_str();
        let part = match name {
            "M_Skin" => 0.,
            "M_Nail" => 1.,
            "M_Jacket" => 2.,
            "M_Cuff" => 3.,
            "M_Piping" => 4.,
            "M_Stitch" => 5.,
            _ => {
                let Some(i) = props.iter().position(|&n| n == name) else { continue };
                6. + i as f32
            }
        };
        let keys = match name {
            "M_Skin" | "M_Nail" => 4,
            "M_Face" => 2,
            "M_Ink" | "M_Eye" => 1,
            _ => 0,
        };
        if p.keys.len() != keys {
            return Err(format!("expected {keys} shapes on {name}, found {}", p.keys.len()));
        }
        if matches!(name, "M_Face" | "M_Eye" | "M_Hair") != p.color.is_some() {
            return Err(format!("unexpected portrait colours on {name}"));
        }
        if name == "M_Knife" || name == "M_Fork" {
            for v in &mut p.pos {
                crate::toast::fit_handle(name, v);
            }
        }
        pieces.push(Piece { mesh: p.upload(gl), part });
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
    let hand = assets::load(bytes).unwrap();
    let skin = hand.meshes.iter().flatten().find(|p| p.material == "M_Skin").unwrap();
    let grip: Vec<Vec3> = skin.pos.iter().copied().map(Vec3::from).collect();
    let poses: [Vec<Vec3>; 4] = std::array::from_fn(|i| {
        skin.keys[i].pos.iter().zip(&grip).map(|(&d, p)| *p + Vec3::from(d)).collect()
    });
    let [a, b, c, d] = poses;
    [grip, a, b, c, d]
}
