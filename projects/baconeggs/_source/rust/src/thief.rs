//! A raccoon comes for the bacon. A pause at the edge of the clearing, a hand over the rim, and then a tug of war it loses when the
//! fire sends a flame down the rasher to its fingers. The fire lays the rasher back and pats it flat.
//!
//! Like `hiker.rs`, everything is a function of the time since it began. A tap that jogs the pan before it has the
//! bacon sends it running: the clock jumps to its flight and the two poses are mixed.

use glam::{Mat3, Mat4, Quat, Vec2, Vec3, Vec4};

use crate::face::Mood;
use crate::guest::{keys, Cue, Hand, Look, Slice, GROUND};
use crate::{bez, ease_io, ease_out, smooth, PI};

/// Model units to world units, for the animal and for its hands.
pub const SIZE: f32 = 1.16;
const PAW: f32 = 1.04;
/// Where a rasher sits between finger and thumb, in the hand's own space.
const GRASP: Vec3 = Vec3::new(0.035, -0.105, 0.285);
/// How far from its ends a rasher is held.
const INSET: f32 = 0.07;

/// The path in from the trees, with a pause to see if the fire is watching.
const TREES: Vec3 = Vec3::new(-8.80, GROUND, -4.65);
const PAUSE: Vec3 = Vec3::new(-3.70, GROUND, -2.55);
const STAND: Vec3 = Vec3::new(-2.62, GROUND, -0.50);

// Seconds from the start.
const SHUT: f32 = 1.50;
const PEEK: f32 = 3.00;
const CREEP: f32 = 3.70;
const UP: f32 = 5.10;
const REACH: f32 = 5.35;
const GRAB: f32 = 7.05;
const LIFT: f32 = 7.40;
const OUT: f32 = 8.50;
const CAUGHT: f32 = 8.95;
const SNATCH: f32 = 10.05;
const PULL: f32 = 10.38;
const FLARE: f32 = 13.00;
const YELP: f32 = 13.42;
const BOLT: f32 = 15.05;
const GONE: f32 = 16.75;
const CARRY: f32 = 15.00;
const LOWER: f32 = 16.20;
const DOWN: f32 = 16.52;
const PATS: [f32; 2] = [16.98, 17.28];
const BACK: f32 = 17.50;
const HOME: f32 = 18.15;
const SEEN: f32 = 19.10;
const END: f32 = 20.60;

/// Where the two of them hold the rasher as they pull: the raccoon, and the fire.
const THEIRS: Vec3 = Vec3::new(-1.86, 1.24, 0.24);
const HIS: Vec3 = Vec3::new(-0.98, 1.38, 0.47);
/// Where he holds it up once he has it back.
const WON: Vec3 = Vec3::new(-1.30, 1.88, 0.52);

pub struct Raid {
    pub t: f32,
    pub again: u32,
    /// The rasher's node, and the two places on it where it's held, as it lies in the pan.
    pub node: usize,
    ends: [Vec3; 2],
    scared: Option<Box<Startle>>,
}

/// Keep the interrupted approach for the camera, the footfalls and the turn.
struct Startle {
    time: f32,
    pose: Figure,
}

/// Something long bent along a curve: where it starts, what it bends toward, where it ends.
pub type Bend = Mat3;

/// The whole animal at one moment.
#[derive(Clone, Copy)]
pub struct Figure {
    pub body: Mat4,
    pub feet: Mat4,
    pub head: Mat4,
    /// Its left and right.
    pub ears: [Mat4; 2],
    pub arms: [Bend; 2],
    pub hands: [(Mat4, f32); 2],
    pub tail: Bend,
    /// What the limbs keep square to.
    pub square: Vec3,
    /// How far its fur stands on end.
    pub puff: f32,
    /// See `uEye` and `uMien` in `fur_fs`.
    pub eyes: Vec4,
    pub mien: Vec4,
    /// How far out of the light it is.
    pub dim: f32,
}

fn mix4(a: &Mat4, b: &Mat4, k: f32) -> Mat4 {
    let ((s, r, t), (s1, r1, t1)) = (a.to_scale_rotation_translation(), b.to_scale_rotation_translation());
    Mat4::from_scale_rotation_translation(s.lerp(s1, k), r.slerp(r1, k), t.lerp(t1, k))
}

impl Figure {
    fn mix(&self, to: &Figure, k: f32) -> Figure {
        let m = |a: &Mat4, b: &Mat4| mix4(a, b, k);
        let bend = |a: &Bend, b: &Bend| *a * (1.0 - k) + *b * k;
        Figure {
            body: m(&self.body, &to.body),
            feet: m(&self.feet, &to.feet),
            head: m(&self.head, &to.head),
            ears: [0, 1].map(|i| m(&self.ears[i], &to.ears[i])),
            arms: [0, 1].map(|i| bend(&self.arms[i], &to.arms[i])),
            hands: [0, 1].map(|i| (m(&self.hands[i].0, &to.hands[i].0), self.hands[i].1 + (to.hands[i].1 - self.hands[i].1) * k)),
            tail: bend(&self.tail, &to.tail),
            square: self.square.lerp(to.square, k).normalize_or(to.square),
            puff: self.puff + (to.puff - self.puff) * k,
            eyes: self.eyes.lerp(to.eyes, k),
            mien: self.mien.lerp(to.mien, k),
            dim: self.dim + (to.dim - self.dim) * k,
        }
    }
}

/// A turn that points z along `way` and keeps y as near `up` as it can.
fn facing(way: Vec3, up: Vec3) -> Quat {
    let z = way.normalize_or(Vec3::Z);
    let x = up.cross(z).normalize_or(Vec3::X);
    Quat::from_mat3(&Mat3::from_cols(x, z.cross(x), z))
}

impl Raid {
    /// `rest` is how the rasher lies in the pan, in the world.
    pub fn new(node: usize, rest: &Mat4, half: f32, again: u32) -> Raid {
        let end = |s: f32| rest.transform_point3(Vec3::new(s * (half - INSET), 0.0, 0.0));
        Raid { t: 0.0, again, node, ends: [end(-1.0), end(1.0)], scared: None }
    }

    pub fn over(&self) -> bool {
        self.t > END
    }

    /// Return true only on the tap that sends the raccoon running.
    pub fn startle(&mut self) -> bool {
        if self.scared.is_none() && (0.8..GRAB).contains(&self.t) {
            self.scared = Some(Box::new(Startle { time: self.t, pose: self.figure() }));
            self.t = BOLT;
            return true;
        }
        false
    }

    // ---------------------------------------------------------------- the rasher

    /// Who is winning: 1 the raccoon, -1 the fire.
    fn pull(&self) -> f32 {
        keys(&[(PULL, 0.0), (10.72, 1.0), (11.15, 0.85), (11.48, -1.0), (11.95, -0.8), (12.25, 0.9), (12.62, 0.6), (FLARE, -0.35), (YELP, 0.35)], self.t)
    }

    /// The two held places on the rasher: the raccoon's end, then the fire's.
    fn grips(&self) -> [Vec3; 2] {
        let t = self.t;
        let [a0, b0] = self.ends;
        let long = a0.distance(b0);
        let shiver = |f: f32| (t * f).sin();
        if t < LIFT {
            // stuck to the pan: it stretches before it gives
            let k = smooth(GRAB + 0.05, LIFT, t);
            [a0 + Vec3::new(-0.05, 0.10 + 0.006 * shiver(70.0), 0.0) * k, b0]
        } else if t < SNATCH + 0.24 {
            let u = ease_io(((t - LIFT) / (OUT - LIFT)).min(1.0));
            let a = bez(a0 + Vec3::new(-0.05, 0.10, 0.0), Vec3::new(-1.14, 1.56, 0.32), THEIRS, u);
            let guide = bez(b0, Vec3::new(-0.62, 0.98, 0.10), Vec3::new(-0.98, 1.20, 0.40), u);
            // caught in the act, it holds perfectly still. Nearly
            let nerve = smooth(CAUGHT, CAUGHT + 0.1, t) * 0.006;
            let a = a + Vec3::new(shiver(83.0), shiver(97.0), 0.0) * nerve;
            let hang = a + (guide - a).normalize() * long;
            [a, hang.lerp(HIS, smooth(SNATCH + 0.02, SNATCH + 0.24, t))]
        } else if t < YELP {
            let way = (HIS - THEIRS).normalize();
            let p = self.pull();
            let taut = smooth(SNATCH + 0.24, PULL + 0.2, t);
            // longest as it changes hands
            let len = THEIRS.distance(HIS) * (1.0 - taut) + taut * long * (1.10 + 0.17 * (1.0 - p.abs()) + 0.012 * shiver(61.0));
            let mid = (THEIRS + HIS) * 0.5 - way * 0.21 * p + Vec3::new(0.0, 0.010 * shiver(53.0), 0.008 * shiver(47.0)) * taut;
            [mid - way * len * 0.5, mid + way * len * 0.5]
        } else {
            // it flies back, swings from his hand, and is carried home end first
            let v = t - YELP;
            let kick = Vec3::new(0.20, 0.07, 0.10) * (v * 5.2).sin().max(0.0) * (-2.6 * v).exp() * 2.0;
            let shake = Vec3::X * 0.035 * ((v - 0.9) * 26.0).sin() * smooth(0.85, 0.95, v) * (1.0 - smooth(1.15, 1.3, v));
            let from = HIS.lerp(WON, ease_out(((v - 0.10) / 0.55).clamp(0.0, 1.0))) + kick + shake;
            let above = b0 + Vec3::new(-0.02, 0.34, 0.03);
            let b = if t < CARRY {
                from
            } else if t < LOWER {
                bez(from, Vec3::new(-0.62, 2.15, 0.62), above, ease_io((t - CARRY) / (LOWER - CARRY)))
            } else {
                above.lerp(b0, ease_io(((t - LOWER) / (DOWN - LOWER)).min(1.0)))
            };
            let swing = 1.32 - 1.45 * (6.4 * v).cos() * (-2.4 * v).exp();
            let hang = Vec3::new(-swing.cos(), -swing.sin(), 0.10);
            let trail = Vec3::new(-0.93, -0.36, 0.06);
            let lie = (a0 - b0).normalize();
            let way = hang.lerp(trail, smooth(CARRY - 0.1, CARRY + 0.45, t)).lerp(lie, smooth(CARRY + 0.6, DOWN, t)).normalize();
            let len = long * (1.0 + 0.17 * (v * 31.0).cos() * (-9.0 * v).exp());
            [b + way * len, b]
        }
    }

    /// The rasher, once somebody has hold of it and until it's back in the pan.
    pub fn rasher(&self) -> Option<Slice> {
        let t = self.t;
        if self.scared.is_some() || !(GRAB..DOWN).contains(&t) {
            return None;
        }
        let [a, b] = self.grips();
        let long = self.ends[0].distance(self.ends[1]);
        let x = (b - a).normalize();
        let stretch = a.distance(b) / long;
        // in the air its face is turned to the lens
        let shown = smooth(LIFT + 0.1, OUT, t) * (1.0 - smooth(CARRY + 0.55, DOWN - 0.05, t));
        let up = Vec3::Y.lerp(Vec3::new(0.12, 0.26, 0.96), shown);
        let y = (up - x * up.dot(x)).normalize();
        let rot = Quat::from_mat3(&Mat3::from_cols(x, y, x.cross(y)));
        let thin = stretch.powf(-0.6);
        let taut = smooth(SNATCH, PULL, t) * (1.0 - smooth(YELP, YELP + 0.1, t));
        let sag = keys(&[(LIFT, 0.0), (OUT, 0.10), (SNATCH, 0.10), (PULL, 0.0), (YELP, 0.0), (YELP + 0.2, 0.05), (CARRY, 0.04), (LOWER, 0.07), (DOWN, 0.0)], t);
        let droop = keys(&[(YELP, 0.0), (YELP + 0.25, -0.14), (YELP + 0.6, 0.16), (YELP + 1.0, 0.05), (CARRY, 0.05), (LOWER, 0.12), (DOWN, 0.0)], t);
        let twang = 0.020 * taut * (t * 74.0).sin();
        Some(Slice { at: (a + b) * 0.5, rot, size: Vec3::new(stretch, thin, thin), sag: Vec2::new(sag + twang, droop) })
    }

    // ---------------------------------------------------------------- the fire's part

    pub fn hand(&self, side: Vec3) -> Option<Hand> {
        let t = self.t;
        if self.scared.is_some() || !(SNATCH..HOME).contains(&t) {
            return None;
        }
        let [a, b] = self.grips();
        let along = (b - a).normalize();
        let hold = b + (along * 0.10 + Vec3::Y * 0.02).lerp(Vec3::new(0.05, 0.13, 0.05), smooth(CARRY, LOWER, t));
        let flat = (self.ends[0] + self.ends[1]) * 0.5 + Vec3::new(0.05, 0.15, 0.05);
        // out in front of the skillet's handle, then over the rim
        let mut via = Vec3::new(-1.34, 0.74, 0.94).lerp(Vec3::new(-1.00 + 0.05 * (t * 3.4).sin(), 0.90, 1.02), smooth(YELP, YELP + 0.4, t)).lerp(Vec3::new(-1.22, 1.42, 0.86), smooth(CARRY - 0.1, CARRY + 0.6, t));
        let (at, ext, grip) = if t < SNATCH + 0.24 {
            // like a whip
            let u = (t - SNATCH) / 0.24;
            via = side.lerp(via, smooth(0.0, 0.7, u));
            (side.lerp(hold, u * u * (2.0 - u)) + Vec3::Z * 0.25 * (PI * u).sin(), smooth(0.0, 0.5, u), 0.0)
        } else if t < DOWN {
            (hold, 1.0, smooth(SNATCH + 0.22, SNATCH + 0.30, t))
        } else if t < BACK {
            let pat = PATS.iter().map(|&p| { let d = t - p; if d < 0.0 { smooth(-0.13, 0.0, d) } else { 1.0 - smooth(0.05, 0.18, d) } }).fold(0.0f32, f32::max);
            let u = smooth(DOWN, DOWN + 0.26, t);
            (hold.lerp(flat + Vec3::Y * 0.24, u) - Vec3::Y * 0.22 * pat, 1.0, 1.0 - smooth(DOWN, DOWN + 0.12, t))
        } else {
            let u = (t - BACK) / (HOME - BACK);
            via = via.lerp(side + Vec3::new(-0.3, 0.2, 0.2), smooth(0.3, 1.0, u));
            (bez(flat + Vec3::Y * 0.24, Vec3::new(-1.65, 1.35, 1.05), side, ease_io(u)), 1.0 - smooth(0.55, 1.0, u), 0.0)
        };
        Some(Hand { at, ext, grip, via: Some(via) })
    }

    pub fn mind(&self) -> (Mood, Look) {
        let t = self.t;
        let sore = self.again >= 2;
        let them = || Look::At(self.figure().head.w_axis.truncate());
        if self.scared.is_some() {
            return match t {
                _ if t < BOLT + 0.9 => (Mood::Surprised, them()),
                _ if t < GONE + 0.7 => (Mood::Cross, them()),
                _ => (Mood::Smug, Look::You),
            };
        }
        let meat = || Look::At(self.rasher().map_or(self.ends[0], |s| s.at));
        match t {
            _ if t < SHUT - 0.35 => (Mood::Content, Look::You),
            _ if t < 2.50 => (if sore { Mood::Cross } else { Mood::Alert }, Look::At(PAUSE + Vec3::Y * 0.9)),
            _ if t < PEEK + 0.25 => (Mood::Deadpan, Look::You),
            _ if t < GRAB + 0.35 => (Mood::Content, Look::You),
            _ if t < OUT - 0.35 => (Mood::Confused, Look::At(Vec3::new(-0.45, 1.1, 0.5))),
            _ if t < CAUGHT => (Mood::Alert, meat()),
            _ if t < CAUGHT + 0.60 => (Mood::Surprised, them()),
            _ if t < SNATCH + 0.30 => (Mood::Cross, them()),
            _ if t < 11.35 => (Mood::Effort, meat()),
            _ if t < 12.10 => (Mood::Cross, them()),
            _ if t < YELP + 0.25 => (Mood::Effort, meat()),
            _ if t < CARRY => (Mood::Cross, them()),
            _ if t < BACK => (Mood::Content, meat()),
            _ if t < SEEN => (if self.again.is_multiple_of(2) { Mood::Smug } else { Mood::Happy }, Look::You),
            _ if t < SEEN + 0.75 => (Mood::Deadpan, Look::At(PAUSE + Vec3::Y * 0.9)),
            _ => (Mood::Deadpan, Look::You),
        }
    }

    pub fn turn(&self) -> f32 {
        if self.scared.is_some() {
            return keys(&[(BOLT, -1.0), (GONE, -0.9), (GONE + 0.8, 0.0)], self.t);
        }
        keys(&[(1.1, 0.0), (1.5, -0.8), (2.4, -0.8), (2.8, 0.0), (OUT - 0.4, 0.0), (CAUGHT, -0.9), (CARRY, -1.0), (LOWER, -0.35), (BACK, -0.2),
               (HOME, 0.0), (SEEN, 0.0), (SEEN + 0.3, -0.5), (SEEN + 0.7, -0.5), (SEEN + 1.0, 0.0)], self.t)
    }

    pub fn wide(&self) -> f32 {
        let elapsed = self.scared.as_ref().map_or(self.t, |s| s.time + (self.t - BOLT));
        smooth(0.0, 2.2, elapsed) * (1.0 - smooth(HOME, END - 0.1, self.t))
    }

    pub fn framing(&self, aspect: f32, target: Vec3, radius: f32, view: Vec2) -> (Vec3, f32) {
        // Give the tail room at the first pause, then close in with the
        // approaching animal. A tap during the approach preserves the shot.
        let t = self.scared.as_ref().map_or(self.t, |s| s.time);
        let near = smooth(CREEP, UP, t);
        let at = PAUSE.lerp(STAND, near);
        let points = [
            at + Vec3::new(-1.32 - 0.88 * near, 1., -1.63 + 0.88 * near),
            at + Vec3::new(-0.50, 0., -0.35),
            at + Vec3::new(0.60, 0., 0.60),
            at + Vec3::new(0.44, 1.98 + 1.04 * near, 0.22),
        ];
        let fit = crate::frame_radius(view, aspect, target, points);
        let k = smooth(0., 0.75, self.wide());
        (target, radius + k * (fit - radius).max(0.))
    }

    /// How low the flames are burning on that side. He lets them drop, not minding the shop.
    pub fn hush(&self) -> f32 {
        let hush = |t| keys(&[(REACH - 0.6, 0.0), (REACH + 0.4, 1.0), (FLARE + 0.15, 1.0), (YELP, 0.0)], t);
        match &self.scared {
            Some(s) => hush(s.time) * (1.0 - smooth(BOLT, BOLT + 0.4, self.t)),
            None => hush(self.t),
        }
    }

    /// The breath he sends down the rasher.
    pub fn blast(&self) -> f32 {
        if self.scared.is_some() { 0.0 } else { smooth(FLARE, YELP - 0.08, self.t) * (1.0 - smooth(YELP + 0.05, YELP + 0.9, self.t)) }
    }

    // ---------------------------------------------------------------- the raccoon

    /// The feet and their dust follow the same path, even on an early retreat.
    fn path(&self, t: f32) -> Vec3 {
        let approach = |t| {
            let stop = TREES.lerp(PAUSE, smooth(0.0, SHUT, t));
            stop.lerp(STAND, smooth(CREEP, UP - 0.25, t))
        };
        if t < BOLT {
            approach(t)
        } else {
            let from = self.scared.as_ref().map_or(STAND, |s| approach(s.time));
            let run = ((t - BOLT - 0.10) / (GONE - BOLT - 0.10)).clamp(0.0, 1.0);
            from.lerp(TREES, run.powf(1.5))
        }
    }

    pub fn figure(&self) -> Figure {
        let now = self.pose();
        // Finish blending before the turn reaches half a revolution and slerp changes direction.
        match &self.scared {
            Some(s) if self.t < BOLT + 0.20 => s.pose.mix(&now, smooth(BOLT, BOLT + 0.20, self.t)),
            _ => now,
        }
    }

    fn pose(&self) -> Figure {
        let t = self.t;
        let deg = |d: f32| d.to_radians();
        let fled = self.scared.is_some();
        let p = self.pull() * smooth(PULL, PULL + 0.1, t) * (1.0 - smooth(YELP, YELP + 0.05, t));
        let strain = smooth(SNATCH + 0.2, PULL + 0.1, t) * (1.0 - smooth(YELP - 0.02, YELP, t));
        let since = t - YELP;
        let yelp = if since >= 0.0 && !fled { (-3.0 * since).exp() } else { 0.0 };

        // ---- where it stands and how
        let path = self.path(t);
        let steps = (t * 18.0).sin() * (1.0 - smooth(SHUT - 0.35, SHUT, t))
            + ((t - CREEP) * 13.0).sin() * smooth(CREEP, CREEP + 0.2, t) * (1.0 - smooth(UP - 0.45, UP - 0.25, t))
            + ((t - BOLT) * 24.0).sin() * smooth(BOLT + 0.1, BOLT + 0.2, t) * (1.0 - smooth(GONE - 0.1, GONE, t));
        // Rise on the approach so the skillet handle stays below the eyes.
        let rise = keys(&[(CREEP, 0.10), (UP, 1.0), (BOLT, if fled { 0.15 } else { 1.0 }), (BOLT + 0.30, 0.15), (GONE, 0.10)], t);
        let hop = 0.42 * (PI * (since / 0.34).clamp(0.0, 1.0)).sin() * if fled { 0.0 } else { 1.0 };
        let reachy = smooth(REACH, REACH + 0.6, t) * (1.0 - smooth(LIFT, OUT, t));
        let recoil = if fled { 0.0 } else { 0.12 * smooth(0.0, 0.3, since) };
        let at = path + Vec3::Y * hop
            + Vec3::X * (-0.10 * p + 0.09 * reachy - recoil);
        let away = smooth(BOLT, BOLT + 0.32, t);
        let yaw = deg(keys(&[(0.0, 64.0), (SHUT, 38.0), (CREEP, 38.0), (CREEP + 0.5, 34.0), (UP, 68.0), (CAUGHT, 68.0), (CAUGHT + 0.1, 60.0), (SNATCH, 60.0), (PULL, 72.0), (YELP, 72.0), (YELP + 0.3, 52.0)], t)) + deg(180.0) * away;
        let breath = 0.012 * (t * 5.0).sin();
        let lean = 0.10 + 0.14 * reachy + 0.42 * (1.0 - rise) + strain * (-0.16 - 0.20 * p) - 0.30 * yelp + breath + 0.10 * smooth(OUT - 0.3, OUT, t) * (1.0 - smooth(SNATCH, PULL, t));
        let roll = 0.06 * steps + 0.05 * strain * (t * 9.0).sin();
        let turn = Quat::from_rotation_y(yaw);
        let tilt = turn * Quat::from_rotation_z(roll) * Quat::from_rotation_x(lean);
        // Only the yelp takes both hind paws off the ground. The original
        // toe pads in RacBodyFeet stand 0.022 above the model origin.
        let feet = Mat4::from_scale_rotation_translation(Vec3::splat(SIZE), turn, at - Vec3::Y * (0.022 * SIZE));
        // Crouch and rise through the haunches. Roll about their forward
        // or rear edge, keeping them over the paws even in the tug of war.
        let height = 1. - 0.42 * (1. - rise) + 0.02 * steps.abs() + 0.03 * reachy;
        let scale = Vec3::new(1., height, 1.) * SIZE;
        let pivot = Vec3::Y * 0.40 * SIZE;
        let shift = (pivot - tilt * pivot).with_y(lean.sin() * if lean > 0. { 0.36 } else { -0.18 } * SIZE);
        let body = Mat4::from_scale_rotation_translation(scale, tilt, at + shift);
        let on = |x: f32, y: f32, z: f32| body.transform_point3(Vec3::new(x, y, z));

        // ---- its head: held by a neck that keeps it steadier than the rest of it
        let glance = 1.0 - smooth(0.0, 0.10, (t - 5.98).abs() - 0.22);        // a look to see if he's seen
        let hy = keys(&[(0.0, 32.0), (CREEP, 32.0), (4.70, 50.0), (LIFT, 50.0), (OUT, 44.0), (CAUGHT, 46.0), (CAUGHT + 0.10, 36.0), (SNATCH, 36.0), (PULL, 46.0),
                        (FLARE, 44.0), (FLARE + 0.2, 52.0), (YELP, 52.0), (YELP + 0.12, 34.0), (YELP + 0.7, 42.0), (BOLT, 46.0)], t);
        let hy = deg(hy - 14.0 * glance) + deg(180.0) * smooth(BOLT + 0.04, BOLT + 0.46, t) + 0.05 * strain * (t * 13.0).sin();
        let hp = deg(keys(&[(0.0, 10.0), (CREEP, 10.0), (UP, 16.0), (REACH + 0.6, 13.0), (LIFT, 13.0), (OUT, 6.0), (CAUGHT, 10.0), (CAUGHT + 0.10, 0.0), (SNATCH, 0.0), (PULL, 10.0),
                            (FLARE, 10.0), (YELP, 2.0), (YELP + 0.12, -20.0), (YELP + 0.6, 6.0), (BOLT, 6.0), (GONE, 10.0)], t)) - 0.10 * strain * p - 0.10 * glance;
        let hr = deg(keys(&[(0.0, 0.0), (PEEK, 0.0), (PEEK + 0.3, 10.0), (CREEP, 0.0), (OUT, 0.0), (PULL, -8.0), (11.3, 9.0), (12.0, -9.0), (FLARE, 4.0), (YELP + 0.3, 0.0), (YELP + 0.7, -9.0), (BOLT, 0.0)], t));
        let face = Quat::from_rotation_y(hy) * Quat::from_rotation_x(hp) * Quat::from_rotation_z(hr);
        let neck = on(0.0, 1.66, 0.17);
        let crane = if fled { 0.0 } else { smooth(REACH - 0.15, REACH + 0.35, t) * (1.0 - smooth(SNATCH, PULL, t)) + 0.45 * strain + smooth(0.35, 0.7, since) * (1.0 - smooth(BOLT - 0.05, BOLT + 0.2, t)) };
        let head = Mat4::from_scale_rotation_translation(Vec3::splat(SIZE), face, neck + face * Vec3::new(0.0, 0.17, 0.10) * SIZE + Vec3::new(-0.10, 0.21, -0.12) * crane);

        let back = keys(&[(0.0, 0.0), (REACH, 0.0), (OUT, 0.1), (CAUGHT, 0.0), (CAUGHT + 0.08, -0.25), (SNATCH, -0.2), (PULL, 0.8), (FLARE, 0.7), (YELP, 1.0), (BOLT, 0.7), (GONE, 0.3)], t)
            + 0.12 * (t * 23.0).sin() * (1.0 - smooth(0.0, 0.12, (t - 4.75).abs() - 0.06));
        let ears = [1.0f32, -1.0].map(|s| {
            let r = Quat::from_rotation_y(s * (0.31 + 0.5 * back)) * Quat::from_rotation_z(-s * (0.38 + 0.38 * back)) * Quat::from_rotation_x(-0.14 - 0.75 * back);
            head * Mat4::from_rotation_translation(r, Vec3::new(s * 0.232, 0.225, -0.075))
        });

        // ---- eyes
        let mut lids = Vec2::splat(keys(&[(0.22, 0.0), (0.36, 1.0), (SHUT, 1.0), (SHUT + 0.07, 0.0), (PEEK, 0.0)], t));
        if t >= PEEK {
            // one, then the other
            lids = Vec2::new(smooth(PEEK, PEEK + 0.12, t), smooth(PEEK + 0.34, PEEK + 0.44, t));
        }
        let squint = keys(&[(REACH, 1.0), (REACH + 0.4, 0.78), (GRAB, 0.78), (CAUGHT, 0.9), (CAUGHT + 0.05, 1.0), (SNATCH, 1.0), (PULL, 0.62), (FLARE, 0.55), (FLARE + 0.15, 1.0), (YELP + 0.30, 1.0),
                            (YELP + 0.42, 0.30), (BOLT - 0.2, 0.55), (BOLT, 1.0)], t);
        for b in [0.92, 4.25, CAUGHT + 0.66] {
            lids *= 1.0 - (PI * ((t - b) / 0.15).clamp(0.0, 1.0)).sin();
        }
        lids *= squint;
        let wide = keys(&[(CAUGHT, 0.0), (CAUGHT + 0.06, 1.0), (SNATCH + 0.1, 0.9), (PULL, 0.15), (FLARE + 0.05, 0.15), (FLARE + 0.18, 1.0), (YELP + 0.35, 1.0), (YELP + 0.6, 0.2), (BOLT, 0.3), (GONE, 0.0)], t);
        let cross = keys(&[(PULL - 0.1, 0.0), (PULL + 0.1, 0.9), (FLARE, 0.8), (FLARE + 0.12, -0.5), (YELP + 0.5, -0.9), (BOLT, -0.8), (GONE, 0.0)], t);
        let mouth = keys(&[(FLARE + 0.1, 0.0), (YELP, 0.35), (YELP + 0.06, 1.0), (YELP + 0.45, 0.8), (YELP + 0.62, 0.25), (BOLT - 0.15, 0.25), (BOLT, 0.0)], t);
        let mouth = mouth.max(0.55 * (PI * ((t - 4.92) / 0.40).clamp(0.0, 1.0)).sin()).max(0.22 * strain * (0.5 + 0.5 * (t * 7.0).sin()));

        // it blows on its fingers, three short puffs
        let puffing = if fled { 0.0 } else { smooth(0.95, 1.0, since) * (1.0 - smooth(1.45, 1.5, since)) };
        let mouth = mouth + 0.22 * puffing * (since * 19.0).sin().max(0.0);

        // ---- hands. Its right does the stealing; the left keeps to its chest until it's needed
        let fire = Vec3::new(0.0, 0.25, 0.9);
        let [a, b] = self.grips();
        let along = (b - a).normalize();
        let (left, ahead) = (body.transform_vector3(Vec3::X).normalize(), body.transform_vector3(Vec3::Z).normalize());
        let tuck = |s: f32| on(s * 0.13, 1.04 + 0.01 * (t * 5.0).sin(), 0.50);
        let tucked = facing(ahead * 0.45 - Vec3::Y * 0.9, ahead);
        let grasp = |at: Vec3, r: Quat| at - r * (GRASP * PAW);
        let [a0, _] = self.ends;
        // reaching: up over the rim in little stages, each with a pause to listen
        let shy = Vec3::new(-1.42, 1.14, 0.42);
        let creep = shy.lerp(a0 + Vec3::new(-0.08, 0.27, 0.04), 0.45 * smooth(6.12, 6.32, t) + 0.55 * smooth(6.50, 6.70, t));
        let reach_to = creep.lerp(a0, smooth(GRAB - 0.16, GRAB, t));
        let poise = facing(Vec3::new(0.80, -0.62, 0.02), Vec3::new(0.30, 0.85, 0.20));
        let haul = facing(Vec3::new(0.86, 0.02, -0.02), Vec3::new(-0.15, 0.80, 0.55));
        let mut hands = [(tuck(1.0), tucked, 0.40), (tuck(-1.0), tucked, 0.40)];
        let go = ease_io(((t - REACH) / 0.55).clamp(0.0, 1.0));
        if (REACH..YELP).contains(&t) && !fled {
            let r = tucked.slerp(poise, go).slerp(haul, smooth(LIFT, OUT, t)).slerp(facing(along + Vec3::Y * 0.12, Vec3::new(0.0, 0.80, 0.60)), strain);
            let held = if t < GRAB { reach_to } else { a };
            let wiggle = 0.16 * (t * 21.0).sin() * smooth(6.66, 6.72, t) * (1.0 - smooth(GRAB - 0.14, GRAB - 0.10, t));
            let arc = Vec3::new(0.0, -0.04, 0.20) * (PI * go).sin();
            hands[1] = (tuck(-1.0).lerp(grasp(held, r), go) + arc, r, keys(&[(REACH, 0.40), (REACH + 0.4, 0.10), (GRAB - 0.05, 0.12), (GRAB + 0.06, 0.66)], t) + wiggle);
            let join = smooth(SNATCH + 0.18, PULL, t);
            let r = tucked.slerp(facing(along + Vec3::Y * 0.10 + Vec3::Z * 0.25, Vec3::new(0.0, 0.80, 0.60)), join);
            hands[0] = (tuck(1.0).lerp(grasp(a + along * 0.15 + Vec3::new(0.0, 0.0, -0.03), r), join), r, 0.40 + 0.26 * smooth(PULL - 0.1, PULL, t));
        } else if since >= 0.0 && !fled {
            // flung wide; then it shakes its fingers and blows on them
            let nose = head.transform_point3(Vec3::new(-0.04, -0.13, 0.66));
            let fling = on(-0.62, 1.75, 0.75);
            let k = smooth(0.35, 0.62, since) * (1.0 - smooth(BOLT - 0.1, BOLT + 0.1, t));
            let flap = Vec3::new(0.0, 0.075, 0.03) * (since * 38.0).sin() * smooth(0.30, 0.40, since) * (1.0 - smooth(0.80, 0.95, since));
            let from = grasp(THEIRS, haul);
            let out = from.lerp(fling, ease_out((since / 0.16).min(1.0)));
            let r = haul.slerp(facing(ahead * 0.5 + Vec3::Y * 0.9, -ahead + Vec3::Y * 0.3), ease_out((since / 0.16).min(1.0)));
            let r = r.slerp(facing(face * Vec3::new(0.30, 0.80, -0.22), face * Vec3::new(-0.2, 0.25, 1.0)), k);
            let home = smooth(BOLT, BOLT + 0.2, t);
            hands[1] = ((out.lerp(nose - r * Vec3::new(0.0, 0.0, 0.34), k) + flap).lerp(tuck(-1.0), home), r.slerp(tucked, home), 0.66 - 0.62 * smooth(0.0, 0.05, since) + 0.16 * k);
            let k = smooth(0.40, 0.65, since) * (1.0 - smooth(BOLT - 0.1, BOLT + 0.1, t));
            let w = ease_out((since / 0.18).min(1.0)) * (1.0 - smooth(0.35, 0.65, since));
            let wrist = hands[1].0;
            let clutch = facing(-left * 0.8 + ahead * 0.35, Vec3::Y * 0.2 + ahead);
            hands[0] = (tuck(1.0).lerp(on(0.60, 1.62, 0.62), w).lerp(wrist + left * 0.24 - Vec3::Y * 0.10, k), tucked.slerp(facing(ahead * 0.5 + Vec3::Y * 0.9, -ahead), w).slerp(clutch, k), 0.10 + 0.35 * k + 0.30 * (1.0 - w) * (1.0 - k));
        }

        // where its eyes go
        let watch = if t < CREEP { fire } else if t < 5.75 { a0 } else if t < 6.12 { fire } else if t < OUT { if t < GRAB { a0 } else { a } } else if t < FLARE { fire } else if t < YELP { (a + b) * 0.5 } else if t < YELP + 0.35 { fire } else if t < BOLT - 0.35 { hands[1].0 } else { fire };
        let d = (face.inverse() * (watch - head.w_axis.truncate())).normalize_or(Vec3::Z);
        let gaze = Vec2::new(d.x * 0.62, d.y * 0.62 + 0.10).clamp_length_max(0.34);

        // ---- limbs
        let arms = [1.0f32, -1.0].map(|s| {
            let (hand, r, _) = hands[if s > 0.0 { 0 } else { 1 }];
            let from = on(s * 0.27, 1.34, 0.08);
            let to = hand - r * Vec3::Z * 0.02;
            // spare length goes into a drooping elbow
            let slack = (1.32f32 * SIZE - from.distance(to)).max(0.0);
            let elbow = (from + to) * 0.5 - Vec3::Y * (0.10 + 0.62 * slack) + left * s * (0.10 + 0.32 * slack) + Vec3::Y * 0.14 * (1.0 - smooth(0.0, 0.35, slack));
            Mat3::from_cols(from, elbow, to)
        });
        let wag = (t * 2.6).sin() * 0.16 + (t * 11.0).sin() * 0.10 * reachy + 0.12 * strain * (t * 17.0).sin();
        let stream = smooth(BOLT + 0.05, BOLT + 0.4, t) * (1.0 - smooth(GONE, GONE + 0.4, t));
        let (rump, bow, tip) = (on(0.0, 0.42, -0.42), on(0.10 * wag, 0.02, -1.30).lerp(on(-0.10, 0.50, -1.15), stream), on(0.12 + 0.55 * wag, 1.42, -1.45).lerp(on(-0.75 + 0.3 * wag, 1.10, -1.45), stream));
        let floor = |v: Vec3| Vec3::new(v.x, v.y.max(GROUND + 0.16), v.z);
        let puff = if fled { 0.7 * (1.0 - smooth(GONE - 0.4, GONE, t)) } else { smooth(YELP, YELP + 0.05, t) * (1.0 - smooth(YELP + 0.8, YELP + 1.8, t)) + 0.35 * smooth(CAUGHT, CAUGHT + 0.06, t) * (1.0 - smooth(SNATCH, PULL, t)) };

        Figure {
            body,
            feet,
            head,
            ears,
            arms,
            hands: hands.map(|(at, r, curl)| (Mat4::from_scale_rotation_translation(Vec3::splat(PAW), r, at), curl)),
            tail: Mat3::from_cols(rump, floor(bow), floor(tip)),
            square: left,
            puff,
            eyes: Vec4::new(lids.x, lids.y, gaze.x, gaze.y),
            mien: Vec4::new(wide, cross, mouth, 0.0),
            dim: smooth(5.15, 8.7, Vec2::new(path.x, path.z).length()),
        }
    }

    // ---------------------------------------------------------------- what the scene hears of it

    pub fn step(&mut self, dt: f32) -> Vec<Cue> {
        let (from, to) = (self.t, self.t + dt);
        self.t = to;
        let due = |t: f32| t > from && t <= to;
        let mut out = Vec::new();
        for k in 0..4 {
            let at = BOLT + 0.12 + 0.13 * k as f32;
            if due(at) {
                let at = self.path(at);
                out.push(Cue::Patter { at, along: (TREES - at).normalize(), weight: 1.0 - 0.2 * k as f32 });
            }
        }
        for k in 0..5 {
            let at = CREEP + 0.25 + 0.22 * k as f32;
            if due(at) {
                out.push(Cue::Patter { at: self.path(at), along: (STAND - PAUSE).normalize(), weight: 0.30 });
            }
        }
        if self.scared.is_some() {
            return out;
        }
        let [a, b] = self.grips();
        let [a0, b0] = self.ends;
        for (t, at, n) in [(GRAB, a0, 6), (LIFT + 0.02, a0, 14), (LIFT + 0.35, a0.lerp(b0, 0.5), 8), (LIFT + 0.6, a0.lerp(b0, 0.8), 6), (DOWN, a0.lerp(b0, 0.4), 22), (DOWN + 0.02, b0, 10), (PATS[0], b0, 5), (PATS[1], a0, 7)] {
            if due(t) {
                out.push(Cue::Splash { at, n });
            }
        }
        for (t, weight) in [(LIFT, 0.28), (SNATCH + 0.24, 0.35), (11.30, 0.40), (12.12, 0.40), (YELP, 0.55), (DOWN, 0.45), (PATS[0], 0.28), (PATS[1], 0.32)] {
            if due(t) {
                out.push(Cue::Jolt { weight });
            }
        }
        // feet dug in, skidding
        for t in [10.72, 11.48, 11.70, 12.25, YELP + 0.34] {
            if due(t) {
                out.push(Cue::Patter { at: self.path(t), along: Vec3::X, weight: 0.8 });
            }
        }
        if (FLARE..YELP + 0.04).contains(&to) {
            let k = ((to - FLARE) / (YELP - FLARE)).min(1.0);
            out.push(Cue::Scorch { from: b, to: b.lerp(a, k), ignited: due(FLARE) });
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn orbit_keeps_the_tail_and_hind_paws_in_frame_at_the_pause_and_tug() {
        let mut raid = Raid::new(0, &Mat4::IDENTITY, 0.6, 0);
        for t in [SHUT, CREEP, GRAB, 11., YELP + 0.17] {
            raid.t = t;
            let f = raid.figure();
            for yaw in [0., PI * 0.5, PI, PI * 1.5] {
                let view = Vec2::new(yaw, crate::DEFAULT_PHI);
                let (center, radius) = raid.framing(1., crate::DEFAULT_TARGET, crate::DEFAULT_RADIUS, view);
                let eye = center + Mat3::from_rotation_y(yaw)
                    * Vec3::new(0., view.y.cos(), view.y.sin()) * radius;
                let vp = Mat4::perspective_rh_gl(crate::camera_fov(1.), 1., crate::NEAR_FAR.x, crate::NEAR_FAR.y)
                    * Mat4::look_at_rh(eye, center, Vec3::Y);
                for point in [f.head.transform_point3(Vec3::Y * 0.42), f.feet.w_axis.truncate(), f.tail.z_axis] {
                    let xy = vp.project_point3(point).truncate();
                    assert!(xy.abs().max_element() < 0.97, "{t}s at yaw {yaw}: {xy:?}");
                }
            }
        }
    }

    #[test]
    fn hind_paws_stay_under_the_haunches_and_grounded_except_during_the_yelp() {
        let model = crate::assets::load(include_bytes!("../../../models/visitors.bin")).unwrap();
        let feet = model.nodes.iter().find(|n| n.name == "RacBodyFeet").unwrap();
        let pads = &model.meshes[feet.mesh.unwrap()][0].pos;
        for tap in [None, Some(1.25), Some(5.98)] {
            let mut raid = Raid::new(0, &Mat4::IDENTITY, 0.6, 0);
            if let Some(at) = tap {
                raid.t = at;
                assert!(raid.startle());
            }
            while raid.t < GONE {
                let f = raid.figure();
                let local = f.body.inverse() * f.feet;
                let mut low = [f32::MAX; 2];
                let mut overlap = [false; 2];
                for &p in pads {
                    let side = usize::from(p[0] > 0.);
                    low[side] = low[side].min(f.feet.transform_point3(p.into()).y);
                    // Ellipsoids used by trunk() in raccoon.py for the haunches.
                    let hip = Vec3::new(0.34 * p[0].signum(), 0.33, 0.13);
                    let radius = Vec3::new(0.27, 0.34, 0.39);
                    overlap[side] |= ((local.transform_point3(p.into()) - hip) / radius).length_squared() < 1.;
                }
                assert_eq!(overlap, [true; 2], "detached hind foot at {}s", raid.t);
                for y in low {
                    let jumping = tap.is_none() && (YELP..YELP + 0.34).contains(&raid.t);
                    assert!(y >= GROUND - 0.002 && (jumping || y <= GROUND + 0.002), "{}s: {y}", raid.t);
                }
                raid.t += 1. / 60.;
            }
        }
    }
}
