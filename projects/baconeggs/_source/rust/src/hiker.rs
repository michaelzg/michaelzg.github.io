//! Someone walks past in the dark, clips a stone out of the ring and never looks back. The fire sees it all, gives
//! you a look, then reaches out and puts the stone back.
//!
//! Everything here is a function of the time since the visit began, so it can be scrubbed. `lib.rs` asks where the
//! boots, the stone and the hand are, and acts on the cues (dust, thuds, prints) as they fall due.

use glam::{Mat3, Mat4, Quat, Vec2, Vec3, Vec4};

use crate::face::Mood;
use crate::{bez, ease_io, ease_out, ease_out_back, smooth, PI, TAU};

/// Height of the bare earth (GROUND in campfire.py).
pub const GROUND: f32 = -0.67;

/// From one foot to the other, and how long each step takes: an unhurried trudge.
const STRIDE: f32 = 3.3;
const PACE: f32 = 0.82;
const SPEED: f32 = STRIDE / PACE;
/// Share of a step each foot spends on the ground, either side of being straight under the hips.
const HOLD: f32 = 0.58 * PACE;
/// Where the near foot stands before the swing that catches the stone, along the path from there.
const LAST: f32 = -3.5;
/// How much further the feet land after the stumble, and how much later the first one does.
const LURCH: (f32, f32) = (0.35, 0.14);
/// The path runs a little toward the viewer.
const SLANT: f32 = 0.40;
/// The boot from ankle to toe, less a little for the angle it is at.
const TOE: f32 = 1.38;
/// Where the leg turns in the boot (ANKLE in visitors.py), the ball of the foot, and the ends of the sole.
const HINGE: Vec3 = Vec3::new(0.0, 0.60, -0.15);
const BALL: Vec3 = Vec3::new(0.0, 0.0, 0.62);
const HEEL: Vec3 = Vec3::new(0.0, 0.0, -0.74);
const TIP: Vec3 = Vec3::new(0.0, 0.09, 1.38);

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

/// Something that just happened, for the scene to react to.
pub enum Cue {
    /// A boot came down: where its sole is, which way it points, how hard it hit, and which foot (-1 mirrored).
    Step { at: Vec3, along: Vec3, weight: f32, side: f32 },
    /// A boot pushed off.
    Push { at: Vec3, along: Vec3 },
    /// Toe against stone.
    Kick { at: Vec3, along: Vec3 },
    /// The stone knocked on the ground.
    Knock { at: Vec3, weight: f32 },
}

#[derive(Clone, Copy)]
pub struct Foot {
    pub boot: Mat4,
    pub leg: Mat4,
    /// How far the toes and the ankle of the boot are bent.
    pub bend: Vec2,
    /// Heel and toe on the ground, for the shadow it throws from the fire.
    pub sole: Vec4,
    pub lift: f32,
    pub mirrored: bool,
}

/// The hand that mends things: where it is, how far the arm is out, how closed the fingers are.
pub struct Hand {
    pub at: Vec3,
    pub ext: f32,
    pub grip: f32,
}

pub enum Look {
    You,
    At(Vec3),
}

/// The stone that gets kicked: its place in the ring and its shape.
pub struct Stone {
    pub node: usize,
    pub home: Vec3,
    pub rot: Quat,
    pub shape: Vec<Vec3>,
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
    curl: Vec3,
    axis: Vec3,
    spin: f32,
}

/// Values at given times, eased from each to the next.
fn keys(k: &[(f32, f32)], u: f32) -> f32 {
    let i = k.iter().rposition(|&(t, _)| u >= t).unwrap_or(0).min(k.len() - 2);
    let ((a, x), (b, y)) = (k[i], k[i + 1]);
    x + (y - x) * smooth(a, b, u)
}

impl Visit {
    pub fn new(stone: Stone, dir: f32, again: u32) -> Visit {
        let along = Vec3::new(dir * SLANT.cos(), 0.0, SLANT.sin());
        let across = Vec3::new(-dir * SLANT.sin(), 0.0, SLANT.cos());
        let out = |a: f32, b: f32| stone.home + along * a + across * b;
        let (rest, curl) = (out(1.50, 0.88), out(1.40, -0.02));
        let axis = Vec3::Y.cross((rest - stone.home).normalize());
        Visit { t: 0.0, stone, dir, again, along, across, rest, curl, axis, spin: TAU * 1.5 + 0.55 }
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
        let start = self.stone.home - self.along * (TOE + 0.24) - self.across * (0.06 + 0.78 * foot as f32);
        Vec3::new(start.x, GROUND, start.z) + self.along * s
    }

    pub fn walking(&self) -> bool {
        self.t < KICK + 3.4
    }

    pub fn feet(&self) -> [Foot; 2] {
        [self.foot(0), self.foot(1)]
    }

    fn foot(&self, foot: usize) -> Foot {
        let t = self.t;
        let k = (-4..8).rev().find(|&k| Self::fall(foot, k).1 <= t).unwrap_or(-4);
        let (here, land, leave) = Self::fall(foot, k);
        let trips = foot == 0 && k == 0;
        // pitch is positive with the toe down
        let (s, pitch, toe, clear);
        if t < leave {
            let u = (t - land) / (leave - land);
            pitch = -0.32 * (1.0 - smooth(0.0, 0.15, u)) + 0.74 * smooth(0.48, 1.02, u).powf(1.2);
            toe = (pitch * 0.62).clamp(0.0, 0.45);
            s = here + BALL.z * (1.0 - pitch.max(0.0).cos());
            clear = 0.0;
        } else {
            let (next, lands, _) = Self::fall(foot, k + 1);
            let u = (t - leave) / (lands - leave);
            let from = here + BALL.z * (1.0 - 0.74f32.cos());
            let stride = |u: f32| from + (next - from) * (0.35 * u + 0.65 * u * u * (3.0 - 2.0 * u));
            if trips {
                // the toe catches: the foot all but stops, then has to be hurried down in front
                let hit = (KICK - leave) / (lands - leave);
                let free = hit + 0.15;
                s = if u < hit { from - from * (0.6 * u / hit + 0.4 * (u / hit).powi(2)) } else if u < free { 0.10 * ease_out((u - hit) / 0.15) } else { 0.10 + (next - 0.10) * ease_io(((u - free) / (1.0 - free)).min(1.0)) };
                pitch = keys(&[(0.0, 0.74), (0.14, 0.82), (hit, 0.24), (hit + 0.07, 0.52), (free + 0.08, 0.34), (0.86, -0.22), (1.0, -0.32)], u);
                clear = keys(&[(0.0, 0.0), (0.20, 0.15), (hit, 0.07), (free, 0.13), (0.80, 0.46), (1.0, 0.0)], u);
            } else {
                s = stride(u);
                pitch = keys(&[(0.0, 0.74), (0.16, 0.84), (0.46, 0.36), (0.74, -0.10), (1.0, -0.32)], u);
                clear = keys(&[(0.0, 0.0), (0.30, 0.17), (0.62, 0.15), (0.84, 0.17), (1.0, 0.0)], u);
            }
            toe = 0.45 * (1.0 - smooth(0.0, 0.22, u));
        }
        // set down on whichever end of the sole is lowest
        let turn = Quat::from_rotation_x(pitch);
        let tip = BALL + Vec3::Y * 0.12 + Quat::from_rotation_x(-toe) * (TIP - BALL - Vec3::Y * 0.12);
        let low = [HEEL, BALL, tip].into_iter().map(|p| (turn * p).y).fold(f32::MAX, f32::min);
        let at = self.point(foot, s) + Vec3::Y * (clear - low);
        let side = Vec3::Y.cross(self.along);
        let face = Quat::from_mat3(&Mat3::from_cols(side, Vec3::Y, self.along));
        let rot = face * turn;
        let boot = Mat4::from_rotation_translation(rot, at);

        // the leg, from ankle to a knee found between there and the hip
        let ankle = boot.transform_point3(HINGE);
        let swing = (t - KICK) * SPEED;
        let hip = self.point(0, swing) - self.across * (0.39 + if foot == 0 { -0.22 } else { 0.22 })
            + Vec3::Y * (6.45 + 0.08 * (TAU * (t - KICK) / PACE).cos())
            + self.along * (0.10 + 0.55 * (smooth(0.0, 0.25, self.beat()) - smooth(0.35, 1.1, self.beat())));
        let (shin, thigh) = (3.1f32, 3.2f32);
        let to = hip - ankle;
        let far = to.length().clamp(1.0, shin + thigh - 0.02);
        let u = to.normalize();
        let fore = (self.along - u * self.along.dot(u)).normalize();
        let c = ((shin * shin + far * far - thigh * thigh) / (2.0 * shin * far)).clamp(-1.0, 1.0);
        let up = u * c + fore * (1.0 - c * c).sqrt();
        let ahead = (self.along - up * self.along.dot(up)).normalize();
        let leg = Mat4::from_rotation_translation(Quat::from_mat3(&Mat3::from_cols(up.cross(ahead), up, ahead)), ankle);
        // the shaft of the boot gives a little toward the shin
        let l = rot.inverse() * up;
        let shaft = (l.z.atan2(l.y) * 0.62).clamp(-0.34, 0.34);

        let (a, b) = (boot.transform_point3(HEEL), boot.transform_point3(TIP));
        // the model is a left boot; walking right, the foot nearer the fire is the right one
        let mirrored = (foot == 0) == (self.dir > 0.0);
        Foot { boot, leg, bend: Vec2::new(toe, shaft), sole: Vec4::new(a.x, a.z, b.x, b.z), lift: clear, mirrored }
    }

    // ---------------------------------------------------------------- the stone

    /// How high its middle sits with this turn on it, lying on the ground.
    fn lie(&self, rot: Quat) -> f32 {
        GROUND - 0.02 - self.stone.shape.iter().map(|&p| (rot * p).y).fold(f32::MAX, f32::min)
    }

    fn settled(&self) -> (Vec3, Quat) {
        let rot = Quat::from_axis_angle(self.axis, self.spin) * self.stone.rot;
        (Vec3::new(self.rest.x, self.lie(rot), self.rest.z), rot)
    }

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
        let (rest, rest_rot) = self.settled();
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
            p.y = self.stone.home.y + (self.lie(rot) - self.stone.home.y) * smooth(0.0, 0.10, b) + hop;
            return (p, rot);
        }
        let (put, put_rot) = self.askew();
        if b < LIFT {
            (rest, rest_rot)
        } else if b < DOWN {
            let v = ease_io(((b - CARRY) / (LOWER - CARRY)).clamp(0.0, 1.0));
            (self.palm(b) - self.hold(), rest_rot.slerp(put_rot, v))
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
        let (from, to) = (self.settled().0 + self.hold(), self.askew().0 + self.hold());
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
        let hover = self.settled().0 + self.hold() + Vec3::Y * 0.24;
        let to = self.askew().0 + self.hold();
        let top = self.stone.home + Vec3::new(-self.dir * 0.10, 0.36, 0.02);
        let above = top + Vec3::Y * 0.26;
        let (at, ext, grip) = if b < GRIP {
            let u = (b - REACH) / (GRIP - REACH);
            (side.lerp(hover, ease_io(u)) + Vec3::Y * 0.30 * (PI * u).sin(), smooth(0.0, 0.35, u), 0.0)
        } else if b < LIFT {
            let u = (b - GRIP) / (LIFT - GRIP);
            (hover.lerp(self.settled().0 + self.hold(), ease_io((u * 1.6).min(1.0))), 1.0, smooth(0.35, 0.9, u))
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
        Some(Hand { at, ext, grip })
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
            _ => (if self.again % 2 == 0 { Mood::Smug } else { Mood::Happy }, Look::You),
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
                    out.push(Cue::Push { at: at + self.along * 0.9, along: self.along });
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
