//! The old hand at work: up to the rim, a paw over the side, and a tug of war with the fire. It runs on a clock of its own,
//! which a script can hold, slow down, or cut short.

use glam::{Mat3, Quat, Vec2, Vec3, Vec4};

use super::rig::{facing, Bones, Paw, Stance};
use crate::guest::{keys, Hand, Slice};
use crate::{bez, ease_io, ease_out, smooth, PI};

pub const CREEP: f32 = 3.70;
pub const UP: f32 = 5.10;
pub const REACH: f32 = 5.35;
pub const GRAB: f32 = 7.05;
pub const LIFT: f32 = 7.40;
pub const OUT: f32 = 8.50;
pub const CAUGHT: f32 = 8.95;
pub const SNATCH: f32 = 10.05;
pub const PULL: f32 = 10.38;
pub const FLARE: f32 = 13.00;
pub const YELP: f32 = 13.42;
pub const BOLT: f32 = 15.05;
pub const CARRY: f32 = 15.00;
const LOWER: f32 = 16.20;
pub const DOWN: f32 = 16.52;
pub const PATS: [f32; 2] = [16.98, 17.28];
pub const BACK: f32 = 17.50;
pub const HOME: f32 = 18.15;

/// Where the two of them hold the rasher as they pull: the raccoon, and the fire.
const THEIRS: Vec3 = Vec3::new(-1.86, 1.24, 0.24);
pub const HIS: Vec3 = Vec3::new(-0.98, 1.38, 0.47);
/// Where he holds it up once he has it back.
const WON: Vec3 = Vec3::new(-1.30, 1.88, 0.52);

/// One moment of it.
pub struct Heist {
    /// Its own clock, and the real one for anything that trembles.
    pub c: f32,
    pub t: f32,
    /// Who is winning: 1 the raccoon, -1 the fire.
    pub pull: f32,
    /// The two places on the rasher where it's held, as it lies in the pan.
    pub ends: [Vec3; 2],
}

impl Heist {
    fn strain(&self) -> f32 {
        smooth(SNATCH + 0.2, PULL + 0.1, self.c) * (1.0 - smooth(YELP, YELP + 0.10, self.c))
    }

    fn heave(&self) -> f32 {
        self.pull * smooth(PULL, PULL + 0.1, self.c) * (1.0 - smooth(YELP, YELP + 0.05, self.c))
    }

    /// The two held places on the rasher: the raccoon's end, then the fire's.
    pub fn grips(&self) -> [Vec3; 2] {
        let (c, [a0, b0]) = (self.c, self.ends);
        let long = a0.distance(b0);
        let shiver = |f: f32| (self.t * f).sin();
        if c < LIFT {
            // stuck to the pan: it stretches before it gives
            let k = smooth(GRAB + 0.05, LIFT, c);
            [a0 + Vec3::new(-0.05, 0.10 + 0.006 * shiver(70.0), 0.0) * k, b0]
        } else if c < SNATCH + 0.24 {
            let u = ease_io(((c - LIFT) / (OUT - LIFT)).min(1.0));
            let a = bez(a0 + Vec3::new(-0.05, 0.10, 0.0), Vec3::new(-1.14, 1.56, 0.32), THEIRS, u);
            let guide = bez(b0, Vec3::new(-0.62, 0.98, 0.10), Vec3::new(-0.98, 1.20, 0.40), u);
            // caught in the act, it holds perfectly still. Nearly
            let nerve = smooth(CAUGHT, CAUGHT + 0.1, c) * 0.006;
            let a = a + Vec3::new(shiver(83.0), shiver(97.0), 0.0) * nerve;
            let hang = a + (guide - a).normalize() * long;
            [a, hang.lerp(HIS, smooth(SNATCH + 0.02, SNATCH + 0.24, c))]
        } else if c < YELP {
            let way = (HIS - THEIRS).normalize();
            let p = self.pull;
            let taut = smooth(SNATCH + 0.24, PULL + 0.2, c);
            // longest as it changes hands
            let len = THEIRS.distance(HIS) * (1.0 - taut) + taut * long * (1.10 + 0.17 * (1.0 - p.abs()).max(0.) + 0.012 * shiver(61.0));
            let mid = (THEIRS + HIS) * 0.5 - way * 0.21 * p + Vec3::new(0.0, 0.010 * shiver(53.0), 0.008 * shiver(47.0)) * taut;
            [mid - way * len * 0.5, mid + way * len * 0.5]
        } else {
            // it flies back, swings from his hand, and is carried home end first
            let v = c - YELP;
            let kick = Vec3::new(0.20, 0.07, 0.10) * (v * 5.2).sin().max(0.0) * (-2.6 * v).exp() * 2.0;
            let shake = Vec3::X * 0.035 * ((v - 0.9) * 26.0).sin() * smooth(0.85, 0.95, v) * (1.0 - smooth(1.15, 1.3, v));
            let from = HIS.lerp(WON, ease_out(((v - 0.10) / 0.55).clamp(0.0, 1.0))) + kick + shake;
            let above = b0 + Vec3::new(-0.02, 0.34, 0.03);
            let b = if c < CARRY {
                from
            } else if c < LOWER {
                bez(from, Vec3::new(-0.62, 2.15, 0.62), above, ease_io((c - CARRY) / (LOWER - CARRY)))
            } else {
                above.lerp(b0, ease_io(((c - LOWER) / (DOWN - LOWER)).min(1.0)))
            };
            let swing = 1.32 - 1.45 * (6.4 * v).cos() * (-2.4 * v).exp();
            let hang = Vec3::new(-swing.cos(), -swing.sin(), 0.10);
            let trail = Vec3::new(-0.93, -0.36, 0.06);
            let lie = (a0 - b0).normalize();
            let way = hang.lerp(trail, smooth(CARRY - 0.1, CARRY + 0.45, c)).lerp(lie, smooth(CARRY + 0.6, DOWN, c)).normalize();
            let len = long * (1.0 + 0.17 * (v * 31.0).cos() * (-9.0 * v).exp());
            [b + way * len, b]
        }
    }

    pub fn rasher(&self) -> Slice {
        let c = self.c;
        let [a, b] = self.grips();
        let long = self.ends[0].distance(self.ends[1]);
        let x = (b - a).normalize();
        let stretch = a.distance(b) / long;
        // in the air its face is turned to the lens
        let shown = smooth(LIFT + 0.1, OUT, c) * (1.0 - smooth(CARRY + 0.55, DOWN - 0.05, c));
        let up = Vec3::Y.lerp(Vec3::new(0.12, 0.26, 0.96), shown);
        let y = (up - x * up.dot(x)).normalize();
        let rot = Quat::from_mat3(&Mat3::from_cols(x, y, x.cross(y)));
        let thin = stretch.powf(-0.6);
        let taut = smooth(SNATCH, PULL, c) * (1.0 - smooth(YELP, YELP + 0.1, c));
        let sag = keys(&[(LIFT, 0.0), (OUT, 0.10), (SNATCH, 0.10), (PULL, 0.0), (YELP, 0.0), (YELP + 0.2, 0.05), (CARRY, 0.04), (LOWER, 0.07), (DOWN, 0.0)], c);
        let droop = keys(&[(YELP, 0.0), (YELP + 0.25, -0.14), (YELP + 0.6, 0.16), (YELP + 1.0, 0.05), (CARRY, 0.05), (LOWER, 0.12), (DOWN, 0.0)], c);
        let twang = 0.020 * taut * (self.t * 74.0).sin();
        Slice { at: (a + b) * 0.5, rot, size: Vec3::new(stretch, thin, thin), sag: Vec2::new(sag + twang, droop) }
    }

    /// The fire's hand, from the moment he snatches at it until he has patted it flat.
    pub fn hand(&self, side: Vec3) -> Hand {
        let c = self.c;
        let [a, b] = self.grips();
        let along = (b - a).normalize();
        let hold = b + (along * 0.10 + Vec3::Y * 0.02).lerp(Vec3::new(0.05, 0.13, 0.05), smooth(CARRY, LOWER, c));
        let flat = (self.ends[0] + self.ends[1]) * 0.5 + Vec3::new(0.05, 0.15, 0.05);
        // out in front of the skillet's handle, then over the rim
        let mut via = Vec3::new(-1.34, 0.74, 0.94)
            .lerp(Vec3::new(-1.00 + 0.05 * (self.t * 3.4).sin(), 0.90, 1.02), smooth(YELP, YELP + 0.4, c))
            .lerp(Vec3::new(-1.22, 1.42, 0.86), smooth(CARRY - 0.1, CARRY + 0.6, c));
        let (at, ext, grip) = if c < SNATCH + 0.24 {
            // like a whip
            let u = (c - SNATCH) / 0.24;
            via = side.lerp(via, smooth(0.0, 0.7, u));
            (side.lerp(hold, u * u * (2.0 - u)) + Vec3::Z * 0.25 * (PI * u).sin(), smooth(0.0, 0.5, u), 0.0)
        } else if c < DOWN {
            (hold, 1.0, smooth(SNATCH + 0.22, SNATCH + 0.30, c))
        } else if c < BACK {
            let pat = PATS.iter().map(|&p| { let d = c - p; if d < 0.0 { smooth(-0.13, 0.0, d) } else { 1.0 - smooth(0.05, 0.18, d) } }).fold(0.0f32, f32::max);
            let u = smooth(DOWN, DOWN + 0.26, c);
            (hold.lerp(flat + Vec3::Y * 0.24, u) - Vec3::Y * 0.22 * pat, 1.0, 1.0 - smooth(DOWN, DOWN + 0.12, c))
        } else {
            let u = (c - BACK) / (HOME - BACK);
            via = via.lerp(side + Vec3::new(-0.3, 0.2, 0.2), smooth(0.3, 1.0, u));
            (bez(flat + Vec3::Y * 0.24, Vec3::new(-1.65, 1.35, 1.05), side, ease_io(u)), 1.0 - smooth(0.55, 1.0, u), 0.0)
        };
        Hand { at, ext, grip, via: Some(via) }
    }

    /// The thief's part in it, from wherever its feet are in `s`.
    pub fn stance(&self, s: &Stance) -> Stance {
        let (c, t) = (self.c, self.t);
        let deg = |d: f32| d.to_radians();
        let (p, strain, since) = (self.heave(), self.strain(), c - YELP);
        let yelp = if since >= 0.0 { (-3.0 * since).exp() } else { 0.0 };
        let [a0, _] = self.ends;
        let [a, b] = self.grips();

        // Rise on the approach so the skillet handle stays below the eyes.
        let rise = keys(&[(CREEP, 0.10), (UP, 1.0)], c);
        let reachy = smooth(REACH, REACH + 0.6, c) * (1.0 - smooth(LIFT, OUT, c));
        let recoil = 0.12 * smooth(0.0, 0.3, since);
        let yaw = deg(keys(&[(CREEP, 38.0), (CREEP + 0.5, 34.0), (UP, 68.0), (CAUGHT, 68.0), (CAUGHT + 0.1, 60.0), (SNATCH, 60.0), (PULL, 72.0), (YELP, 72.0), (YELP + 0.3, 52.0)], c));
        let lean = 0.10 + 0.14 * reachy + strain * (-0.16 - 0.20 * p) - 0.30 * yelp + 0.10 * smooth(OUT - 0.3, OUT, c) * (1.0 - smooth(SNATCH, PULL, c));

        // its head is held by a neck that keeps it steadier than the rest of it
        let glance = 1.0 - smooth(0.0, 0.10, (c - 5.98).abs() - 0.22);        // a look to see if he's seen
        let hy = keys(&[(CREEP, 32.0), (4.70, 50.0), (LIFT, 50.0), (OUT, 44.0), (CAUGHT, 46.0), (CAUGHT + 0.10, 36.0), (SNATCH, 36.0), (PULL, 46.0),
                        (FLARE, 44.0), (FLARE + 0.2, 52.0), (YELP, 52.0), (YELP + 0.12, 34.0), (YELP + 0.7, 42.0), (BOLT, 46.0)], c);
        let hp = keys(&[(CREEP, 10.0), (UP, 16.0), (REACH + 0.6, 13.0), (LIFT, 13.0), (OUT, 6.0), (CAUGHT, 10.0), (CAUGHT + 0.10, 0.0), (SNATCH, 0.0), (PULL, 10.0),
                        (FLARE, 10.0), (YELP, 2.0), (YELP + 0.12, -20.0), (YELP + 0.6, 6.0), (BOLT, 6.0)], c);
        let hr = keys(&[(CREEP, 0.0), (OUT, 0.0), (PULL, -8.0), (11.3, 9.0), (12.0, -9.0), (FLARE, 4.0), (YELP + 0.3, 0.0), (YELP + 0.7, -9.0), (BOLT, 0.0)], c);
        let neck = Vec4::new(deg(hy - 14.0 * glance) + 0.05 * strain * (t * 13.0).sin(), deg(hp) - 0.10 * strain * p - 0.10 * glance, deg(hr), 1.);
        let crane = smooth(REACH - 0.15, REACH + 0.35, c) * (1.0 - smooth(SNATCH, PULL, c)) + 0.45 * strain + smooth(0.35, 0.7, since);
        let back = keys(&[(REACH, 0.0), (OUT, 0.1), (CAUGHT, 0.0), (CAUGHT + 0.08, -0.25), (SNATCH, -0.2), (PULL, 0.8), (FLARE, 0.7), (YELP, 1.0), (BOLT, 0.7)], c);
        let squint = keys(&[(REACH, 1.0), (REACH + 0.4, 0.78), (GRAB, 0.78), (CAUGHT, 0.9), (CAUGHT + 0.05, 1.0), (SNATCH, 1.0), (PULL, 0.62), (FLARE, 0.55), (FLARE + 0.15, 1.0), (YELP + 0.30, 1.0),
                            (YELP + 0.42, 0.30), (BOLT - 0.2, 0.55), (BOLT, 1.0)], c);
        let wide = keys(&[(CAUGHT, 0.0), (CAUGHT + 0.06, 1.0), (SNATCH + 0.1, 0.9), (PULL, 0.15), (FLARE + 0.05, 0.15), (FLARE + 0.18, 1.0), (YELP + 0.35, 1.0), (YELP + 0.6, 0.2), (BOLT, 0.3)], c);
        let cross = keys(&[(PULL - 0.1, 0.0), (PULL + 0.1, 0.9), (FLARE, 0.8), (FLARE + 0.12, -0.5), (YELP + 0.5, -0.9), (BOLT, -0.8)], c);
        let mouth = keys(&[(FLARE + 0.1, 0.0), (YELP, 0.35), (YELP + 0.06, 1.0), (YELP + 0.45, 0.8), (YELP + 0.62, 0.25), (BOLT - 0.15, 0.25), (BOLT, 0.0)], c)
            .max(0.55 * (PI * ((c - 4.92) / 0.40).clamp(0.0, 1.0)).sin()).max(0.22 * strain * (0.5 + 0.5 * (t * 7.0).sin()));
        // it blows on its fingers, three short puffs
        let puffing = smooth(0.95, 1.0, since) * (1.0 - smooth(1.45, 1.5, since));

        let fire = Vec3::new(0.0, 0.25, 0.9);
        let watch = if c < 5.75 { a0 } else if c < 6.12 { fire } else if c < OUT { if c < GRAB { a0 } else { a } } else if c < FLARE { fire } else if c < YELP { (a + b) * 0.5 } else if c < YELP + 0.35 { fire } else { Vec3::new(-2.0, 1.5, 0.7) };
        Stance {
            at: s.at + Vec3::X * (-0.10 * p + 0.09 * reachy - recoil),
            yaw, rise, lean: lean + 0.012 * (t * 5.0).sin(), roll: 0.05 * strain * (t * 9.0).sin(),
            hop: 0.42 * (PI * (since / 0.34).clamp(0.0, 1.0)).sin(),
            stretch: reachy, sit: 0., watch, neck, crane, back, lids: Vec2::splat(squint), wide, cross,
            mouth: mouth + 0.22 * puffing * (since * 19.0).sin().max(0.0),
            wag: 1. + 0.8 * strain, stream: 0.,
            puff: smooth(YELP, YELP + 0.05, c) * (1.0 - smooth(YELP + 0.8, YELP + 1.8, c)) + 0.35 * smooth(CAUGHT, CAUGHT + 0.06, c) * (1.0 - smooth(SNATCH, PULL, c)),
            ..*s
        }
    }

    /// Its right does the stealing; the left keeps to its chest until it's needed.
    pub fn paws(&self, o: &Bones) -> [Paw; 2] {
        let (c, t) = (self.c, self.t);
        let (strain, since) = (self.strain(), c - YELP);
        let [a0, _] = self.ends;
        let [a, b] = self.grips();
        let along = (b - a).normalize();
        let (left, ahead) = (o.left, o.ahead);
        let mut hands = [o.tuck(1., t), o.tuck(-1., t)];
        let tucked = hands[0].rot;
        // reaching: up over the rim in little stages, each with a pause to listen
        let shy = Vec3::new(-1.42, 1.14, 0.42);
        let creep = shy.lerp(a0 + Vec3::new(-0.08, 0.27, 0.04), 0.45 * smooth(6.12, 6.32, c) + 0.55 * smooth(6.50, 6.70, c));
        let reach_to = creep.lerp(a0, smooth(GRAB - 0.16, GRAB, c));
        let poise = facing(Vec3::new(0.80, -0.62, 0.02), Vec3::new(0.30, 0.85, 0.20));
        let haul = facing(Vec3::new(0.86, 0.02, -0.02), Vec3::new(-0.15, 0.80, 0.55));
        let go = ease_io(((c - REACH) / 0.55).clamp(0.0, 1.0));
        if (REACH..YELP).contains(&c) {
            let r = tucked.slerp(poise, go).slerp(haul, smooth(LIFT, OUT, c)).slerp(facing(along + Vec3::Y * 0.12, Vec3::new(0.0, 0.80, 0.60)), strain);
            let held = if c < GRAB { reach_to } else { a };
            let wiggle = 0.16 * (t * 21.0).sin() * smooth(6.66, 6.72, c) * (1.0 - smooth(GRAB - 0.14, GRAB - 0.10, c));
            let arc = Vec3::new(0.0, -0.04, 0.20) * (PI * go).sin();
            hands[1] = Paw { at: hands[1].at.lerp(o.grasp(held, r), go) + arc, rot: r, curl: keys(&[(REACH, 0.40), (REACH + 0.4, 0.10), (GRAB - 0.05, 0.12), (GRAB + 0.06, 0.66)], c) + wiggle };
            let join = smooth(SNATCH + 0.18, PULL, c);
            let r = tucked.slerp(facing(along + Vec3::Y * 0.10 + Vec3::Z * 0.25, Vec3::new(0.0, 0.80, 0.60)), join);
            hands[0] = Paw { at: hands[0].at.lerp(o.grasp(a + along * 0.15 + Vec3::new(0.0, 0.0, -0.03), r), join), rot: r, curl: 0.40 + 0.26 * smooth(PULL - 0.1, PULL, c) };
        } else if since >= 0.0 {
            // flung wide; then it shakes its fingers and blows on them
            let nose = o.head.transform_point3(Vec3::new(-0.04, -0.13, 0.66));
            let fling = o.on(-0.62, 1.75, 0.75);
            let k = smooth(0.35, 0.62, since);
            let flap = Vec3::new(0.0, 0.075, 0.03) * (since * 38.0).sin() * smooth(0.30, 0.40, since) * (1.0 - smooth(0.80, 0.95, since));
            let from = o.grasp(THEIRS, haul);
            let out = from.lerp(fling, ease_out((since / 0.16).min(1.0)));
            let r = haul.slerp(facing(ahead * 0.5 + Vec3::Y * 0.9, -ahead + Vec3::Y * 0.3), ease_out((since / 0.16).min(1.0)));
            let r = r.slerp(facing(o.face * Vec3::new(0.30, 0.80, -0.22), o.face * Vec3::new(-0.2, 0.25, 1.0)), k);
            hands[1] = Paw { at: out.lerp(nose - r * Vec3::new(0.0, 0.0, 0.34), k) + flap, rot: r, curl: 0.66 - 0.62 * smooth(0.0, 0.05, since) + 0.16 * k };
            let k = smooth(0.40, 0.65, since);
            let (up, down) = (ease_out((since / 0.18).min(1.0)), smooth(0.35, 0.65, since));
            let w = up * (1.0 - down);
            let other = o.grasp(THEIRS + Vec3::new(0.15, 0.0, -0.03), haul).lerp(o.on(0.60, 1.62, 0.62), up).lerp(hands[0].at, down);
            let wrist = hands[1].at;
            let clutch = facing(-left * 0.8 + ahead * 0.35, Vec3::Y * 0.2 + ahead);
            hands[0] = Paw {
                at: other.lerp(wrist + left * 0.24 - Vec3::Y * 0.10, k),
                rot: tucked.slerp(facing(ahead * 0.5 + Vec3::Y * 0.9, -ahead), w).slerp(clutch, k),
                curl: 0.10 + 0.35 * k + 0.30 * (1.0 - w) * (1.0 - k),
            };
        }
        hands
    }
}
