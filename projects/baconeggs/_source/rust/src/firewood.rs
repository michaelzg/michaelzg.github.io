//! A Little More Firewood. Stage x runs along the split toward the camper, z out toward
//! the near stones. The wood, the fingers and the points he grabs all share this frame.

use glam::{Mat3, Mat4, Quat, Vec2, Vec3, Vec4};

use crate::charcoal::{Batch, Impact, Timber};
use crate::face::{Expr, Mood};
use crate::guest::{keys, Cue, Hand, Look};
use crate::{smooth, sound, Node, Piece, Pose, PI};

pub const KIND: usize = 3;
pub const LIFE: f32 = 210.;
const TOUCH: f32 = 9.06;
const DOWN: f32 = 9.43;
const LIGHT: f32 = 10.88;
const END: f32 = 24.;
const SIZE: f32 = 0.84;

// Parts 0..5 are shared with the hand that brings the wood and pulls the tarp.
pub const PARTS: [&str; 14] = [
    "M_Forearm", "M_Upper", "M_Coat", "M_Zip", "M_Scarf", "M_Trousers", "M_Boot",
    "M_Face", "M_Hair", "M_Ink", "M_Brow", "M_Gold", "M_Eye", "M_Gem",
];
pub const INK: [(f32, u32); PARTS.len()] = [
    (1.7, 0x151324), (1.7, 0x151324), (1.8, 0x151324), (0.6, 0x35222a),
    (1.5, 0x351722), (1.6, 0x121324), (1.5, 0x100f1c), (0.84, 0x642835),
    (0.73, 0x4b446b), (0., 0x531b29), (0., 0x524156), (0.45, 0x602838), (0., 0x201522), (0.45, 0x191938),
];

const HIP: Vec3 = Vec3::new(5.94, 0.51, 0.84);
const FOREARM: f32 = 1.48;
const UPPER: f32 = 1.68;
const WRIST: Vec3 = Vec3::new(1.74, 0.365, -0.14);

struct WarmingArm {
    hand: Mat4,
    open: f32,
    forearm: Mat4,
    upper: Mat4,
    cuff: Mat4,
    bend: Quat,
}

impl WarmingArm {
    fn palm(&self) -> Vec3 {
        self.hand.transform_point3(Vec3::new(-0.27, 0.018, 0.))
    }
}

// Intersect spheres around the wrist and shoulder, choosing the elbow
// below and outside the chest. The two padded sections never scale.
fn elbow(wrist: Vec3, shoulder: Vec3, side: f32) -> Vec3 {
    let span = shoulder - wrist;
    let axis = span.normalize();
    let along = (span.length_squared() + FOREARM * FOREARM - UPPER * UPPER) / (2. * span.length());
    let out = Vec3::new(0., -1., 0.19 * side).reject_from_normalized(axis).normalize();
    wrist + axis * along + out * (FOREARM * FOREARM - along * along).max(0.).sqrt()
}

fn hold(t: f32, a: f32, b: f32, c: f32, d: f32) -> f32 {
    smooth(a, b, t) * (1. - smooth(c, d, t))
}

#[derive(Clone, Copy)]
pub struct Split {
    seed: f32,
    pub age: f32,
    stage: Quat,
}

impl Split {
    fn seat(self) -> Mat4 {
        Mat4::from_rotation_translation(
            self.stage * Quat::from_rotation_y(0.024 + self.seed * 0.019),
            self.stage * Vec3::new(-0.035, -0.342, 0.845),
        )
    }

    fn wood(self, pose: Mat4) -> Mat4 {
        pose * Mat4::from_scale(Vec3::new(SIZE + self.seed * 0.025, SIZE, SIZE))
    }

    fn spent(self) -> f32 {
        smooth(END - LIGHT, LIFE, self.age)
    }

    fn on_coals(self) -> Mat4 {
        // As the bed compresses, the lower edge beds down into the ash.
        Mat4::from_translation(-Vec3::Y * 0.066 * smooth(-0.60, 9.5, self.age))
    }

    fn resting(self) -> Mat4 {
        let k = self.spent();
        self.on_coals()
            * Mat4::from_translation(-Vec3::Y * 0.060 * k)
            * self.wood(self.seat())
            * Mat4::from_scale(Vec3::new(1. - 0.035 * k, 1. - 0.21 * k, 1. - 0.18 * k))
    }
}

/// Two slots in the ring. Reuse a pair of fragment batches in each, so
/// even a second request before the last coals have faded is continuous.
pub struct Bed {
    pub node: usize,
    pub split: Option<Split>,
    pub collapse: f32,
    pub wick: f32,
    pub coals: [Batch; 2],
}

impl Bed {
    pub fn new(node: usize, nodes: &mut Vec<Node>, order: &mut Vec<usize>) -> Self {
        let coals = std::array::from_fn(|_| {
            let i = nodes.len();
            let mut ash = nodes[node].clone();
            ash.mesh = None;
            nodes.push(ash);
            order.push(i);
            Batch::new(i)
        });
        Self { node, split: None, collapse: 0., wick: 1., coals }
    }

    pub fn update(&mut self, dt: f32, visit: Option<&Gift>, nodes: &mut [Node], wood: &[Timber; 2]) -> Option<Impact> {
        let mut impact = None;
        for cohort in &mut self.coals {
            if cohort.time >= 4. && cohort.age < 1. {
                cohort.age = (cohort.age + dt / LIFE).min(1.);
                if cohort.age >= 1. {
                    nodes[cohort.node].mesh = None;
                }
            }
        }
        let mut pose = None;
        if let Some(v) = visit {
            let t = v.beat();
            // The original rear log has a different section. Every replacement
            // uses Log1, turned toward its side of the ring.
            let timber = &wood[if self.split.is_none() { v.slot } else { 0 }];
            if nodes[self.node].mesh.is_some() && t < 4. {
                self.coals.swap(0, 1);
                let fuel = self.paint();
                let batch = &mut self.coals[0];
                batch.age = 0.;
                batch.time = 0.;
                batch.fuel = fuel;
                nodes[batch.node] = nodes[self.node].clone();
                nodes[batch.node].mesh = Some(timber.broken);
                nodes[self.node].mesh = None;
            }
            if t < 4. {
                self.collapse = smooth(0.71, 3.36, t);
                self.wick = 1. - smooth(0.26, 2.64, t);
                let n = &nodes[self.node];
                let floor = (crate::guest::GROUND - n.t.y) / n.s.y;
                impact = self.coals[0].fracture(timber, t, floor, v.motion(), v.split.seed);
                if let Some(hit) = &mut impact {
                    hit.at = n.t + n.r * (n.s * hit.at);
                    hit.at.y = crate::guest::GROUND + 0.055;
                }
            } else {
                self.coals[0].time = 4.;
                self.collapse = 0.;
                self.wick = smooth(LIGHT, 12.65, t);
                nodes[self.node].mesh = Some(wood[0].whole);
                self.split = Some(Split { age: t - LIGHT, ..v.split });
                pose = Some(v.split.wood(v.log()));
            }
            // Old ash is covered as the next generation falls.
            let old = &mut self.coals[1];
            old.age = old.age.max(smooth(0.7, 9.48, t));
            if old.age >= 1. {
                nodes[old.node].mesh = None;
            }
        } else if let Some(s) = &mut self.split {
            s.age = (s.age + dt).min(LIFE);
            pose = Some(s.resting());
        }
        if let Some(pose) = pose {
            let n = &mut nodes[self.node];
            (n.s, n.r, n.t) = pose.to_scale_rotation_translation();
        }
        impact
    }

    pub fn paint(&self) -> Vec4 {
        self.split.map_or(Vec4::new(-1., 0., 0., 0.), |s| Vec4::new(smooth(0., 3.45, s.age), s.spent(), 0., s.seed))
    }
}

pub struct Gift {
    pub t: f32,
    pub slot: usize,
    start_radius: f32,
    split: Split,
    pause: f32,
    reduced: bool,
    /// Ease an end-on view toward the open side, then return it to the viewer.
    yaw: f32,
    pitch: f32,
    // In a still, end-on view the near sleeve would hide him. Use the
    // opposite end of the split and come round to warm both hands.
    entry: f32,
    palms: Mat3,
    glance: f32,
    peek_side: f32,
}

impl Gift {
    pub fn new(theta: f32, phi: f32, start_radius: f32, aspect: f32, seed: f32, pause: f32, reduced: bool) -> Self {
        let slot = usize::from(theta.cos() < 0.);
        let angle = PI * slot as f32;
        let offset = (theta - angle).sin().atan2((theta - angle).cos());
        // Stay clear of the skillet handle from either side of the ring.
        let right = Vec3::new(theta.cos(), 0., -theta.sin());
        let open_side = if crate::HANDLE.dot(right) > 0. { -1. } else { 1. };
        let entry = if reduced { open_side } else if slot == 0 { 1. } else { -1. };
        let view = offset.clamp(-0.44, 0.32);
        // On narrow screens kneel farther around the ring to keep the
        // shoulders in frame. With a still camera we need more room.
        let compact = 1. - smooth(1., 1.65, aspect);
        let around = if reduced {
            offset + entry * (0.20 + 1.02 * compact)
        } else {
            entry * 0.20 + (view + entry * 0.65) * compact
        };
        Self {
            entry,
            peek_side: open_side,
            palms: Mat3::from_rotation_y(angle + around) * Mat3::from_diagonal(Vec3::new(entry, 1., 1.)),
            glance: 0.39 - 0.23 * compact,
            t: 0.,
            slot,
            start_radius,
            split: Split { seed, age: 0., stage: Quat::from_rotation_y(angle) },
            pause,
            reduced,
            yaw: view - offset,
            pitch: phi.clamp(1.01, 1.16) - phi,
        }
    }

    // A slightly different hesitation before the lift and before the bow, with
    // no drift at contact, on the sigh, or at the handoff to idle animation.
    fn beat(&self) -> f32 {
        self.t + self.pause * (hold(self.t, 3.9, 5.6, 6.4, 8.4) - hold(self.t, 14., 15.4, 16.8, 18.))
    }

    pub fn step(&mut self, dt: f32) -> Vec<Cue> {
        let before = self.beat();
        self.t += dt;
        let t = self.beat();
        let due = |at| before < at && at <= t;
        let mut cues = Vec::new();
        for (at, bit) in [
            (4.66, sound::SLEEVE),
            (TOUCH, sound::WOOD),
            (DOWN + 0.12, sound::CHARCOAL),
            (10.15, sound::SLEEVE),
            (LIGHT, sound::KINDLE),
            (11.47, sound::EMBER),
            (11.96, sound::SIGH),
            (14.3, sound::EMBER),
            (16.07, sound::SLEEVE),
            (18.26, sound::EMBER),
            (19.35, sound::SLEEVE),
        ] {
            if due(at) {
                cues.push(Cue::Foley(bit));
            }
        }
        for (at, x, landing) in [(TOUCH, -1.12, true), (DOWN, 0.94, true), (11.22, -0.81, false)] {
            if due(at) {
                let pos = self.split.seat().transform_point3(Vec3::new(x * self.entry, -0.06, 0.24));
                cues.push(Cue::Cinders { at: pos, landing });
            }
        }
        cues
    }

    pub fn over(&self) -> bool {
        self.t >= END
    }

    fn motion(&self) -> f32 {
        if self.reduced {
            0.18
        } else {
            1.
        }
    }

    pub fn wide(&self) -> f32 {
        if self.reduced {
            0.
        } else {
            hold(self.t, 0., 4.45, 20.2, END)
        }
    }

    pub fn camera(&self) -> Vec2 {
        Vec2::new(self.yaw, self.pitch) * self.wide() + Vec2::new(0., 0.14 * self.two_shot())
    }

    // Follow the spirit's gaze after the hug. Keep the viewer's own orbit
    // and zoom live throughout, including a completely still reduced view.
    fn two_shot(&self) -> f32 {
        if self.reduced { 0. } else { hold(self.t, 14.58, 17.14, 19.48, 22.20) }
    }

    pub fn framing(&self, aspect: f32, target: Vec3, radius: f32) -> (Vec3, f32) {
        let k = self.two_shot();
        let room = if aspect < 1. { 11.35 } else { crate::DEFAULT_RADIUS };
        let extra = 1.48 + 0.52 * (1. - smooth(1., 1.65, aspect));
        let room = room + extra.min(crate::ZOOM.1 - room) * k;
        let pull = (room - self.start_radius).max(0.) * self.wide();
        // Raise the framing a little ahead of the pan as the camper sits up.
        let rise = if self.reduced { 0. } else { hold(self.t, 14.46, 16.17, 20.56, 22.30) };
        let focus = self.palms * Vec3::new(0.11 * self.wide() + 1.91 * k, 1.29 * rise - 0.45 * k, 0.);
        (target + focus, (radius + pull).min(crate::ZOOM.1))
    }

    pub fn seated(&self) -> f32 {
        hold(self.beat(), 15.02, 16.49, 19.78, 21.18)
    }

    pub fn shadow_center(&self) -> Vec3 {
        self.palms * (HIP * 0.5)
    }

    pub fn cutaway(&self, camera: Vec3) -> f32 {
        // An orbit behind the camper would put the coat between the eye
        // and the fire. Keep the feet planted and cut away like the tarp.
        let eye = self.palms.transpose() * camera;
        let behind = Vec2::new(eye.x, eye.z).normalize_or_zero().dot(Vec2::new(HIP.x, HIP.z).normalize());
        smooth(0.78, 0.93, behind) * (1. - smooth(0.64, 0.84, eye.normalize().y))
    }

    pub fn turn(&self) -> f32 {
        let t = self.beat();
        let side = if self.slot == 0 { 1. } else { -1. };
        side * self.entry * (0.92 * hold(t, 4.52, 5.46, 6.98, 8.56) + hold(t, 14.82, 15.66, 19.86, 21.23))
    }

    fn chill(&self) -> f32 {
        hold(self.beat(), 0.26, 2.85, 4.8, 11.8)
    }
    fn shiver(&self) -> f32 {
        let t = self.beat();
        (t * 32.).sin() * (hold(t, 2.28, 2.52, 2.85, 3.12) + 0.6 * hold(t, 3.22, 3.39, 3.6, 3.85)) * self.motion()
    }
    fn hug(&self) -> f32 {
        hold(self.beat(), 12.28, 13.32, 14.78, 15.56)
    }
    fn squeeze(&self) -> f32 {
        hold(self.beat(), 13.46, 13.88, 14.14, 14.55)
    }
    fn bow(&self) -> f32 {
        let t = self.beat();
        hold(t, 15.86, 16.3, 16.53, 17.08) * (0.94 + 0.12 * self.split.seed)
    }
    fn wiggle(&self) -> f32 {
        let t = self.beat();
        (12. * (t - 20.26)).sin() * hold(t, 20.14, 20.56, 21.12, 21.84) * self.motion()
    }
    pub fn warmth(&self) -> f32 {
        hold(self.beat(), 17.01, 18.06, 19.04, 19.88)
    }
    pub fn blink(&self) -> f32 {
        let t = self.beat();
        hold(t, 16.59, 16.68, 16.72, 16.86) + hold(t, 17.91, 18.18, 19.28, 19.57)
    }
    fn glow(&self) -> f32 {
        hold(self.beat(), LIGHT, 12.36, 19.85, 23.68)
    }
    pub fn light(&self) -> Vec4 {
        let centre = self.split.seat().transform_point3(Vec3::new(0., 0.33, 0.15));
        centre.extend(self.glow())
    }
    pub fn gentle(&self) -> f32 {
        hold(self.t, 0., 0.9, 22.18, END)
    }
    pub fn brightness(&self) -> f32 {
        1. - 0.26 * self.chill() + 0.15 * self.glow()
    }
    pub fn gust(&self) -> f32 {
        1. - 0.39 * self.chill() + 0.25 * hold(self.beat(), 4.9, 5.47, 6.21, 7.33) + 0.11 * self.glow()
    }
    pub fn lean(&self) -> Vec3 {
        let t = self.beat();
        let h = self.hug();
        let x = 0.035 * self.shiver() + 0.13 * h + 0.045 * self.squeeze() + 0.125 * self.wiggle();
        let y = -0.043 * self.chill() - 0.115 * h - 0.018 * self.squeeze() - 0.138 * self.bow()
            + 0.043 * hold(t, 5., 5.38, 6.12, 6.8)
            + 0.036 * self.wiggle().abs();
        self.split.stage * Vec3::new(x, y, 0.019 * h + 0.012 * self.bow() - 0.175 * hold(t, 7.02, 8.23, 9.14, 10.03))
    }
    /// From high above he peeks out from under the skillet. The iron stays
    /// still and the column of fire remains directly under its base.
    pub fn peek(&self, view: Vec2) -> Vec3 {
        let overhead = 1. - smooth(0.38, 0.93, view.y);
        let forward = Vec3::new(view.x.sin(), 0., view.x.cos());
        let help = hold(self.beat(), 7.02, 8.23, 9.14, 10.03);
        let reach = 0.49 + self.chill() * 0.16 + 0.24 * help - 0.12 * self.hug();
        let right = Vec3::Y.cross(forward);
        let clear = smooth(0.84, 1., forward.dot(crate::HANDLE));
        let dodge = right * (self.peek_side * 0.88 * clear * (1. - smooth(0.45, 0.85, view.y)));
        (forward * reach * overhead + dodge) * self.gentle()
    }
    pub fn lift(&self, phi: f32) -> f32 {
        0.26 * (1. - smooth(0.38, 0.89, phi)) * self.gentle()
            + (0.118 + 0.084 * smooth(1.16, 1.35, phi)) * hold(self.beat(), 7.19, 8.03, 9.30, 11.64)
            + 0.074 * self.hug()
    }

    pub fn scale(&self) -> Vec3 {
        let t = self.beat();
        let inhale = hold(t, 11.08, 11.93, 11.98, 12.89);
        let squash =
            0.15 * self.bow() + 0.055 * self.squeeze() - 0.088 * inhale + 0.025 * self.shiver() + 0.045 * self.wiggle();
        let full = 0.074 * self.glow() - 0.155 * self.chill();
        Vec3::new(1. + full + 0.56 * squash, 1. + 0.72 * full - squash, 1. + full * 0.6)
    }

    pub fn mind(&self) -> (Mood, Look) {
        let t = self.beat();
        let (mood, point) = if t < 4.57 {
            (Mood::Chilly, self.split.stage * Vec3::new(-0.22, -0.5, 1.18))
        } else if t < 10.76 {
            let mood = if t < 5.52 {
                Mood::Wonder
            } else if t < 7.11 {
                Mood::Grateful
            } else {
                Mood::Careful
            };
            (mood, self.log().transform_point3(Vec3::new(-0.64 * self.entry, 0.12, 0.12)))
        } else if t < 15.03 {
            (if t < 11.72 { Mood::Wonder } else { Mood::Nestled }, self.split.seat().w_axis.truncate())
        } else if t < 20.66 {
            let at = if t < 17.13 || t > 19.45 { Vec3::new(2.8, 2.2, 0.86) } else { Vec3::new(1.85, 0.81, 1.02) };
            (if t < 17.38 { Mood::Grateful } else { Mood::Tender }, self.palms * at)
        } else {
            (Mood::Tender, Vec3::new(0.1, 1.05, 0.15))
        };
        (mood, Look::At(point))
    }

    pub fn lid(&self) -> f32 {
        let t = self.beat();
        keys(
            &[
                (2.57, 1.),
                (2.72, 0.),
                (2.92, 1.),
                (4.39, 1.),
                (4.5, 0.),
                (4.72, 1.),
                (8.94, 1.),
                (9.06, 0.),
                (9.22, 1.),
                (11.59, 1.),
                (11.93, 0.),
                (14.95, 0.),
                (15.31, 1.),
                (15.92, 1.),
                (16.19, 0.),
                (16.68, 0.),
                (17.07, 1.),
                (20.29, 1.),
                (20.5, 0.),
                (21.25, 0.),
                (21.72, 1.),
            ],
            t,
        )
    }

    pub fn expression(&self, e: &mut Expr) {
        let t = self.beat();
        let sigh = hold(t, 11.85, 12.14, 12.36, 12.89);
        e.tilt += self.hug() * (0.315 + 0.06 * self.split.seed)
            + 0.118 * self.wiggle()
            + (0.10 * self.split.seed - 0.06) * hold(t, 15., 15.52, 15.88, 16.15);
        e.gape += 0.46 * sigh + 0.18 * hold(t, 5.53, 5.85, 6.26, 6.82);
        e.round += 0.80 * sigh;
        e.smile -= 0.74 * sigh;
        e.wave += 0.23 * self.shiver().abs();
        e.puff.x += 0.73 * self.hug();
        e.shine += 0.18 * hold(t, 15.08, 15.47, 15.82, 16.12);
        if (20.49..21.31).contains(&t) {
            e.arc = 1.;
        }
    }

    /// Pivot about the far end on first contact. The near end drops, rebounds
    /// just a little, then slides the last few centimetres into the coals.
    fn log(&self) -> Mat4 {
        let t = self.beat();
        if t >= 10.26 {
            return Split { age: t - LIGHT, ..self.split }.on_coals() * self.split.seat();
        }
        let x = keys(
            &[
                (4., 10.),
                (5.7, 3.04),
                (6.84, 2.12),
                (7.24, 2.03),
                (8.84, 0.17),
                (DOWN, 0.092),
                (9.79, 0.013),
                (10.26, 0.),
            ],
            t,
        );
        let z = keys(
            &[(4., 0.22), (6.73, 0.53), (7.61, 0.28), (8.36, 0.082), (TOUCH, 0.012), (9.75, 0.01), (10.26, 0.)],
            t,
        );
        let a = smooth(7.10, 8.41, t);
        let fall = ((t - TOUCH) / (DOWN - TOUCH)).clamp(0., 1.);
        let pitch = (0.045 + 0.147 * (1. - a)) * (1. - fall * fall);
        let bounce = (t - DOWN).max(0.);
        let rebound =
            (bounce * 17.).sin().abs() * (-6.5 * bounce).exp() * (1. - smooth(9.86, 10.26, t)) * self.motion();
        // The stone at the left end of the front bed stands a little taller.
        let rim = if self.entry < 0. && self.slot == 0 { 0.175 * hold(t, 7.48, 8.13, 8.51, TOUCH) } else { 0. };
        let y = rim
            + 1.39 * pitch
            + 0.046 * rebound
            + 0.059 * (1. - smooth(8.42, TOUCH, t))
            + (1. - a) * (0.34 + 0.26 * (1. - smooth(4., 6.84, t)));
        let roll = keys(&[(4., -0.19), (6.94, 0.08), (TOUCH, -0.25), (DOWN, 0.066), (9.85, -0.012), (10.26, 0.)], t);
        let yaw = keys(&[(4., 0.18), (6.8, 0.32), (8.22, -0.036), (8.84, 0.005), (9.62, 0.026), (10.26, 0.)], t);
        self.split.seat()
            * Mat4::from_translation(Vec3::new(x * self.entry, y, z))
            * Mat4::from_rotation_y(yaw * self.entry)
            * Mat4::from_rotation_z((pitch + 0.018 * rebound) * self.entry)
            * Mat4::from_rotation_x(roll)
    }

    /// The wrist and cuff share the wood's transform until the fingers open.
    fn delivery(&self) -> Option<(Mat4, f32)> {
        let t = self.beat();
        if (4.0..11.83).contains(&t) {
            let open = smooth(9.39, 10.13, t);
            let lift = smooth(9.43, 10.48, t);
            let back = smooth(10., 11.83, t);
            let d = Vec3::new(0.28 * open + 9. * back, 0.41 * lift + 1.26 * back, 0.12 * lift);
            let end = Mat4::from_scale(Vec3::new(self.entry, 1., 1.));
            return Some((self.log() * end * Mat4::from_translation(d) * Mat4::from_rotation_z(-0.13 * lift), open));
        }
        None
    }

    fn lean_in(&self) -> f32 {
        hold(self.beat(), 15.29, 17.14, 19.32, 20.93)
    }

    fn coat(&self) -> Mat4 {
        let t = self.beat();
        let bend = 0.14 + 0.34 * self.lean_in();
        let breath = self.motion() * 0.013 * (t * 3.).sin();
        Mat4::from_rotation_translation(Quat::from_rotation_z(bend + breath), HIP)
    }

    // Aim the forearm first. The wrist hinges in its own plane, so turning
    // the palm toward the heat also turns the thumb and the knit cuff.
    fn warming_arm(&self, side: f32) -> WarmingArm {
        let t = self.beat() - if side < 0. { 0.14 } else { 0. };
        let reach = hold(t, 15.55, 17.30, 19.21, 20.62);
        let settle = hold(t, 17.02, 17.71, 18.54, 19.09);
        let lift = hold(t, 18.45, 18.98, 19.05, 19.51);
        let breath = self.motion() * 0.025 * (t * 3. + side).sin();
        let wrist = Vec3::new(
            3.91 - 1.17 * reach + 0.105 * side + 0.05 * lift,
            1.32 - 0.36 * reach - 0.145 * side - 0.05 * settle + (0.10 - 0.056 * side) * lift + breath,
            HIP.z + side * (0.70 - 0.082 * reach + 0.035 * settle),
        );
        let shoulder = self.coat().transform_point3(Vec3::new(-0.06, 2.11, 0.94 * side));
        let joint = elbow(wrist, shoulder, side);
        let stage = Mat4::from_mat3(self.palms);
        let upper = stage * Mat4::from_rotation_translation(
            Quat::from_rotation_arc(Vec3::X, (shoulder - joint).normalize()), joint,
        );
        let axis = (joint - wrist).normalize();
        let across = axis.cross(Vec3::Y).normalize();
        let frame = Mat3::from_cols(axis, across.cross(axis), across);
        let roll = side * (0.54 - 0.35 * reach + 0.11 * lift + 0.395 * side);
        let forearm = stage * Mat4::from_translation(wrist) * Mat4::from_mat3(frame) * Mat4::from_rotation_x(roll);
        let extension = -0.06 + 0.39 * reach + 0.11 * lift - 0.025 * side;
        let hand = forearm * Mat4::from_rotation_z(-extension);
        let open = 0.15 + 0.80 * hold(t, 15.78, 17.14, 19.13, 20.26) - 0.23 * lift + 0.04 * side * settle;
        // The original cuff is in log space (WRIST and ALONG in camper.py).
        let cuff = forearm * Mat4::from_translation(Vec3::X * 0.052) * Mat4::from_scale(Vec3::splat(0.81))
            * Mat4::from_quat(Quat::from_rotation_arc(Vec3::new(1., 0.48, -0.11).normalize(), Vec3::X))
            * Mat4::from_translation(-WRIST);
        WarmingArm { hand, open, forearm, upper, cuff, bend: Quat::from_rotation_z(extension) }
    }

    pub fn cast<'a>(&self, kit: &'a [Piece], out: &mut Vec<(&'a Piece, Pose)>) {
        let rigid = |model| Pose {
            model, deform: Vec4::ZERO, wob: Vec2::ZERO, flop: Vec3::ZERO, limb: Mat3::IDENTITY,
        };
        if self.seated() == 0. {
            if let Some((model, open)) = self.delivery() {
                for p in kit.iter().filter(|p| p.part < 6.) {
                    out.push((p, Pose { deform: Vec4::new(7., open, 1., 0.), ..rigid(model) }));
                }
            }
            return;
        }

        let stage = Mat4::from_mat3(self.palms);
        let coat = self.coat();
        let t = self.beat();
        let nod = hold(t, 18.43, 18.95, 19.08, 19.60) * self.motion();
        let smile = hold(t, 17.32, 18.18, 19.30, 20.53);
        // The tips of her hair trail the nod and settle against her coat.
        let sway = self.motion() * (0.025 * (3.4*t).sin() + 0.12 * hold(t, 18.66, 19.16, 19.26, 19.83));
        // Lift the chin clear of the top wrap as she sits back on her heels.
        let upright = 1. - self.lean_in();
        let head = Mat4::from_rotation_translation(
            Quat::from_rotation_y(self.glance + 0.075 * smile * self.motion())
                * Quat::from_rotation_z(0.283 + 0.08 * nod - 0.12 * upright)
                * Quat::from_rotation_x(0.08 * smile * self.motion()),
            coat.transform_point3(Vec3::new(-0.11 - 0.12 * upright, 3.15 + 0.07 * upright, 0.)),
        );
        for p in kit.iter().filter(|p| p.part >= 8.) {
            let pose = match p.part as usize {
                8..=10 => coat,
                11..=12 => Mat4::from_translation(HIP),
                _ => head,
            };
            let mut pose = rigid(stage * pose);
            if p.part == 14. {
                pose.deform = Vec4::new(11., sway - 0.13 * nod, 0., 0.);
            } else if p.part == 13. {
                pose.deform = Vec4::new(10., 0.22 + 0.78 * smile, self.blink(), 0.);
            } else if p.part == 15. || p.part == 18. {
                pose.deform = Vec4::new(10., self.blink(), 0., 0.);
            }
            out.push((p, pose));
        }

        for side in [1., -1.] {
            let WarmingArm { hand, open, forearm, upper, cuff, bend } = self.warming_arm(side);
            for p in kit {
                let pose = match p.part as usize {
                    0 | 1 => Pose { deform: Vec4::new(7., open, side, -1.), limb: Mat3::from_quat(bend), ..rigid(hand) },
                    3 | 4 => rigid(cuff),
                    6 => rigid(forearm),
                    7 => rigid(upper),
                    _ => continue,
                };
                out.push((p, pose));
            }
        }
    }

    /// Both palms follow the same moving split. The elbows stay outside the
    /// cheeks and the wrists roll forward over the bark as he gathers it in.
    pub fn arm(&self, side: f32, rest: Vec3, head: Quat) -> Option<Hand> {
        let t = self.beat();
        let stage = self.split.stage;
        let near = side * self.entry > 0.;
        let lead = if near { 0. } else { 0.24 };
        let (ext, at, via, grip);
        if t < 6.55 {
            ext = hold(t, 1.02 + lead, 1.95, 4.72, 5.84);
            let rub = (t * 14.8).sin() * self.motion() * hold(t, 1.78, 2.2, 3.71, 4.19);
            at = head * Vec3::new(0.12 * side, -0.125 + 0.063 * rub * side, 1.16 + 0.024 * side);
            via = head * Vec3::new(0.72 * side, -0.079 + 0.06 * rub * side, 1.04);
            grip = 0.20;
        } else if t < 16.55 {
            let guide =
                if near { hold(t, 6.66, 7.74, 9.34, 9.92) } else { hold(t, 6.66 + lead, 7.74 + lead, 10.36, 11.47) };
            let hug = hold(t, 11.97 + lead, 13.16, 14.94, 15.85 + lead);
            ext = guide + hug;
            let squeeze = self.squeeze();
            let x = (0.59 - 0.11 * hug - 0.16 * squeeze) * side;
            let p = self.log();
            let reach = smooth(7.51, 8.5, t);
            let local = Vec3::new(x, 0.228 - 0.158 * hug, 0.159 + 0.211 * hug);
            at = (stage * Vec3::new(0.73 * side + 0.32 * self.entry, if near { 0.38 } else { -0.04 }, 1.38))
                .lerp(p.transform_point3(local), reach);
            via = stage
                * Vec3::new(
                    side * (1.04 - 0.12 * squeeze) + 0.22 * self.entry * (1. - reach),
                    0.022 + 0.092 * guide - 0.127 * hug
                        + if near { 0.276 * hold(t, 6.87, 7.51, 8.12, 8.81) } else { 0. },
                    0.88 + 0.225 * hug,
                );
            grip = 0.66 + 0.22 * squeeze;
        } else {
            let second = !near;
            ext = hold(t, 16.94 + lead, 17.99 + lead, 19.02, 19.87 + lead);
            let palm = self.warming_arm(side * self.entry).palm();
            at = palm - Vec3::Y * (0.434 + 0.025 * (t * 5.1).sin()) - self.palms * Vec3::X * 0.48;
            via = self.palms * if second { Vec3::new(0.59, -0.10, 0.15) } else { Vec3::new(1.39, 0.026, 1.18) };
            grip = 0.1;
        }
        if ext <= 0. {
            return None;
        }
        Some(Hand { at: rest.lerp(at, ext), ext, grip, via: Some(rest.lerp(via, ext)) })
    }

    pub fn fingers(&self, side: f32) -> (Vec3, Vec3) {
        let stage = self.split.stage;
        let t = self.beat();
        if t < 6.55 {
            return (Vec3::Y, stage * Vec3::Z);
        }
        if t >= 16.55 {
            return (self.palms * Vec3::new(0.28, 0.96, 0.), self.palms * Vec3::new(0.96, -0.28, 0.));
        }
        let hug = self.hug();
        let d = Vec3::new(-side * (0.32 + hug), -0.76 + hug * 0.5, 0.5 - hug * 0.5).normalize();
        let p = d.cross(Vec3::Z).normalize();
        (stage * d, stage * p)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{assets, guest::Guest, guest::GROUND, SOCKETS};

    #[test]
    fn a_gift_takes_twenty_four_seconds_with_one_landing_and_one_sigh() {
        for dt in [0.05, 1. / 60.] {
            let mut v = Guest::Firewood(Gift::new(1.25, 0.5, 10.5, 1.78, -0.3, -0.2, true));
            let mut sounds = Vec::new();
            let mut impacts = 0;
            while !v.over() && v.time() < 25. {
                assert_eq!(v.kind(), KIND);
                assert_eq!(v.firewood().unwrap().camera(), Vec2::ZERO);
                for cue in v.step(dt) {
                    match cue {
                        Cue::Foley(bit) => sounds.push(bit),
                        Cue::Cinders { landing: true, .. } => impacts += 1,
                        Cue::Cinders { .. } => (),
                        _ => panic!("unexpected visitor"),
                    }
                }
            }
            assert!((END..END + dt + 0.001).contains(&v.time()));
            assert_eq!(impacts, 2);
            assert_eq!(
                sounds,
                [
                    sound::SLEEVE,
                    sound::WOOD,
                    sound::CHARCOAL,
                    sound::SLEEVE,
                    sound::KINDLE,
                    sound::EMBER,
                    sound::SIGH,
                    sound::EMBER,
                    sound::SLEEVE,
                    sound::EMBER,
                    sound::SLEEVE
                ]
            );
        }
    }

    #[test]
    fn grip_hug_and_return_of_warmth() {
        for theta in [0., PI] {
            let mut v = Gift::new(theta, 1.03, 10.5, 1.78, 0.4, 0., false);
            for i in 50..=93 {
                v.t = i as f32 * 0.1;
                let end = Mat4::from_scale(Vec3::new(v.entry, 1., 1.));
                assert_eq!(v.delivery(), Some((v.log() * end, 0.)));
            }
            let mut before = 0.;
            for t in [8.8, 13.3, 14., 18.42] {
                v.t = t;
                let [a, b] = [-1., 1.].map(|s| v.arm(s, Vec3::ZERO, v.split.stage).unwrap());
                assert_eq!((a.ext, b.ext), (1., 1.));
                if t > 17. {
                    for (side, hand) in [(-1., a), (1., b)] {
                        let arm = v.warming_arm(side * v.entry);
                        assert!(arm.open > 0.90 && (0.39..0.47).contains(&(arm.palm().y - hand.at.y)));
                    }
                } else {
                    let inv = v.log().inverse();
                    for p in [a.at, b.at] {
                        let q = inv.transform_point3(p);
                        assert!(q.x.abs() < 0.7 && (0.25..0.39).contains(&Vec2::new(q.y, q.z).length()));
                    }
                    if t > 13. {
                        assert_eq!(v.lid(), 0.);
                        let gap = a.at.distance(b.at);
                        if t == 14. {
                            assert!(gap < before - 0.25);
                        }
                        before = gap;
                    }
                }
            }
            v.t = END;
            assert_eq!(v.scale(), Vec3::ONE);
            assert_eq!(v.lean(), Vec3::ZERO);
            assert!(v.delivery().is_none() && v.seated() == 0.);
            assert!(v.arm(1., Vec3::ZERO, Quat::IDENTITY).is_none());
            assert_eq!(v.mind().0, Mood::Tender);
        }
    }

    #[test]
    fn the_eyes_close_with_the_lids_and_reopen_before_leaving() {
        let file = gltf::Gltf::from_slice(include_bytes!("../../../camper.glb")).unwrap();
        for name in ["M_Face", "M_Hair", "M_Ink", "M_Eye"] {
            let part = file.meshes().flat_map(|m| m.primitives()).find(|p| p.material().name() == Some(name)).unwrap();
            let read = part.reader(|_| file.blob.as_deref());
            let vertices = read.read_positions().unwrap().count();
            if name != "M_Ink" {
                assert_eq!(read.read_colors(0).unwrap().into_rgb_f32().count(), vertices);
            }
            let count = match name { "M_Face" => 2, "M_Hair" => 0, _ => 1 };
            assert_eq!(read.read_morph_targets().count(), count);
            for (position, normal, _) in read.read_morph_targets() {
                assert_eq!(position.unwrap().count(), vertices);
                assert_eq!(normal.unwrap().count(), vertices);
            }
            if name == "M_Eye" {
                // The cornea closes to a seam, not a smaller visible iris.
                let deltas = read.read_morph_targets().next().unwrap().0.unwrap();
                let shut: Vec<_> = read.read_positions().unwrap().zip(deltas)
                    .map(|(p, d)| Vec3::from(p) + Vec3::from(d)).collect();
                let indices: Vec<_> = read.read_indices().unwrap().into_u32().map(|i| i as usize).collect();
                let area: f32 = indices.as_chunks::<3>().0.iter().map(|tri| {
                    let p = shut[tri[0]];
                    (shut[tri[1]] - p).cross(shut[tri[2]] - p).length() * 0.5
                }).sum();
                assert!(area < 0.0001, "closed eyes still cover {area}");
            }
        }
        let mut gift = Gift::new(0., 1.03, 10.5, 1.78, 0., 0., false);
        for (t, expected) in [(17.6, 0.), (18.3, 1.), (19., 1.), (19.8, 0.)] {
            gift.t = t;
            assert_eq!(gift.blink(), expected);
        }
    }

    #[test]
    fn warming_hand_shapes_fit_the_forearm() {
        let file = gltf::Gltf::from_slice(include_bytes!("../../../camper.glb")).unwrap();
        let skin = file.meshes().flat_map(|m| m.primitives()).find(|p| p.material().name() == Some("M_Skin")).unwrap();
        let read = skin.reader(|_| file.blob.as_deref());
        // The last two keys are in wrist space, with the fingers pointing
        // along -X. Check the exported geometry, including the rounded tips.
        let mut shapes = read.read_morph_targets().skip(2);
        for pose in ["rest", "warm"] {
            let deltas = shapes.next().unwrap().0.unwrap();
            let reach = read.read_positions().unwrap().zip(deltas).map(|(p, d)| -p[0] - d[0]).fold(0., f32::max);
            assert!((0.63..0.79).contains(&(reach / FOREARM)), "{pose} hand reaches {reach}");
        }
    }

    #[test]
    fn warming_keeps_both_sleeves_connected_from_wrist_to_shoulder() {
        for (theta, reduced) in [(0., false), (PI, false), (1.2, true), (PI + 1.2, true)] {
            let mut v = Gift::new(theta, 1.03, 10.5, 1.78, 0.4, -0.2, reduced);
            for i in 900..=1272 {
                v.t = i as f32 / 60.;
                if v.seated() == 0. {
                    continue;
                }
                for side in [-1., 1.] {
                    let arm = v.warming_arm(side);
                    let wrist = arm.hand.transform_point3(Vec3::ZERO);
                    let shoulder = v.palms * v.coat().transform_point3(Vec3::new(-0.06, 2.11, 0.94 * side));
                    let elbow = arm.upper.transform_point3(Vec3::ZERO);
                    // A little extension is fine, but the wrist shouldn't
                    // swing sideways or fold back as the palms lift.
                    let axis = arm.forearm.x_axis.truncate();
                    assert!(axis.dot(arm.hand.z_axis.truncate()).abs() < 1e-5);
                    assert!(axis.dot(arm.hand.x_axis.truncate()) > (PI / 6.).cos());
                    assert!(wrist.distance(arm.cuff.transform_point3(WRIST)) < 0.06);
                    assert!(wrist.distance(arm.forearm.transform_point3(Vec3::ZERO)) < 1e-5);
                    assert!(elbow.distance(arm.forearm.transform_point3(Vec3::X * FOREARM)) < 1e-5);
                    assert!(shoulder.distance(arm.upper.transform_point3(Vec3::X * UPPER)) < 1e-5);
                    assert!(wrist.distance(shoulder) < FOREARM + UPPER - 0.1);
                }
            }
        }
    }

    #[test]
    fn only_a_view_from_directly_behind_cuts_the_camper_away() {
        let mut v = Gift::new(0., 1.03, 10.5, 1.78, 0., 0., false);
        v.t = 18.;
        assert_eq!(v.cutaway(Vec3::new(1.8, 5.5, 10.)), 0.);
        assert_eq!(v.cutaway(Vec3::new(11., 4., 2.)), 1.);
        assert_eq!(v.cutaway(Vec3::new(3., 11., 0.)), 0.);
    }

    #[test]
    fn portrait_keeps_the_head_and_both_wrists_in_view() {
        use crate::{camera_fov, DEFAULT_PHI, DEFAULT_RADIUS, DEFAULT_TARGET};
        let aspect = 390. / 844.;
        let projection = Mat4::perspective_rh_gl(camera_fov(aspect), aspect, 0.2, 40.);
        for (theta, reduced) in [(0., false), (PI, false), (0., true), (PI, true)] {
            let mut v = Gift::new(theta, DEFAULT_PHI, DEFAULT_RADIUS, aspect, 0., 0., reduced);
            v.t = 18.3;
            let (target, radius) = v.framing(aspect, DEFAULT_TARGET, DEFAULT_RADIUS);
            let view = Vec2::new(theta, DEFAULT_PHI) + v.camera();
            let eye = target + Quat::from_rotation_y(view.x) * Vec3::new(0., view.y.cos(), view.y.sin()) * radius;
            let vp = projection * Mat4::look_at_rh(eye, target, Vec3::Y);
            let head = v.palms * v.coat().transform_point3(Vec3::new(-0.11, 3.15, 0.));
            assert!(vp.project_point3(head).x.abs() < 0.85);
            for side in [-1., 1.] {
                let wrist = v.warming_arm(side).hand.w_axis.truncate();
                assert!(vp.project_point3(wrist).x.abs() < 0.90);
            }
        }
    }

    #[test]
    fn reduced_motion_keeps_the_camera_still_and_the_sleeve_beside_the_face() {
        for theta in [-1.56, -0.6, 0., 0.48, 0.5, 1.24, 1.56, PI + 1.1] {
            let mut v = Gift::new(theta, 0.4, 10.5, 1.78, 0., 0., true);
            let right = Quat::from_rotation_y(theta) * Vec3::X;
            for i in 0..=480 {
                v.t = i as f32 / 20.;
                assert_eq!(v.camera(), Vec2::ZERO);
                assert_eq!(v.framing(0.48, Vec3::Y, 10.5), (Vec3::Y, 10.5));
                if (17.6..=19.).contains(&v.t) {
                    for side in [1., -1.] {
                        let palm = v.warming_arm(side).palm();
                        assert!(right.dot(palm).abs() > 1.95);
                    }
                }
            }
            assert_eq!(v.peek(Vec2::new(theta, 0.4)), Vec3::ZERO);
        }
    }

    #[test]
    fn split_clears_the_stones_and_beds_into_the_ash_on_either_side() {
        let scene = assets::load(include_bytes!("../../../campfire.glb")).unwrap();
        let mut ring = Vec::new();
        for n in scene.nodes.iter().filter(|n| n.name.starts_with("Stone")) {
            let t = match n.name.as_str() {
                "Stone8" => SOCKETS[0],
                "Stone5" => SOCKETS[1],
                _ => n.t,
            };
            let m = Mat4::from_scale_rotation_translation(n.s, n.r, t);
            for prim in &scene.meshes[n.mesh.unwrap()] {
                ring.extend(prim.pos.iter().map(|&p| m.transform_point3(p.into())));
            }
        }
        let log = scene.nodes.iter().find(|n| n.name == "Log1").unwrap();
        let bark = &scene.meshes[log.mesh.unwrap()][0].pos;
        for theta in [0., 1.2, PI, PI + 1.2] {
            for seed in [-1., 0., 1.] {
                let mut v = Gift::new(theta, 1.03, 10.5, 1.78, seed, 0., true);
                for i in 390..=624 {
                    v.t = i as f32 / 60.;
                    let inv = v.log().inverse();
                    for p in &ring {
                        let q = inv.transform_point3(*p);
                        assert!(
                            q.x.abs() > 1.78 * (SIZE + seed * 0.025) || Vec2::new(q.y, q.z).length() > 0.311,
                            "stone in split at t={}, theta={theta} seed={seed} {q:?}",
                            v.t
                        );
                    }
                }
                let pose = v.split.wood(v.log());
                let low = bark.iter().map(|&p| pose.transform_point3(p.into()).y).fold(f32::MAX, f32::min);
                assert!((GROUND - 0.05..GROUND + 0.01).contains(&low));
            }
        }
    }

    #[test]
    fn the_same_bed_can_burn_down_and_be_fed_repeatedly() {
        let mut nodes = vec![Node {
            parent: None,
            bt: Vec3::ZERO,
            br: Quat::IDENTITY,
            bs: Vec3::ONE,
            t: Vec3::ZERO,
            r: Quat::IDENTITY,
            s: Vec3::ONE,
            mesh: Some(0),
            world: Mat4::IDENTITY,
            smear: Vec3::ZERO,
        }];
        let mut order = vec![0];
        let scene = assets::load(include_bytes!("../../../campfire.glb")).unwrap();
        let wood = ["Log1", "Log2"].map(|name| {
            let log = scene.nodes.iter().find(|n| n.name == name).unwrap();
            Timber::fixture(&scene.meshes[log.mesh.unwrap()])
        });
        let mut bed = Bed::new(0, &mut nodes, &mut order);
        let size = nodes.len();
        for seed in [-0.5, 0.5, 1.] {
            let mut v = Gift::new(0., 1.03, 10.5, 1.78, seed, 0., false);
            let previous = bed.coals[0].node;
            v.t = 0.;
            bed.update(0., Some(&v), &mut nodes, &wood);
            assert_eq!(bed.coals[1].node, previous);
            assert_eq!(nodes[previous].mesh.is_some(), seed == 0.5);
            assert!(nodes[bed.node].mesh.is_none());
            let fallen = bed.coals[0].node;
            for t in [3.95, 4.0, 6., LIGHT, 14., END] {
                v.t = t;
                bed.update(0., Some(&v), &mut nodes, &wood);
                assert_eq!(nodes[fallen].mesh, Some(wood[0].broken));
                assert_eq!(nodes[bed.node].mesh.is_some(), t >= 4.);
                if t < 4. {
                    assert_eq!(bed.collapse, 1.);
                }
                if t == 6. {
                    assert_eq!(bed.paint().x, 0.);
                }
            }
            let last = (nodes[0].t, nodes[0].s);
            bed.update(0., None, &mut nodes, &wood);
            assert_eq!(last, (nodes[0].t, nodes[0].s));
            assert_eq!(bed.paint().w, seed);
            assert!(nodes[previous].mesh.is_none());
            if seed == -0.5 {
                continue;
            } // request the next gift immediately
            let mut prev = last.1.y;
            for _ in 0..3 {
                bed.update(70., None, &mut nodes, &wood);
                assert!(nodes[0].s.y < prev && nodes[0].s.y > 0.);
                prev = nodes[0].s.y;
            }
            assert_eq!(bed.split.unwrap().age, LIFE);
            assert!(nodes[fallen].mesh.is_none());
            assert_eq!(nodes.len(), size);
        }
    }
}
