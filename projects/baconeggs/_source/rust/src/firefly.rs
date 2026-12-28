//! The Firefly’s Reply. The visit holds its bearing in the world once the insect has chosen a stone.

use glam::{Mat3, Mat4, Quat, Vec3, Vec4};

use crate::face::Mood;
use crate::guest::{keys, Cue, Hand, Look};
use crate::{bez, smooth, PI, TAU};

const LAND: f32 = 2.05;
const CALL: f32 = 2.36;
const PUFF: f32 = 4.55;
const LIFT: f32 = 4.84;
const ANSWER: f32 = 9.85;
const BEAT: f32 = 0.86;
const END: f32 = 18.0;

// Same attack and falling tail for both speakers. The gap is as important as the light.
fn pair(t: f32) -> f32 {
    let pulse = |s| smooth(0.0, 0.22, s) * (1.0 - smooth(0.24, 0.64, s));
    pulse(t) + pulse(t - BEAT)
}

pub struct Reply {
    pub t: f32,
    perch: Vec3,
    stage: Mat3,
    phase: f32,
    reduced: bool,
}

impl Reply {
    pub fn new(stones: &[Vec3], theta: f32, count: u32, reduced: bool) -> Self {
        // Use the open side if the skillet handle would cross the two lights.
        // Keep that choice fixed, even if the viewer orbits during the visit.
        let mut stage = Mat3::from_rotation_y(theta);
        if stage.x_axis.dot(crate::HANDLE) > 0.36 {
            stage.x_axis = -stage.x_axis;
        }
        let near = stage * Vec3::new(1.55, -0.36, 1.55);
        let perch = stones
            .iter()
            .copied()
            .min_by(|a, b| a.distance_squared(near).total_cmp(&b.distance_squared(near)))
            .expect("the ring has stones")
            + Vec3::Y * 0.076;
        Self { t: 0.0, perch, stage, phase: count as f32 * 2.4, reduced }
    }

    pub fn step(&mut self, dt: f32) -> Vec<Cue> {
        let before = self.t;
        self.t += dt;
        let due = |at| before < at && at <= self.t;
        let mut cues = Vec::new();
        if due(PUFF) {
            cues.push(Cue::Breath);
        }
        if due(ANSWER) || due(ANSWER + BEAT) {
            cues.push(Cue::Whisper);
        }
        cues
    }

    pub fn over(&self) -> bool { self.t >= END }

    fn motion(&self) -> f32 {
        if self.reduced {
            0.38
        } else {
            1.0
        }
    }

    pub fn wide(&self) -> f32 {
        if self.reduced {
            return 0.0;
        }
        keys(&[(0., 0.), (3.6, 0.56), (6.2, 0.47), (10.9, 1.), (13.9, 1.), (END, 0.)], self.t)
    }

    pub fn focus(&self) -> Vec3 { self.stage * Vec3::new(0.43, -0.02, 0.44) }

    pub fn turn(&self) -> f32 {
        keys(
            &[
                (2.48, 0.),
                (3.46, 0.87),
                (4.60, 1.),
                (5.54, 0.79),
                (6.45, 0.24),
                (7.42, 0.20),
                (9., 0.8),
                (12.9, 0.96),
                (15.7, 0.64),
                (17.9, 0.),
            ],
            self.t,
        )
    }

    pub fn lean(&self) -> Vec3 {
        let reach = keys(&[(2.88, 0.), (4.12, 0.92), (4.44, 0.72), (4.76, 1.), (5.32, -0.36), (6.18, 0.)], self.t);
        let droop = smooth(5.55, 6.38, self.t) * (1.0 - smooth(7.31, 8.25, self.t));
        (self.perch.normalize() * (0.30 * reach) - Vec3::Y * (0.065 * reach + 0.095 * droop)) * self.motion()
    }

    pub fn lid(&self) -> f32 {
        // One slow blink as he looks down, another on the way into the smile.
        keys(&[(5.86, 1.), (6.02, 0.), (6.34, 1.), (14.49, 1.), (14.62, 0.), (14.92, 1.)], self.t)
    }

    pub fn mind(&self) -> (Mood, Look) {
        let t = self.t;
        if t < 2.47 {
            return (Mood::Content, Look::You);
        }
        let mood = if t < 4.05 {
            Mood::Wonder
        } else if t < 4.97 {
            Mood::Blow
        } else if t < 5.72 {
            Mood::Alert
        } else if t < 7.45 {
            Mood::Sheepish
        } else if t < 11.56 {
            Mood::Careful
        } else if t < 14.75 {
            Mood::Wonder
        } else {
            Mood::Tender
        };
        let watch = if (6.0..7.52).contains(&t) {
            self.stage * Vec3::new(-0.30, -0.46, 1.5) // breaks eye contact
        } else if (7.52..11.56).contains(&t) {
            self.ember().truncate()
        } else {
            self.lantern().truncate()
        };
        (mood, if t < 17.55 { Look::At(watch) } else { Look::You })
    }

    /// Mouthful of fire. The tail breaks free of his lips, and the head curls up and dies.
    pub fn breath(&self, mouth: Vec3) -> (Vec4, Vec4) {
        let s = self.t - PUFF;
        let width = smooth(0., 0.26, s) * (1. - smooth(0.44, 0.97, s)) * (0.19 + 0.18 * self.motion());
        let end = self.perch + Vec3::Y * (0.18 + 0.55 * smooth(0.37, 0.93, s));
        let tip = mouth.lerp(end, smooth(0., 0.55, s));
        let release = smooth(0.28, 0.86, s);
        (mouth.lerp(tip, release).extend(width * (0.22 + 0.4 * release)), tip.extend(width))
    }

    fn hand_pos(&self) -> Vec3 {
        let t = self.t;
        let rise = smooth(7.68, 9.24, t) * (1. - smooth(15.95, 17.38, t));
        let float = 0.018 * (t * 3.0).sin() * self.motion();
        self.stage * Vec3::new(1.67, 0.08 + rise * (0.61 + float), 1.01)
    }

    pub fn hand(&self, rest: Vec3) -> Option<Hand> {
        let t = self.t;
        let ext = smooth(7.45, 8.74, t) * (1. - smooth(16.2, 17.52, t));
        if ext <= 0.0 {
            return None;
        }
        let at = rest.lerp(self.hand_pos(), ext);
        let via = (rest + at) * 0.5 + self.stage * Vec3::new(0.10, -0.22, 0.04) * ext;
        let grip = smooth(8.86, 9.57, t) * (1. - smooth(15.94, 16.64, t));
        Some(Hand { at, ext, grip, via: Some(via) })
    }

    /// The bisector of the two fingertips in the flame shader.
    pub fn fingers(&self) -> (Vec3, Vec3) {
        let d = self.stage * Vec3::new(0.214, 0.977, 0.0);
        (d, d.cross(self.stage * Vec3::Z))
    }

    pub fn ember(&self) -> Vec4 {
        let t = self.t;
        let at = self.hand_pos() + self.fingers().0 * 0.38;
        let glow = 0.12 * smooth(9.24, 9.58, t) + 0.88 * pair(t - ANSWER) + 0.58 * smooth(11.44, 12.75, t);
        at.extend(glow * (1. - smooth(15.5, 16.26, t)))
    }

    pub fn fade(&self) -> f32 { smooth(0.0, 0.72, self.t) * (1. - smooth(16.15, 17.71, self.t)) }

    /// World position of the light in the tail, and its brightness.
    pub fn lantern(&self) -> Vec4 {
        let t = self.t;
        let m = self.motion();
        let q = self.phase;
        let world = |x, y, z| self.stage * Vec3::new(x, y, z);
        let bob = world(0.024 * (4.3 * t + q).sin(), 0.042 * (5.8 * t + q).sin(), 0.035 * (3.5 * t).cos()) * m;
        let refuge = self.perch.lerp(world(2.64, 0.85, -1.12), m.max(0.56)) + bob;
        let near = self.ember().truncate() + world(0.335, 0.025, -0.01) + bob;
        let at = if t < LAND {
            let k = smooth(-0.36, LAND, t);
            let start = self.perch.lerp(world(3.02, 1.22, -1.28), m);
            let drift = world(0.13 * (5. * t + q).sin(), 0.17 * (4.2 * t + q).sin(), 0.) * (m * (PI * k).sin());
            bez(start, self.perch + world(0.8, 1.11, 0.52) * m, self.perch, k) + drift
        } else if t < LIFT {
            self.perch
        } else if t < 11.36 {
            let fly = smooth(LIFT, 6.32, t);
            let jump = smooth(LIFT, if self.reduced { 5.10 } else { 5.23 }, t) * (1.0 - fly);
            self.perch.lerp(refuge, fly) + world(0.69, 0.92, 0.10) * (jump * m.max(0.58))
        } else if t < 12.98 {
            bez(refuge, near + world(0.62, 0.49, 0.48) * m, near, smooth(11.36, 12.98, t))
        } else {
            let leave = smooth(15.12, 17.96, t);
            bez(near, near + world(0.89, 0.22, -0.20) * m, world(1.54, 1.55, -3.25) + bob, leave)
        };
        let level = keys(
            &[
                (0., 0.60),
                (LAND, 0.13),
                (LIFT, 0.13),
                (5.15, 0.48),
                (6.53, 0.06),
                (11.10, 0.06),
                (12.83, 0.91),
                (15.36, 0.79),
                (17.5, 0.48),
            ],
            t,
        );
        at.extend((level + 0.87 * pair(t - CALL)) * self.fade())
    }

    pub fn insect(&self, at: Vec3) -> (Mat4, f32) {
        let t = self.t;
        let flying = 1. - smooth(LAND - 0.04, LAND + 0.27, t) + smooth(LIFT - 0.09, LIFT + 0.03, t);
        let beat = (TAU * (if self.reduced { 2.4 } else { 7.3 }) * t + self.phase).sin();
        let wing = flying * (0.72 + 0.27 * self.motion() * beat);
        let yaw = keys(
            &[
                (0., 0.83),
                (LAND, -0.38),
                (LIFT, -0.38),
                (5.34, -2.27),
                (6.8, 0.63),
                (11.7, 0.69),
                (12.94, 0.23),
                (15.16, 0.23),
                (16.6, -1.62),
            ],
            t,
        );
        let pitch = flying * (-0.31 + 0.08 * (5.1 * t).sin());
        let rot = Quat::from_rotation_y(yaw) * Quat::from_rotation_z(pitch);
        (Mat4::from_translation(at) * Mat4::from_mat3(self.stage) * Mat4::from_quat(rot), wing)
    }

    /// The first few calls spread beyond the stones in little groups. Their
    /// different depths let the camera look between them and the stone ring.
    pub fn echoes(&self) -> impl Iterator<Item = (Vec4, f32)> + '_ {
        const BANK: [(f32, f32, f32); 24] = [
            (-2.54, -0.24, -2.6),
            (2.38, 0.27, -3.4),
            (-1.78, 0.52, -4.05),
            (-3.19, 0.41, -2.38),
            (1.39, 0.26, -4.12),
            (3.06, -0.13, -2.14),
            (3.43, 0.42, -3.04),
            (-2.97, 0.19, -3.52),
            (-1.13, 0.72, -4.65),
            (2.17, -0.36, -3.19),
            (-3.65, -0.43, -1.74),
            (3.93, 0.79, -2.42),
            (-2.21, 0.64, -3.67),
            (1.88, 0.90, -4.22),
            (3.59, -0.11, -1.44),
            (-4.03, 0.52, -2.73),
            (-1.81, -0.21, -2.68),
            (2.73, 0.32, -2.60),
            (0.85, 0.56, -5.16),
            (-3.44, 0.70, -3.69),
            (4.45, 0.12, -2.82),
            (-4.24, 0.05, -2.20),
            (-2.89, -0.25, -1.67),
            (3.16, 0.73, -3.96),
        ];
        BANK.into_iter().enumerate().filter_map(move |(i, (x, y, z))| {
            let q = i as f32;
            let phase = q * 2.4 + self.phase;
            let t = self.t - 13.93 - 0.35 * (q / 3.).floor().sqrt() - 0.19 * (i % 3) as f32;
            if t <= 0.0 {
                return None;
            }
            let drift = self.motion() * t;
            let at = Vec3::new(
                x + 0.17 * (1.8 * drift + phase).sin(),
                y + (0.23 + 0.12 * phase.sin()) * drift,
                z - 0.34 * drift,
            );
            let fade = smooth(0., 0.38, t) * (1. - smooth(16.61 + 0.47 * phase.cos(), 17.92, self.t));
            let size = if i < 6 { 1.0 } else { 0.70 + 0.14 * phase.cos() };
            let intensity = fade * size * (0.24 + 0.62 * pair(t * (0.96 + 0.13 * phase.sin())));
            Some(((self.stage * at).extend(intensity), size))
        })
    }
}
