//! Someone walks past the fire, clips a stone out of the ring and never looks back. The fire sees it all, gives
//! you a look, then reaches out and puts the stone back.
//!
//! Everything here is a function of the time since the visit began, so it can be scrubbed. `lib.rs` asks where the
//! boots, the stone and the hand are, and acts on the cues (dust, thuds, prints) as they fall due.

use glam::{Mat3, Mat4, Quat, Vec2, Vec3, Vec4};

use crate::face::Mood;
use crate::{camper, Piece, Pose};
use crate::guest::{keys, Cue, Hand, Look, GROUND};
use crate::{bez, ease_io, ease_out, ease_out_back, smooth, PI, TAU};

/// The boot asset and the stride are in boot space. The upper body is in world units.
pub const SCALE: f32 = 0.67;
const SHIN: f32 = 3.15;
const THIGH: f32 = 3.28;
const TRACK: f32 = 0.75;
/// From one foot to the other, and how long each step takes: an unhurried trudge.
const STRIDE: f32 = 3.3;
const PACE: f32 = 0.82;
const SPEED: f32 = STRIDE / PACE;
/// Share of a step each foot spends on the ground, either side of being straight under the hips.
const HOLD: f32 = 0.60 * PACE;
/// Where the near foot stands before the swing that catches the stone, along the path from there.
const LAST: f32 = -3.5;
/// How much further the feet land after the stumble, and how much later the first one does.
const LURCH: (f32, f32) = (0.35, 0.14);
/// The path runs a little toward the viewer.
const SLANT: f32 = 0.66;
/// The boot from ankle to toe, less a little for the angle it is at.
const TOE: f32 = 1.38;
/// Where the leg turns in the boot (ANKLE in visitors.py), the ball of the foot, and the ends of the sole.
const HINGE: Vec3 = Vec3::new(0.0, 0.60, -0.15);
const BALL: Vec3 = Vec3::new(0.0, 0.12, 0.62);
const HEEL: Vec3 = Vec3::new(0.0, 0.0, -0.75);
const TIP: Vec3 = Vec3::new(0.0, 0.09970, 1.39978);

/// Seconds into the visit when the toe meets the stone. The rest of the beats count from there.
pub const KICK: f32 = 3.7;
const TUMBLE: f32 = 1.25;
const REACH: f32 = 3.60;
const GRIP: f32 = 4.35;
const LIFT: f32 = 4.75;
const CARRY: f32 = 5.20;
const LOWER: f32 = 6.45;
const DOWN: f32 = 6.75;
const TURN: f32 = 7.45;
const PATS: [f32; 2] = [8.45, 8.78];
const BACK: f32 = 9.05;
const HOME: f32 = 9.75;
const END: f32 = 12.2;

#[derive(Clone, Copy)]
pub struct Foot {
    pub boot: Mat4,
    /// How far the toes and the ankle of the boot are bent.
    pub bend: Vec2,
    /// Heel and toe on the ground, for the shadow it throws from the fire.
    pub sole: Vec4,
    pub lift: f32,
    pub mirrored: bool,
}

fn bent(p: Vec3, toe: f32) -> Vec3 {
    if p.z < BALL.z { p } else { BALL + Quat::from_rotation_x(-toe) * (p - BALL) }
}

pub struct Walker {
    pub feet: [Foot; 2],
    pub legs: [Pose; 2],
    pub coat: Mat4,
    head: Mat4,
    arms: [camper::Arm; 2],
    pub opacity: f32,
    blink: f32,
    sway: f32,
}

impl Walker {
    pub fn cast<'a>(&self, kit: &'a [Piece], out: &mut Vec<(&'a Piece, Pose)>) {
        camper::cast_body(kit, out, self.coat, self.head, None, camper::Expression { sway: self.sway, smile: 0.15, blink: self.blink });
        for (arm, side) in self.arms.iter().zip([1., -1.]) {
            arm.cast(side, kit, out);
        }
    }
}

/// The stone that gets kicked: its place in the ring and its shape.
pub struct Stone {
    pub node: usize,
    pub home: Vec3,
    pub rot: Quat,
    pub shape: Vec<Vec3>,
}

impl Stone {
    /// Height of the centre when the lowest vertex touches the ground.
    fn resting_height(&self, rot: Quat) -> f32 {
        GROUND - 0.02 - self.shape.iter().map(|&p| (rot * p).y).fold(f32::MAX, f32::min)
    }
}

pub struct Visit {
    pub t: f32,
    pub stone: Stone,
    /// 1 when they walk to the right, -1 to the left.
    pub dir: f32,
    /// How many times this has happened before.
    pub again: u32,
    along: Vec3,
    /// Square to the path, toward the fire.
    across: Vec3,
    rest: Vec3,
    rest_rot: Quat,
    curl: Vec3,
    axis: Vec3,
    spin: f32,
}

impl Visit {
    pub fn new(stone: Stone, dir: f32, again: u32) -> Visit {
        let along = Vec3::new(dir * SLANT.cos(), 0.0, SLANT.sin());
        let across = Vec3::new(-dir * SLANT.sin(), 0.0, SLANT.cos());
        let out = |a: f32, b: f32| stone.home + along * a + across * b;
        let (mut rest, curl) = (out(1.50, 0.88), out(1.40, -0.02));
        let axis = Vec3::Y.cross((rest - stone.home).normalize());
        let spin = TAU * 1.5 + 0.55;
        let rest_rot = Quat::from_axis_angle(axis, spin) * stone.rot;
        rest.y = stone.resting_height(rest_rot);
        Visit { t: 0.0, stone, dir, again, along, across, rest, rest_rot, curl, axis, spin }
    }

    pub fn over(&self) -> bool {
        self.t > KICK + END
    }

    /// Seconds since the kick.
    fn beat(&self) -> f32 {
        self.t - KICK
    }

    // ---------------------------------------------------------------- the walk

    /// The k-th footfall of the near (0) or far (1) foot: how far along the path, when it lands, when it leaves.
    fn fall(foot: usize, k: i32) -> (f32, f32, f32) {
        let plan = LAST + STRIDE * (2 * k + foot as i32) as f32;
        let after = k >= 1;
        let late = if after && k == 1 && foot == 0 { LURCH.1 } else { 0.0 };
        (plan + if after { LURCH.0 } else { 0.0 }, KICK + plan / SPEED - HOLD + late, KICK + plan / SPEED + HOLD)
    }

    fn point(&self, foot: usize, s: f32) -> Vec3 {
        let start = self.stone.home - self.along * (TOE * SCALE + 0.22) - self.across * (0.06 + TRACK * foot as f32);
        Vec3::new(start.x, GROUND, start.z) + self.along * (s * SCALE)
    }

    // The toe and heel pivot around the planted tread, including the ankle
    // shift while the boot rolls from one end of the sole to the other.
    fn roll(pitch: f32, toe: f32) -> f32 {
        let pivot = if pitch < 0. { HEEL } else { TIP };
        pivot.z - (Quat::from_rotation_x(pitch) * bent(pivot, toe)).z
    }

    pub fn foot(&self, foot: usize) -> Foot {
        let t = self.t;
        let k = (-4..8).rev().find(|&k| Self::fall(foot, k).1 <= t).unwrap_or(-4);
        let (here, land, leave) = Self::fall(foot, k);
        let trips = foot == 0 && k == 0;
        // Pitch is positive with the toe down. Measure along the trail in boot space.
        let (s, pitch, toe, clear);
        if t < leave {
            let u = (t - land) / (leave - land);
            pitch = -0.32 * (1.0 - smooth(0.0, 0.15, u)) + 0.74 * smooth(0.48, 1., u).powf(1.2);
            toe = (pitch * 0.62).clamp(0.0, 0.45);
            s = here + Self::roll(pitch, toe);
            clear = 0.0;
        } else {
            let (next, lands, _) = Self::fall(foot, k + 1);
            let u = (t - leave) / (lands - leave);
            let from = here + Self::roll(0.74, 0.45);
            let next = next + Self::roll(-0.32, 0.);
            if trips {
                // Catch the toe, then hurry the foot down ahead of the body.
                let hit = (KICK - leave) / (lands - leave);
                let free = hit + 0.15;
                s = if u < hit {
                    from * (1. - (u / hit).powi(2))
                } else if u < free {
                    0.10 * ease_out((u - hit) / 0.15)
                } else {
                    0.10 + (next - 0.10) * ease_io((u - free) / (1.0 - free))
                };
                pitch = keys(&[(0., 0.74), (0.14, 0.82), (hit, 0.24), (hit + 0.07, 0.52), (free + 0.08, 0.34), (0.86, -0.22), (1., -0.32)], u);
                clear = keys(&[(0., 0.), (hit * 0.6, 0.48), (hit, 0.07), (free, 0.13), (0.80, 0.46), (1., 0.)], u);
            } else {
                s = from + (next - from) * smooth(0., 1., u);
                pitch = keys(&[(0., 0.74), (0.16, 0.84), (0.46, 0.36), (0.74, -0.10), (1., -0.32)], u);
                clear = keys(&[(0., 0.), (0.30, 0.17), (0.62, 0.15), (0.84, 0.17), (1., 0.)], u);
            }
            toe = 0.45 * (1.0 - smooth(0.0, 0.22, u));
        }
        let turn = Quat::from_rotation_x(pitch);
        // Support points on the bottom edge of BootSole. All but the heel
        // are beyond the toe flex zone, so they get its full rotation.
        let low = [HEEL, Vec3::new(0., 0.00157, 0.81649), Vec3::new(0., 0.00806, 0.89563),
            Vec3::new(0., 0.02029, 0.98110), TIP, Vec3::new(0., 0.11370, 1.42977)]
            .into_iter().map(|p| (turn * bent(p, toe)).y).fold(f32::MAX, f32::min);
        let at = self.point(foot, s) + Vec3::Y * ((clear - low) * SCALE);
        let face = Quat::from_mat3(&Mat3::from_cols(Vec3::Y.cross(self.along), Vec3::Y, self.along));
        let boot = Mat4::from_scale_rotation_translation(Vec3::splat(SCALE), face * turn, at);
        let a = boot.transform_point3(HEEL);
        let b = boot.transform_point3(bent(TIP, toe));
        let mirrored = (foot == 0) == (self.dir > 0.0);
        Foot { boot, bend: Vec2::new(toe, 0.), sole: Vec4::new(a.x, a.z, b.x, b.z), lift: clear * SCALE, mirrored }
    }

    pub fn walker(&self) -> Option<Walker> {
        let b = self.beat();
        let phase = PI * (b - LAST / SPEED) / PACE;
        let stumble = smooth(0., 0.28, b) * (1. - smooth(0.38, 1.14, b));
        let swing = b * SPEED + 0.42 * stumble + LURCH.0 * smooth(0., 0.84, b);
        let mut pelvis = self.point(0, swing) - self.across * (TRACK * 0.5 - 0.07 * phase.cos());
        let opacity = 1. - smooth(5.45, 7.25, pelvis.length());
        if opacity <= 0. { return None; }

        // Both legs share a pelvis. Lower it on the long recovery step
        // instead of stretching a thigh or pulling a planted heel off the ground.
        let mut feet = [self.foot(0), self.foot(1)];
        let hips = [self.across * 0.41, -self.across * 0.41];
        pelvis.y += (6.66 + 0.12 * (2. * phase).cos() - 0.19 * stumble) * SCALE;
        let reach = (SHIN + THIGH - 0.02) * SCALE;
        for (f, offset) in feet.iter().zip(hips) {
            let ankle = f.boot.transform_point3(HINGE);
            let span = (pelvis + offset - ankle).with_y(0.);
            pelvis.y = pelvis.y.min(ankle.y + (reach * reach - span.length_squared()).sqrt());
        }
        let legs = std::array::from_fn(|i| {
            let f = &mut feet[i];
            let ankle = f.boot.transform_point3(HINGE);
            let to = (pelvis + hips[i] - ankle) / SCALE;
            let axis = to.normalize();
            let fore = self.along.reject_from_normalized(axis).normalize();
            let along = (SHIN * SHIN + to.length_squared() - THIGH * THIGH) / (2. * to.length());
            let knee = axis * along + fore * (SHIN * SHIN - along * along).sqrt();
            let up = knee.normalize();
            let ahead = self.along.reject_from_normalized(up).normalize();
            let shin = Mat3::from_cols(up.cross(ahead), up, ahead);
            let thigh = shin.transpose() * (to - knee).normalize();
            let l = f.boot.inverse().transform_vector3(up);
            f.bend.y = (l.z.atan2(l.y) * 0.62).clamp(-0.34, 0.34);
            Pose {
                model: Mat4::from_scale_rotation_translation(Vec3::splat(SCALE), Quat::from_mat3(&shin), ankle),
                deform: Vec4::new(12., SHIN, THIGH, 0.),
                limb: Mat3::from_quat(Quat::from_rotation_arc(Vec3::Y, thigh)),
                wob: Vec2::ZERO, flop: Vec3::ZERO,
            }
        });

        // The camper faces local -X. Shoulders counter-rotate against the
        // stride, arms swing opposite the legs and spread to catch the stumble.
        let stage = Mat3::from_cols(-self.along, Vec3::Y, Vec3::Y.cross(self.along));
        let sway = phase.sin() * self.dir;
        let coat = Mat4::from_translation(pelvis) * Mat4::from_mat3(stage)
            * Mat4::from_rotation_y(0.10 * sway) * Mat4::from_rotation_z(0.08 + 0.22 * stumble);
        let nod = 0.17 * smooth(-0.12, 0.14, b) * (1. - smooth(0.22, 0.73, b));
        let head = coat * Mat4::from_translation(Vec3::new(-0.18, 3.22, 0.))
            * Mat4::from_rotation_y(-0.08 * sway - self.dir * (0.15 + nod))
            * Mat4::from_rotation_z(0.05 + nod);
        let arms = [1., -1.].map(|side| {
            let swing = -0.36 * side * sway;
            let shoulder = coat * Mat4::from_translation(Vec3::new(-0.06, 2.11, 0.94 * side))
                * Mat4::from_rotation_x(-side * (0.12 + 0.51 * stumble))
                * Mat4::from_rotation_z(PI * 0.5 + 0.19 - swing) * Mat4::from_scale(Vec3::splat(0.88));
            let upper = shoulder * Mat4::from_translation(-Vec3::X * camper::UPPER);
            let forearm = upper * Mat4::from_rotation_z(-0.34 - 0.39 * stumble)
                * Mat4::from_translation(-Vec3::X * camper::FOREARM) * Mat4::from_rotation_x(1.25 * side);
            camper::Arm::new(forearm, 0.14 + 0.48 * stumble, forearm, upper, Quat::IDENTITY)
        });
        let blink = smooth(0., 0.075, b) * (1. - smooth(0.10, 0.22, b));
        Some(Walker { feet, legs, coat, head, arms, opacity, blink, sway: 0.045 * sway + nod })
    }

    /// Pull back just for the crossing. Resume the close shot for the repair.
    pub fn framing(&self, aspect: f32, target: Vec3, radius: f32, angles: Vec2) -> (Vec3, f32) {
        let k = smooth(0., 1.38, self.t) * (1. - smooth(6.25, 8.25, self.t));
        if k == 0. { return (target, radius); }
        // Follow the path, not the bob of the head or the swing of a foot.
        let path = self.point(0, self.beat() * SPEED) - self.across * (TRACK * 0.5);
        let crown = path + Vec3::Y * 9.05;
        // Leave room for the fingers before the camper throws her arms out.
        // The far arm reaches forward while the near arm swings to the side.
        let brace = smooth(-1.35, 0.22, self.beat()) * (1. - smooth(0.46, 2.35, self.beat()));
        let center = (0.48 * path + (self.along * 0.62 - self.across * 0.22) * brace).with_y(3.28);
        let hands = path + Vec3::Y * 3.45;
        let trail = hands - self.along * 1.55;
        let lead = hands + self.along * 1.88;
        let wide = crate::frame_radius(angles, aspect, center, [
            crown - self.along * 0.8, crown + self.along * 1.6,
            path - self.along * 2.1, path + self.along * 2.4,
            trail - self.across * 1.45, trail + self.across * (1.45 + 1.44 * brace),
            lead + self.across * 1.45, lead + self.along * (0.73 * brace) - self.across * (1.45 + 1.08 * brace),
            Vec3::new(0., GROUND, 1.6), Vec3::new(-2., GROUND, 0.), Vec3::new(2., GROUND, 0.),
        ]).max(5.8 / (crate::camera_fov(aspect) * 0.5).tan()).max(14.25);
        (target.lerp(center, k), radius + (wide - radius) * k)
    }

    // ---------------------------------------------------------------- the stone

    /// Put back, but proud of its socket and not quite straight.
    fn askew(&self) -> (Vec3, Quat) {
        (self.stone.home + Vec3::Y * 0.085, Quat::from_rotation_y(0.62 * self.dir) * Quat::from_axis_angle(self.along, 0.16) * self.stone.rot)
    }

    /// Each hop: when it lands and how high it got.
    const HOPS: [(f32, f32); 3] = [(0.36, 0.52), (0.62, 0.20), (0.78, 0.06)];

    /// Where the stone is and how it's turned.
    pub fn stone(&self) -> (Vec3, Quat) {
        let b = self.beat();
        if b <= 0.0 || b > PATS[1] + 0.2 {
            return (self.stone.home, self.stone.rot);
        }
        if b < TUMBLE {
            let u = b / TUMBLE;
            let q = 1.0 - (1.0 - u).powf(2.3);
            let mut p = bez(self.stone.home, self.curl, self.rest, q);
            // it rolls past its balance, rocks back and settles
            let sway = 0.20 * (1.0 - u) * (u * 17.0).sin() * smooth(0.45, 0.75, u);
            let rot = Quat::from_axis_angle(self.axis, self.spin * q + sway) * self.stone.rot;
            let mut from = 0.0;
            let mut hop = 0.0;
            for (to, high) in Self::HOPS {
                if b >= from && b < to {
                    let v = (b - from) / (to - from);
                    hop = high * 4.0 * v * (1.0 - v);
                }
                from = to;
            }
            p.y = self.stone.home.y + (self.stone.resting_height(rot) - self.stone.home.y) * smooth(0.0, 0.10, b) + hop;
            return (p, rot);
        }
        let (put, put_rot) = self.askew();
        if b < LIFT {
            (self.rest, self.rest_rot)
        } else if b < DOWN {
            let v = ease_io(((b - CARRY) / (LOWER - CARRY)).clamp(0.0, 1.0));
            (self.palm(b) - self.hold(), self.rest_rot.slerp(put_rot, v))
        } else {
            // turned true in two nudges, then patted down
            let v = 0.55 * ease_out_back(((b - TURN) / 0.32).clamp(0.0, 1.0)) + 0.45 * ease_out_back(((b - TURN - 0.45) / 0.32).clamp(0.0, 1.0));
            let sunk = PATS.iter().map(|&p| 0.5 * smooth(0.0, 0.05, b - p)).sum::<f32>();
            (put.lerp(self.stone.home, sunk), put_rot.slerp(self.stone.rot, v))
        }
    }

    // ---------------------------------------------------------------- the hand

    /// From the stone's middle to the hand that holds it: on top, and on the side nearer the fire.
    fn hold(&self) -> Vec3 {
        Vec3::new(-self.dir * 0.17, 0.20, 0.03)
    }

    /// The path of the hand while it has hold of the stone.
    fn palm(&self, b: f32) -> Vec3 {
        let (from, to) = (self.rest + self.hold(), self.askew().0 + self.hold());
        let over = to + Vec3::Y * 0.46;
        if b < CARRY {
            // it's heavier than it looks
            let u = (b - LIFT) / (CARRY - LIFT);
            let strain = Vec3::new((b * 61.0).sin(), 0.0, (b * 47.0).cos()) * 0.012 * (1.0 - u);
            from + strain + Vec3::Y * 0.10 * u * u
        } else if b < LOWER {
            let u = (b - CARRY) / (LOWER - CARRY);
            let from = from + Vec3::Y * 0.10;
            let mid = (from + over) * 0.5 + Vec3::new(self.dir * 0.10, 0.62, 0.10);
            bez(from, mid, over, ease_io(u)) - Vec3::Y * 0.05 * (PI * 3.0 * u).sin() * (1.0 - u)
        } else {
            let u = ((b - LOWER) / (DOWN - LOWER)).min(1.0);
            over.lerp(to, u * u)
        }
    }

    /// The fire's hand, given where it rests at his side.
    pub fn hand(&self, side: Vec3) -> Option<Hand> {
        let b = self.beat();
        if !(REACH..HOME).contains(&b) {
            return None;
        }
        let hover = self.rest + self.hold() + Vec3::Y * 0.24;
        let to = self.askew().0 + self.hold();
        let top = self.stone.home + Vec3::new(-self.dir * 0.10, 0.36, 0.02);
        let above = top + Vec3::Y * 0.26;
        let (at, ext, grip) = if b < GRIP {
            let u = (b - REACH) / (GRIP - REACH);
            (side.lerp(hover, ease_io(u)) + Vec3::Y * 0.30 * (PI * u).sin(), smooth(0.0, 0.35, u), 0.0)
        } else if b < LIFT {
            let u = (b - GRIP) / (LIFT - GRIP);
            (hover.lerp(self.rest + self.hold(), ease_io((u * 1.6).min(1.0))), 1.0, smooth(0.35, 0.9, u))
        } else if b < DOWN {
            (self.palm(b), 1.0, 1.0)
        } else if b < TURN {
            let u = (b - DOWN) / (TURN - DOWN);
            (to.lerp(above, ease_io((u * 1.5).min(1.0))), 1.0, 1.0 - smooth(0.0, 0.35, u))
        } else if b < BACK {
            // two nudges, two pats
            let v = b - TURN;
            let nudge = |at: f32| smooth(at - 0.10, at, v) * (1.0 - smooth(at + 0.22, at + 0.36, v));
            let push = nudge(0.08) + nudge(0.53);
            let pat = PATS.iter().map(|&p| { let d = b - p; if d < 0.0 { smooth(-0.14, 0.0, d) } else { 1.0 - smooth(0.05, 0.20, d) } }).fold(0.0f32, f32::max);
            let swipe = Vec3::new(-self.dir * 0.16, 0.0, 0.16).lerp(Vec3::new(self.dir * 0.10, 0.0, -0.06), smooth(0.0, 0.32, v % 0.45));
            (above.lerp(top, (push * 0.75).max(pat)) + swipe * push, 1.0, 0.35 * push)
        } else {
            let u = (b - BACK) / (HOME - BACK);
            (above.lerp(side, ease_io(u)), 1.0 - smooth(0.50, 1.0, u), 0.0)
        };
        Some(Hand { at, ext, grip, via: None })
    }

    // ---------------------------------------------------------------- the fire's part

    /// What he makes of it, and where he looks.
    pub fn mind(&self) -> (Mood, Look) {
        let b = self.beat();
        let stone = Look::At(self.stone().0);
        let boots = |s: f32| Look::At(self.point(0, b * SPEED + s) + Vec3::Y * 0.7);
        match b {
            // by the third time he knows the tread
            _ if b < -2.0 => (if self.again >= 2 { Mood::Cross } else { Mood::Alert }, Look::At(self.stone.home - self.along * 5.5 + Vec3::Y * 0.6)),
            _ if b < 0.02 => (if self.again >= 2 { Mood::Cross } else { Mood::Alert }, boots(0.4)),
            _ if b < 0.75 => (Mood::Surprised, stone),
            _ if b < 2.15 => (Mood::Cross, boots(0.0)),
            _ if b < 2.85 => (Mood::Alert, stone),
            _ if b < REACH => (Mood::Deadpan, Look::You),
            _ if b < GRIP + 0.25 => (Mood::Deadpan, stone),
            _ if b < DOWN => (Mood::Effort, stone),
            _ if b < TURN => (Mood::Confused, stone),
            _ if b < BACK => (Mood::Content, stone),
            _ => (if self.again.is_multiple_of(2) { Mood::Smug } else { Mood::Happy }, Look::You),
        }
    }

    /// How far he turns toward the action, -1 left to 1 right.
    pub fn turn(&self) -> f32 {
        let b = self.beat();
        self.dir * keys(&[(-KICK, 0.0), (-2.6, -0.85), (-0.7, -0.5), (0.5, 0.9), (2.6, 1.0), (3.0, 0.1), (3.6, 0.6), (8.9, 0.8), (9.6, 0.0)], b)
    }

    /// 0 to 1: how much the camera has stepped back to take it all in.
    pub fn wide(&self) -> f32 {
        let b = self.beat();
        smooth(-KICK, -1.2, b) * (1.0 - smooth(9.0, END - 0.2, b))
    }

    /// The gap in the ring: where, how big, and 1 while it's empty.
    pub fn socket(&self) -> Vec4 {
        let b = self.beat();
        Vec4::new(self.stone.home.x, self.stone.home.z, 0.27, if b > 0.02 && b < PATS[1] { 1.0 } else { 0.0 })
    }

    /// Move on by dt, and list what happened on the way.
    pub fn step(&mut self, dt: f32) -> Vec<Cue> {
        let (a, b) = (self.t, self.t + dt);
        self.t = b;
        let due = |t: f32| t > a && t <= b;
        let mut out = Vec::new();
        for foot in 0..2 {
            for k in -4..8 {
                let (s, land, leave) = Self::fall(foot, k);
                let at = self.point(foot, s);
                let side = if (foot == 0) == (self.dir > 0.0) { -1.0 } else { 1.0 };
                if due(land + 0.05) {
                    let near = 1.0 / (1.0 + (at.length() / 3.6).powi(2));
                    out.push(Cue::Step { at, along: self.along, weight: near * if foot == 0 && k == 1 { 1.9 } else { 1.05 }, side });
                }
                if due(leave - 0.02) {
                    out.push(Cue::Push { at: at + self.along * (0.9 * SCALE), along: self.along });
                }
            }
        }
        if due(KICK) {
            out.push(Cue::Kick { at: self.stone.home, along: self.along });
        }
        for (i, (t, _)) in Self::HOPS.into_iter().enumerate() {
            if due(KICK + t) {
                let p = self.stone().0;
                out.push(Cue::Knock { at: Vec3::new(p.x, GROUND, p.z), weight: [1.0, 0.6, 0.35][i] });
            }
        }
        for (t, weight) in [(DOWN, 1.0), (PATS[0], 0.55), (PATS[1], 0.7)] {
            if due(KICK + t) {
                out.push(Cue::Knock { at: Vec3::new(self.stone.home.x, GROUND, self.stone.home.z), weight });
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{assets, camera_fov, DEFAULT_RADIUS, DEFAULT_TARGET, SOCKETS};

    fn visit(dir: f32) -> Visit {
        let camp = assets::load(include_bytes!("../../../campfire.glb")).unwrap();
        let (name, home) = if dir < 0. { ("Stone8", SOCKETS[0]) } else { ("Stone5", SOCKETS[1]) };
        let n = camp.nodes.iter().find(|n| n.name == name).unwrap();
        let shape = camp.meshes[n.mesh.unwrap()][0].pos.iter().copied().map(Vec3::from).collect();
        Visit::new(Stone { node: 0, home, shape, rot: n.r }, dir, 0)
    }

    fn sole() -> Vec<Vec3> {
        let file = assets::load(include_bytes!("../../../visitors.glb")).unwrap();
        let rubber = file.meshes.iter().flatten().find(|p| p.material == "M_Sole").unwrap();
        rubber.pos.iter().copied().map(Vec3::from).collect()
    }

    // Match the gradual toe bend in the vertex shader, independently of
    // the support points used to place each boot.
    fn vertex(f: &Foot, mut p: Vec3) -> Vec3 {
        if f.mirrored { p.x = -p.x; }
        let toe = -f.bend.x * smooth(0.50, 0.78, p.z);
        f.boot.transform_point3(BALL + Quat::from_rotation_x(toe) * (p - BALL))
    }

    #[test]
    fn soles_roll_on_the_earth_without_slipping_or_floating_through_the_stumble() {
        let sole = sole();
        let mut v = visit(1.);
        let mut supports = [0, 0];
        for tick in 0..=420 {
            v.t = tick as f32 / 60.;
            let Some(w) = v.walker() else { continue };
            assert!(w.feet.iter().any(|f| f.lift == 0.), "airborne at {}", v.t);
            for (i, f) in w.feet.iter().enumerate() {
                let low = sole.iter().map(|&p| vertex(f, p).y).fold(f32::MAX, f32::min);
                assert!((low - GROUND - f.lift).abs() < 0.0021, "t={} foot={i} y={low}", v.t);
                if f.lift > 0. { continue; }
                supports[i] += 1;
                let (s, _, _) = (-4..8).map(|k| Visit::fall(i, k))
                    .find(|&(_, a, b)| (a..=b).contains(&v.t)).unwrap();
                let pivot = if f.boot.z_axis.y > 0. { HEEL } else { TIP };
                let planted = v.point(i, s + pivot.z);
                let contact = vertex(f, pivot).with_y(GROUND);
                assert!(planted.distance(contact) < 0.001, "sliding at {}", v.t);
            }
        }
        assert!(supports.into_iter().all(|count| count > 90));
    }

    #[test]
    fn sole_meets_the_actual_stone_on_the_kick_cue_in_both_directions() {
        let sole = sole();
        for dir in [-1., 1.] {
            let mut v = visit(dir);
            let surface: Vec<_> = v.stone.shape.iter().map(|&p| v.stone.home + v.stone.rot * p).collect();
            for (t, hit) in [(KICK - 0.08, false), (KICK, true)] {
                v.t = t;
                let boot = v.foot(0);
                let gap = sole.iter().filter(|p| p.z > 0.85).map(|&p| {
                    let toe = vertex(&boot, p);
                    surface.iter().map(|q| q.distance(toe)).fold(f32::MAX, f32::min)
                }).fold(f32::MAX, f32::min);
                assert!(if hit { gap < 0.045 } else { gap > 0.1 }, "dir={dir} t={t} gap={gap}");
            }
        }
    }

    #[test]
    fn walking_joints_stay_connected_with_forward_knees_and_human_proportions() {
        for dir in [-1., 1.] {
            let mut v = visit(dir);
            let mut poses = 0;
            for tick in 0..=840 {
                v.t = tick as f32 / 120.;
                let Some(w) = v.walker() else { continue };
                poses += 1;
                let pelvis = w.coat.w_axis.truncate();
                let head = w.head.w_axis.truncate();
                let height = head.y + 0.83 - GROUND;
                assert!((7.7..9.).contains(&height), "t={} height={height}", v.t);
                assert!((0.47..0.58).contains(&((pelvis.y - GROUND) / height)));
                assert!((0.15..0.20).contains(&(2.246 * SCALE / height)));
                assert!((3.1..3.4).contains(&head.distance(pelvis)));
                assert_ne!(w.feet[0].mirrored, w.feet[1].mirrored);
                for (i, side) in [1., -1.].into_iter().enumerate() {
                    let leg = &w.legs[i];
                    let ankle = w.feet[i].boot.transform_point3(HINGE);
                    assert!(ankle.distance(leg.model.w_axis.truncate()) < 1e-5);
                    let knee = leg.model.transform_point3(Vec3::Y * leg.deform.y);
                    let hip = knee + leg.model.transform_vector3(leg.limb.y_axis * leg.deform.z);
                    assert!(hip.distance(pelvis + v.across * (0.41 * side)) < 1e-4, "t={}", v.t);
                    assert!((knee - ankle.lerp(hip, 0.49)).dot(v.along) > 0.);
                    let arm = &w.arms[i];
                    let shoulder = w.coat.transform_point3(Vec3::new(-0.06, 2.11, 0.94 * side));
                    assert!(arm.upper.transform_point3(Vec3::X * camper::UPPER).distance(shoulder) < 1e-5);
                    assert!(arm.forearm.transform_point3(Vec3::X * camper::FOREARM).distance(arm.upper.w_axis.truncate()) < 1e-5);
                    assert!(arm.cuff.transform_point3(camper::WRIST).distance(arm.hand.w_axis.truncate()) < 0.06);
                }
            }
            assert!(poses > 480);
        }
    }

    // Bound both free-hand shapes including the nails. Testing the outer
    // corners at full size also covers the smaller hands used in the scene.
    fn fingertips() -> [Vec3; 4] {
        let file = gltf::Gltf::from_slice(include_bytes!("../../../camper.glb")).unwrap();
        let mut lo = Vec3::splat(f32::MAX);
        let mut hi = Vec3::splat(f32::MIN);
        for prim in file.meshes().flat_map(|m| m.primitives()) {
            if !matches!(prim.material().name(), Some("M_Skin" | "M_Nail")) { continue; }
            let read = prim.reader(|_| file.blob.as_deref());
            for (delta, ..) in read.read_morph_targets().skip(2) {
                for (p, d) in read.read_positions().unwrap().zip(delta.unwrap()) {
                    let point = Vec3::from(p) + Vec3::from(d);
                    lo = lo.min(point);
                    hi = hi.max(point);
                }
            }
        }
        assert!(lo.x < -1.);
        [lo, lo.with_y(hi.y), lo.with_z(hi.z), hi.with_x(lo.x)]
    }

    #[test]
    fn full_crossing_fits_phone_square_and_wide_orbits_then_releases_the_camera() {
        let tips = fingertips();
        for dir in [-1., 1.] {
            let mut v = visit(dir);
            for tick in 0..=180 {
                v.t = tick as f32 * 0.05;
                let Some(w) = v.walker() else {
                    if tick == 0 || tick == 180 {
                        assert_eq!(v.framing(0.4, DEFAULT_TARGET, DEFAULT_RADIUS, Vec2::Y), (DEFAULT_TARGET, DEFAULT_RADIUS));
                    }
                    continue;
                };
                let mut points = vec![w.head.transform_point3(Vec3::Y * 0.83), w.head.transform_point3(-Vec3::X * 0.72)];
                for (arm, side) in w.arms.iter().zip([1., -1.]) {
                    points.push(arm.palm());
                    points.extend(tips.map(|p| arm.hand.transform_point3(p.with_z(p.z * side) / camper::FREE_SCALE)));
                }
                points.extend(w.feet.iter().flat_map(|f| [vertex(f, HEEL), vertex(f, TIP)]));
                for aspect in [0.4, 375. / 840., 400. / 844., 1., 1.78] {
                    let proj = Mat4::perspective_rh_gl(camera_fov(aspect), aspect, crate::NEAR_FAR.x, crate::NEAR_FAR.y);
                    for yaw in (0..16).map(|i| TAU * i as f32 / 16.) {
                        for pitch in [0.4f32, 0.72, 1.03, 1.36] {
                            let eye = Vec3::new(yaw.sin() * pitch.sin(), pitch.cos(), yaw.cos() * pitch.sin());
                            let (at, r) = v.framing(aspect, DEFAULT_TARGET, DEFAULT_RADIUS, Vec2::new(yaw, pitch));
                            let vp = proj * Mat4::look_at_rh(at + r * eye, at, Vec3::Y);
                            for &point in &points {
                                let clip = vp.project_point3(point);
                                assert!(clip.x.abs() < 0.96 && clip.abs().max_element() < 1.,
                                    "t={} dir={dir} aspect={aspect} yaw={yaw} pitch={pitch} clip={clip}", v.t);
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn neighboring_stones_clear_the_boot_path() {
        let camp = assets::load(include_bytes!("../../../campfire.glb")).unwrap();
        for dir in [-1., 1.] {
            let mut v = visit(dir);
            for n in camp.nodes.iter().filter(|n| n.name.starts_with("Stone") && !matches!(n.name.as_str(), "Stone5" | "Stone8")) {
                let shape = &camp.meshes[n.mesh.unwrap()][0].pos;
                for tick in 240..=580 {
                    v.t = tick as f32 / 120.;
                    for foot in [0, 1] {
                        let f = v.foot(foot);
                        if n.t.distance(f.boot.w_axis.truncate()) > 1.7 { continue; }
                        let inverse = f.boot.inverse();
                        for p in shape {
                            let at = inverse.transform_point3(n.t + n.r * (Vec3::from(*p) * n.s));
                            let toe = f.bend.x * smooth(0.5, 0.78, at.z);
                            let local = BALL + Quat::from_rotation_x(toe) * (at - BALL);
                            // Inner tread envelope, excluding the rounded edge and raised toe.
                            let width = if local.z > 0.45 { 0.37 } else { 0.29 };
                            let down = local.y - 0.1 * smooth(0.7, 1.45, local.z);
                            let inside = (width - local.x.abs()).min(local.z + 0.69).min(1.32 - local.z).min(down);
                            assert!(inside <= 0., "{} inside boot {foot} at {} going {dir}", n.name, v.t);
                        }
                    }
                }
            }
        }
    }
}
