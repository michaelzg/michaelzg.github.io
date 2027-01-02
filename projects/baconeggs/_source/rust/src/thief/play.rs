//! What a raccoon can do, and how a script says who does it when. Everything here is worked out from the time alone, so any
//! moment of a raid can be drawn without having played the ones before it.

use glam::{Mat3, Mat4, Quat, Vec2, Vec3};

use super::heist::{self, Heist};
use super::rig::{facing, heading, swing, Bones, Build, Figure, Paw, Stance};
use super::swag::{Kind, Prop};
use crate::face::Mood;
use crate::guest::{keys, Hand, Slice, GROUND};
use crate::{ease_io, ease_out, smooth, PI, TAU};

/// The family, in the order they think of themselves.
pub const MA: usize = 0;
pub const PA: usize = 1;
pub const BIG: usize = 2;
pub const MID: usize = 3;
pub const TINY: usize = 4;
pub const FAMILY: usize = 5;

pub const BUILDS: [Build; FAMILY] = [
    Build::new(1.00, 1.00, Vec3::ONE, 0.),
    Build::new(1.13, 0.97, Vec3::new(0.80, 0.77, 0.83), 0.10),
    Build::new(0.62, 1.26, Vec3::new(1.00, 0.95, 0.92), 0.10),
    Build::new(0.54, 1.30, Vec3::new(1.13, 0.96, 0.80), 0.20),
    Build::new(0.44, 1.40, Vec3::new(1.14, 1.08, 1.04), 0.35),
];

/// Somewhere to look.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Gaze {
    /// The viewer, which only the fire can see.
    You,
    Who(usize),
    Fire,
    Meat,
    Gift(usize),
    Spot(Vec3),
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Gait {
    /// Down low, a paw at a time.
    Sneak,
    Trot,
    /// Flat out on all its nerves.
    Scurry,
    /// Head high, in step.
    March,
    /// Not under its own power.
    Thrown,
    /// Backward, facing where it was.
    Back,
}

/// A walk from wherever it was.
#[derive(Clone, Copy)]
pub struct Leg {
    pub at: f32,
    pub end: f32,
    pub to: Vec3,
    /// Which way it faces when it gets there.
    pub yaw: f32,
    pub gait: Gait,
    /// How far the path bends to its left, as a part of its length.
    pub bend: f32,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Do {
    Heist,
    /// Crouched this far, 0 to 1.
    Low(f32),
    /// Eyes tight shut. If it can't see you, you can't see it.
    Statue,
    /// One eye, then the other.
    Peek,
    Beckon,
    Shush,
    Bump,
    Sneeze,
    /// With something held to its chest, held out, or held over its head.
    Carry,
    Offer,
    Aloft,
    /// Bending to put something down or pick it up.
    Stoop,
    Beg,
    Wave,
    Cheer,
    Jolt,
    /// Has somebody by the tail, face to back or with it over a shoulder.
    Tug(usize),
    Haul(usize),
    Tumble,
    Giggle,
    Belly,
    Nod,
    Droop,
    /// Up on somebody's shoulders.
    Ride(usize),
    /// Casting, and then playing the line.
    Fish,
    /// A stick in one paw, and then held out to the flames.
    Pole,
    Roast,
    Puff,
    /// One end of the rasher on its head.
    Porter,
    /// An end of the rasher in its mouth.
    Gnaw,
    Munch,
    /// Both arms round something nearly as big as itself.
    Clutch,
    /// Something has landed on its head.
    Hat,
    Point,
}

impl Do {
    /// Whatever it's holding, it goes on holding. These have the last word on where its hands are.
    fn grip(self) -> usize {
        match self {
            Do::Pole | Do::Carry => 1,
            Do::Offer | Do::Aloft | Do::Clutch => 2,
            Do::Stoop => 3,
            Do::Fish => 4,
            _ => 0,
        }
    }
}

#[derive(Clone, Copy)]
pub struct Act {
    pub at: f32,
    pub end: f32,
    /// How long it takes to get into it, and out again.
    pub ease: f32,
    pub out: f32,
    pub what: Do,
}

impl Act {
    fn weight(&self, t: f32) -> f32 {
        if t < self.at || t >= self.end {
            0.
        } else {
            let into = if self.ease > 0. { smooth(self.at, self.at + self.ease, t) } else { 1. };
            let out = if self.out > 0. { smooth(self.end - self.out, self.end, t) } else { 0. };
            into * (1. - out)
        }
    }
}

/// Where the rasher can be.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Meat {
    Pan,
    /// On the thief's clock.
    Heist,
    /// Dangling from the line.
    Hook,
    /// Hanging from the fire's hand.
    Fist,
    /// Held level in front of somebody, or hugged.
    Paws(usize),
    Hug(usize),
    /// Over somebody's head like a wet hat.
    Hat(usize),
    /// Across two heads, front and back.
    Heads(usize, usize),
    /// An end in each mouth.
    Mouths(usize, usize),
    Mouth(usize),
    Gone,
}

/// Where a gift can be.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Place {
    Paws(usize),
    /// Held like a fishing rod, or like a toasting fork.
    Rod(usize),
    Fork(usize),
    Fist,
    Ground(Vec3, f32),
    /// Going into his mouth, or down among the logs.
    Lips,
    Logs(f32),
    Head(usize),
    Gone,
}

/// Something changes hands: when, how long it's in the air, how high it goes, and how often it turns over.
#[derive(Clone, Copy)]
pub struct Hop<T> {
    pub at: f32,
    pub dur: f32,
    pub arc: f32,
    pub spin: f32,
    pub to: T,
}

pub struct Gift {
    pub kind: Kind,
    pub hops: Vec<Hop<Place>>,
}

/// Where the fire's hand goes.
#[derive(Clone, Copy)]
pub enum Spot {
    Side,
    At(Vec3),
    Lips,
    Gift(usize),
    /// The near end of the rasher as it lies in the pan.
    Rasher,
}

/// One thing the fire does with a hand. Only one at a time.
pub struct Task {
    pub at: f32,
    pub end: f32,
    /// Which arm, 1 for the right.
    pub side: f32,
    /// When it is where, and how closed it is. Nothing here means the thief's clock has it.
    pub keys: Vec<(f32, Spot, f32)>,
}

/// Something for the scene to react to.
#[derive(Clone, Copy)]
pub enum Beat {
    Sound(u32),
    Dust(usize),
    Crumbs(usize),
    Splash(f32, usize),
    Jolt(f32),
    Knock(usize),
    /// Sparks from the logs.
    Sparks(Vec3),
    /// Fire runs up the line.
    Burn,
    /// Crumbs at the fire's own mouth.
    Bite,
    /// What's on the end of the fork goes up in flames.
    Alight,
}

/// A whole raid, written out.
#[derive(Default)]
pub struct Script {
    pub from: [Vec3; FAMILY],
    pub legs: [Vec<Leg>; FAMILY],
    pub acts: [Vec<Act>; FAMILY],
    pub looks: [Vec<(f32, Gaze)>; FAMILY],
    pub mind: Vec<(f32, Mood, Gaze)>,
    pub turns: Vec<(f32, f32)>,
    pub hush: Vec<(f32, f32)>,
    pub blast: Vec<(f32, f32)>,
    /// Real time against the thief's clock, and who is winning.
    pub clock: Vec<(f32, f32)>,
    pub pulls: Vec<(f32, f32)>,
    pub meat: Vec<Hop<Meat>>,
    /// When the gnawing at both ends starts and stops.
    pub gnaw: (f32, f32),
    pub gifts: Vec<Gift>,
    pub tasks: Vec<Task>,
    pub beats: Vec<(f32, Beat)>,
    /// How far up the rod is, how much line is out, how far the hook has gone to the pan, and the sway.
    pub rod: [Vec<(f32, f32)>; 4],
    /// The line burns through.
    pub snap: f32,
    pub toast: Vec<(f32, f32)>,
    /// When the camera moves to take in something else.
    pub stage: Vec<f32>,
    /// A tap scatters them until this time.
    pub safe: f32,
    pub end: f32,
}

/// Values at given times, straight from each to the next.
fn line(k: &[(f32, f32)], t: f32) -> f32 {
    let Some(i) = k.iter().rposition(|&(at, _)| t >= at) else { return k.first().map_or(0., |k| k.1) };
    let Some(&(b, y)) = k.get(i + 1) else { return k[i].1 };
    let (a, x) = k[i];
    x + (y - x) * (t - a) / (b - a).max(1e-4)
}

fn eased(k: &[(f32, f32)], t: f32) -> f32 {
    match k.len() {
        0 => 0.,
        1 => k[0].1,
        _ => keys(k, t),
    }
}

/// Where somebody is in a walk.
pub struct Step {
    pub at: Vec3,
    pub yaw: f32,
    /// How far it has come altogether, and how much of a stride it's in.
    pub gone: f32,
    pub pace: f32,
    pub gait: Gait,
}

pub struct Play {
    pub script: Script,
    /// The rasher as it lies in the pan, and how long it is.
    pub rest: (Vec3, Quat),
    pub half: f32,
    pub ends: [Vec3; 2],
    /// The fire's mouth, which moves as he does.
    pub lips: Vec3,
    /// When the camera starts for each of its places, and the points it has to get in.
    pub shots: Vec<(f32, [Vec3; 26])>,
}

/// Where a walk has got to. Each leg sets out from wherever the one before it ends.
pub fn stroll(from: Vec3, legs: &[Leg], t: f32) -> Step {
    let mut out = Step { at: from, yaw: 0.6, gone: 0., pace: 0., gait: Gait::Trot };
    // turning is added up, so that it never has to decide which way round was shorter halfway there
    let mut facing = out.yaw;
    for leg in legs.iter().take_while(|l| l.at <= t) {
        let (way, long) = (leg.to - out.at, leg.to.distance(out.at));
        let u = ((t - leg.at) / (leg.end - leg.at)).clamp(0., 1.);
        // runners are still running when they leave the light
        let k = match leg.gait { Gait::Scurry => ease_out(u) * 0.35 + u * 0.65, Gait::Thrown => ease_out(u), _ => smooth(0., 1., u) * 0.6 + u * 0.4 };
        let aside = Vec3::new(way.z, 0., -way.x) * leg.bend;
        let at = out.at + way * k + aside * (PI * k).sin();
        let about = |to: f32, from: f32| swing(0., to - from, 1.);
        out.yaw += match leg.gait {
            Gait::Thrown | Gait::Back => about(leg.yaw, facing) * smooth(leg.at, leg.end, t),
            _ => {
                // it only sidesteps if it isn't going far
                let face = smooth(0.4, 1.8, long);
                let going = |k: f32| heading(way + aside * face * PI * (PI * k).cos());
                let (out_, in_) = (about(going(0.), facing), about(leg.yaw, going(1.)));
                // half a second for a half turn
                let (a, b) = ((0.16 * out_.abs()).max(0.12), (0.16 * in_.abs()).max(0.12));
                out_ * smooth(leg.at, leg.at + a, t) + about(going(k), going(0.)) + in_ * smooth(leg.end - b * 0.5, leg.end + b * 0.5, t)
            }
        };
        facing = leg.yaw;
        out.gone += long * k;
        out.pace = smooth(leg.at, leg.at + 0.12, t) * (1. - smooth(leg.end - 0.12, leg.end, t)) * if leg.gait == Gait::Thrown { 0. } else { 1. };
        (out.at, out.gait) = (at, leg.gait);
    }
    out
}

/// Where something is while it goes from one place to the next, near enough for those watching it.
fn passing<P: Copy>(hops: &[Hop<P>], first: P, held: impl Fn(P) -> Vec3, t: f32) -> Vec3 {
    let Some(i) = hops.iter().rposition(|h| h.at <= t) else { return held(first) };
    let (h, u) = (hops[i], smooth(0., hops[i].dur.max(0.30), t - hops[i].at));
    let to = held(h.to);
    if u >= 1. { return to; }
    held(if i > 0 { hops[i - 1].to } else { first }).lerp(to, u)
}

impl Play {
    // ---------------------------------------------------------------- getting about

    fn walk(&self, who: usize, t: f32) -> Step {
        stroll(self.script.from[who], &self.script.legs[who], t)
    }

    pub fn place(&self, who: usize, t: f32) -> Vec3 {
        self.walk(who, t).at
    }

    /// Half turns of the legs so far, for the footfalls.
    pub fn strides(&self, who: usize, t: f32) -> (f32, f32, Gait) {
        let w = self.walk(who, t);
        (w.gone / (0.34 * BUILDS[who].size), w.pace, w.gait)
    }

    /// Roughly where somebody's face is, without working out the rest of them.
    fn near(&self, who: usize, t: f32) -> Vec3 {
        let w = self.walk(who, t);
        let own = w.at + Vec3::new(w.yaw.sin(), 0., w.yaw.cos()) * 0.35 * BUILDS[who].size + Vec3::Y * 1.62 * BUILDS[who].size;
        self.script.acts[who].iter().fold(own, |at, a| match (a.what, a.weight(t)) {
            (Do::Ride(on), k) if k > 0. => at.lerp(self.near(on, t) + Vec3::Y * 0.7, k),
            _ => at,
        })
    }

    fn doing(&self, who: usize, t: f32, which: impl Fn(Do) -> bool) -> Option<Do> {
        self.script.acts[who].iter().rev().find(|a| a.at <= t && t < a.end && which(a.what)).map(|a| a.what)
    }

    /// What somebody is looking at, easing from one thing to the next.
    fn sees(&self, g: Gaze, t: f32) -> Vec3 {
        match g {
            Gaze::You | Gaze::Fire => Vec3::new(0.0, 0.25, 0.9),
            Gaze::Who(i) => self.near(i, t),
            Gaze::Spot(v) => v,
            Gaze::Meat => {
                let held = |m: Meat| match m {
                    Meat::Pan => self.rest.0,
                    Meat::Heist => self.heist(t).rasher().at,
                    Meat::Hook => self.hook(t) - Vec3::Y * 0.4,
                    Meat::Fist => self.hand(t, Vec3::new(-0.92, 1.1, 0.4)).map_or(heist::HIS, |h| h.at),
                    Meat::Paws(i) | Meat::Hug(i) => self.before(i, -0.45, t),
                    Meat::Hat(i) | Meat::Heads(i, _) => self.before(i, 0.40, t),
                    Meat::Mouth(i) => self.before(i, -0.15, t),
                    Meat::Mouths(a, b) => (self.near(a, t) + self.near(b, t)) * 0.5,
                    Meat::Gone => self.before(TINY, -0.15, t),
                };
                passing(&self.script.meat, Meat::Pan, held, t)
            }
            Gaze::Gift(i) => {
                let held = |p: Place| match p {
                    Place::Paws(w) => self.before(w, -0.45, t),
                    Place::Rod(w) | Place::Fork(w) => self.before(w, 0.35, t),
                    Place::Head(w) => self.before(w, 0.45, t),
                    Place::Ground(v, _) => v,
                    Place::Fist | Place::Lips => self.hand(t, Vec3::new(0.92, 1.1, 0.4)).map_or(self.lips, |h| h.at),
                    Place::Logs(side) => Vec3::new(0.5 * side, -0.2, 1.0),
                    Place::Gone => Vec3::new(0.3, -0.2, 1.0),
                };
                let g = &self.script.gifts[i];
                passing(&g.hops, g.hops[0].to, held, t)
            }
        }
    }

    /// Just in front of somebody's face, and so much above it.
    fn before(&self, who: usize, up: f32, t: f32) -> Vec3 {
        let w = self.walk(who, t);
        let size = BUILDS[who].size;
        self.near(who, t) + Vec3::new(w.yaw.sin(), up, w.yaw.cos()) * 0.42 * size
    }

    pub fn gaze(&self, track: &[(f32, Gaze)], t: f32) -> Vec3 {
        let i = track.iter().rposition(|k| k.0 <= t).unwrap_or(0);
        let Some(&(at, to)) = track.get(i) else { return self.rest.0 };
        let now = self.sees(to, t);
        match i.checked_sub(1) {
            Some(j) if t < at + 0.22 => self.sees(track[j].1, t).lerp(now, smooth(at, at + 0.22, t)),
            _ => now,
        }
    }

    /// The same for one of them, whose head has to get from one to the other by way of the front.
    fn regard(&self, who: usize, t: f32) -> Vec3 {
        let track = &self.script.looks[who];
        let i = track.iter().rposition(|k| k.0 <= t).unwrap_or(0);
        if track.is_empty() { return self.rest.0; }
        let from = self.near(who, t);
        let yaw = self.walk(self.doing(who, t, |d| matches!(d, Do::Ride(_))).map_or(who, |d| if let Do::Ride(on) = d { on } else { who }), t).yaw;
        let mut aim = Vec3::ZERO;
        // it may not have finished with the one before
        let first = (i.saturating_sub(2)..=i).rev().find(|&j| t >= track[j].0 + 0.34).unwrap_or(i.saturating_sub(2));
        for (j, &(at, to)) in track.iter().enumerate().take(i + 1).skip(first) {
            let k = if j == first { 1. } else { smooth(at, at + 0.34, t) };
            if k <= 0. { continue; }
            let way = self.sees(to, t) - from;
            let round = swing(0., heading(way) - yaw, 1.);
            let to = Vec3::new(round.clamp(-1.5, 1.5) * (1. - smooth(1.5, PI, round.abs())), way.y, way.with_y(0.).length().max(0.4));
            aim = aim.lerp(to, k);
        }
        let way = yaw + aim.x;
        from + Vec3::new(way.sin() * aim.z, aim.y, way.cos() * aim.z)
    }

    // ---------------------------------------------------------------- the thief's clock

    pub fn clock(&self, t: f32) -> f32 {
        line(&self.script.clock, t)
    }

    pub fn heist(&self, t: f32) -> Heist {
        Heist { c: self.clock(t), t, pull: eased(&self.script.pulls, t), ends: self.ends }
    }

    // ---------------------------------------------------------------- bodies

    pub fn stance(&self, who: usize, t: f32) -> Stance {
        self.posed(who, t, self.regard(who, t))
    }

    fn posed(&self, who: usize, t: f32, watch: Vec3) -> Stance {
        let b = &BUILDS[who];
        let w = self.walk(who, t);
        let own = who as f32 * 1.7;
        let mut s = Stance::new(w.at, w.yaw, watch);
        (s.phase, s.pace) = (w.gone / (0.34 * b.size) * PI, w.pace);
        let to = |x: &mut f32, y: f32, k: f32| *x += (y - *x) * k;
        let (rise, lean) = match w.gait { Gait::Sneak => (0.34, 0.06), Gait::Trot => (0.66, 0.10), Gait::Scurry => (0.14, 0.05), Gait::March => (1.0, -0.06), Gait::Thrown => (0.9, 0.), Gait::Back => (0.72, 0.08) };
        to(&mut s.rise, rise, w.pace);
        to(&mut s.lean, lean, w.pace);
        if w.gait == Gait::March { s.hop += 0.035 * b.size * s.phase.sin().abs() * w.pace; }
        if w.gait == Gait::Scurry {
            to(&mut s.stream, 1., w.pace);
            s.hop += 0.05 * b.size * s.phase.sin().abs() * w.pace;
        }
        s.nosy = 0.9 - 0.5 * w.pace * if w.gait == Gait::Scurry { 1. } else { 0.4 };
        s.lean += 0.012 * (t * 5.0 + own).sin();
        for act in &self.script.acts[who] {
            let k = act.weight(t);
            if k <= 0. { continue; }
            let (u, d) = (t - act.at, act.end - act.at);
            self.pose(who, act.what, k, u, d, t, &mut s);
        }
        // whatever is crouching leans into it
        s.lean += 0.42 * (1. - s.rise) * (1. - s.sit);
        s
    }

    #[allow(clippy::too_many_arguments)]
    fn pose(&self, who: usize, what: Do, k: f32, u: f32, d: f32, t: f32, s: &mut Stance) {
        let b = &BUILDS[who];
        let own = who as f32 * 1.7;
        let to = |x: &mut f32, y: f32| *x += (y - *x) * k;
        let pulse = |a: f32, b: f32| (PI * ((u - a) / (b - a)).clamp(0., 1.)).sin();
        let fore = Vec3::new(s.yaw.sin(), 0., s.yaw.cos());
        match what {
            Do::Heist => *s = s.mix(&self.heist(t).stance(s), k),
            Do::Low(r) => to(&mut s.rise, r),
            Do::Statue => {
                s.lids = s.lids.lerp(Vec2::ZERO, k);
                to(&mut s.wag, 0.);
                to(&mut s.back, 0.35);
                to(&mut s.mouth, 0.);
                to(&mut s.nosy, 0.);
                to(&mut s.nod, 0.10);
                s.pace *= 1. - k;
                // trying very hard
                s.roll += 0.006 * k * (t * 61.).sin();
            }
            Do::Peek => {
                s.lids = s.lids.lerp(Vec2::new(smooth(0., 0.12, u), smooth(0.34, 0.44, u)), k);
                s.cock += 0.17 * k * pulse(0., d);
            }
            Do::Beckon => {
                to(&mut s.rise, 0.72);
                s.cock += 0.10 * k * (u * 9.).sin();
                s.lean -= 0.08 * k;
            }
            Do::Shush => {
                to(&mut s.cross, 0.55);
                to(&mut s.wide, 0.25);
                s.lean += 0.10 * k;
                s.nod += 0.10 * k * (u * 8.).sin();
            }
            Do::Bump => {
                let p = pulse(0., 0.34);
                s.at += fore * 0.20 * b.size * p * k;
                s.lean += 0.42 * p * k;
                s.hop += 0.07 * b.size * pulse(0.05, 0.30) * k;
                to(&mut s.wide, 1. - smooth(0.5, 0.9, u));
                to(&mut s.back, -0.2);
                s.puff += 0.5 * k * (1. - smooth(0.2, 0.8, u));
                s.mouth = s.mouth.max(0.5 * p * k);
            }
            Do::Sneeze => {
                // ah, ah, ah...
                let wind = smooth(0., 0.75, u) * (1. - smooth(0.80, 0.86, u));
                let out = smooth(0.80, 0.86, u) * (1. - smooth(1.0, 1.35, u));
                s.nod += k * (-0.55 * wind - 0.10 * wind * (u * 15.).sin() + 0.55 * out);
                s.lean += k * (-0.22 * wind + 0.45 * out);
                s.lids *= 1. - k * (0.75 * wind).max(out);
                s.mouth = s.mouth.max(k * (0.55 * wind).max(0.9 * out));
                s.hop += 0.12 * b.size * pulse(0.82, 1.06) * k;
                s.puff += k * 0.9 * smooth(0.80, 0.86, u) * (1. - smooth(1.1, 1.8, u));
                s.wide += k * smooth(1.25, 1.4, u) * (1. - smooth(1.8, 2.2, u));
            }
            Do::Carry => s.lean -= 0.05 * k,
            Do::Offer => {
                to(&mut s.rise, 1.);
                to(&mut s.cross, -0.9);
                to(&mut s.wide, 0.25);
                to(&mut s.back, 0.25);
                to(&mut s.stretch, 1.);
                s.hop += 0.03 * b.size * (t * 7. + own).sin().abs() * k;
                s.cock += 0.14 * k * (t * 1.7 + own).sin();
            }
            Do::Aloft => {
                to(&mut s.rise, 1.);
                s.lean -= 0.04 * k;
            }
            Do::Stoop => {
                let p = smooth(0., 0.35, u) * (1. - smooth(d - 0.35, d, u));
                s.rise += (0.10 - s.rise) * p * k;
                s.lean += 0.30 * p * k;
                s.nod += 0.25 * p * k;
            }
            Do::Beg => {
                to(&mut s.rise, 0.96);
                to(&mut s.cross, -1.);
                to(&mut s.wide, 0.30);
                to(&mut s.back, 0.45);
                s.cock += 0.20 * k * (t * 1.5 + own).sin();
                s.hop += 0.025 * b.size * (t * 8. + own).sin().abs() * k;
            }
            Do::Wave => {
                to(&mut s.rise, 1.);
                to(&mut s.mouth, 0.35);
                s.roll += 0.06 * k * (t * 6.).sin();
                s.hop += 0.06 * b.size * (t * 6.).sin().abs() * k * (1. - s.sit);
            }
            Do::Cheer => {
                let beat = (t * 7.5 + own).sin().abs();
                to(&mut s.rise, 1.);
                s.hop += 0.30 * b.size * beat * k;
                s.lean -= 0.10 * k;
                to(&mut s.mouth, 0.55 + 0.35 * beat);
                to(&mut s.cross, -0.3);
                s.cock += 0.12 * k * (t * 3.7 + own).sin();
            }
            Do::Jolt => {
                s.hop += 0.40 * b.size * pulse(0., 0.34) * k;
                to(&mut s.rise, 1.);
                to(&mut s.wide, 1. - smooth(0.6, 1.1, u));
                to(&mut s.back, -0.25);
                s.puff += k * (1. - smooth(0.5, 1.2, u));
                s.mouth = s.mouth.max(0.85 * k * (1. - smooth(0.3, 0.7, u)));
                s.lean -= 0.12 * k;
            }
            Do::Tug(_) => {
                let p = eased(&self.script.pulls, t - 0.05 * who as f32);
                to(&mut s.rise, 0.80);
                s.lean += k * (-0.26 - 0.24 * p);
                s.at -= fore * 0.10 * p * k;
                s.roll += 0.06 * k * (t * 9. + own).sin();
                to(&mut s.cross, 0.9);
                s.lids *= 1. - k * (0.35 + 0.35 * p.max(0.));
                to(&mut s.back, 0.8);
                to(&mut s.mouth, 0.16 + 0.10 * (t * 7. + own).sin());
                s.cock += 0.13 * k * (t * 2.3 + own).sin();
                // feet going and getting nowhere, when he has the better of them
                let slip = k * smooth(0.2, 0.8, -p);
                if slip > 0. { (s.phase, s.pace) = (t * 22. + own, s.pace.max(0.8 * slip)); }
            }
            Do::Haul(_) => {
                let p = eased(&self.script.pulls, t - 0.05 * who as f32);
                to(&mut s.rise, 0.86);
                to(&mut s.nosy, 0.25);
                s.lean += k * (0.20 + 0.22 * p);
                s.at += fore * 0.12 * p * k;
                s.roll += 0.07 * k * (t * 8. + own).sin();
                to(&mut s.cross, 0.85);
                to(&mut s.nod, -0.16);
                s.lids *= 1. - k * (0.25 + 0.55 * p.max(0.));
                to(&mut s.back, 0.8);
                to(&mut s.mouth, 0.22 + 0.30 * p.max(0.));
                // little legs going as fast as they can
                let go = k * (0.55 + 0.45 * smooth(-0.1, 0.6, -p));
                (s.phase, s.pace) = (t * 17. + own, s.pace.max(0.75 * go));
            }
            Do::Tumble => {
                let fly = smooth(0., 0.14, u);
                let up = smooth(d - 0.55, d - 0.1, u);
                s.hop += 0.45 * b.size * pulse(0., 0.42) * k;
                s.sit += k * smooth(0.16, 0.40, u) * (1. - up);
                s.lean += k * fly * (1. - up) * (-0.85 + 0.55 * smooth(0.42, 0.8, u));
                to(&mut s.rise, 0.80);
                s.wide += k * (1. - smooth(0.5, 0.9, u));
                s.puff += 0.6 * k * (1. - smooth(0.3, 1.0, u));
                // and then the world goes round
                let giddy = smooth(0.45, 0.7, u) * (1. - up);
                s.cock += 0.22 * giddy * k * (u * 6.5 + own).sin();
                s.nod += 0.12 * giddy * k * (u * 6.5 + own).cos();
                s.lids *= 1. - 0.45 * giddy * k;
                s.mouth = s.mouth.max(k * 0.8 * (1. - smooth(0.3, 0.6, u)));
            }
            Do::Giggle => {
                s.lids *= 1. - 0.62 * k;
                s.hop += 0.03 * b.size * (t * 19. + own).sin().abs() * k;
                s.nod += 0.10 * k * (t * 19. + own).sin();
                to(&mut s.cross, -0.5);
            }
            Do::Belly => {
                s.lean -= 0.16 * k;
                s.lids *= 1. - 0.5 * k;
                to(&mut s.cross, -0.4);
                s.roll += 0.05 * k * (t * 2.2 + own).sin();
            }
            Do::Nod => s.nod += 0.20 * k * (u * 10.).sin(),
            Do::Droop => {
                to(&mut s.cross, -1.);
                to(&mut s.back, 0.9);
                to(&mut s.wag, 0.);
                to(&mut s.rise, 0.72);
                s.nod += 0.22 * k;
                s.lids *= 1. - 0.25 * k;
            }
            Do::Ride(on) => {
                let seat = Bones::new(&self.stance(on, t), &BUILDS[on]);
                s.at = s.at.lerp(seat.on(0., 1.40, -0.34), k);
                s.yaw = swing(s.yaw, heading(seat.ahead), k);
                s.sit += (0.9 - s.sit) * k;
                s.pace *= 1. - k;
                to(&mut s.rise, 1.);
                s.lean += 0.14 * k;
                to(&mut s.stream, 0.);
            }
            Do::Fish => {
                let heave = eased(&self.script.rod[0], t);
                to(&mut s.rise, 1.);
                s.lean += k * (0.12 - 0.34 * smooth(0.9, 1.6, heave));
                s.cross += 0.35 * k;
                s.wag += 0.5 * k;
            }
            Do::Pole => {}
            Do::Roast => {
                to(&mut s.rise, 0.92);
                s.lean += 0.12 * k;
                s.back += 0.25 * k;
                s.crane += 0.5 * k;
            }
            Do::Puff => {
                let puff = (u * 11.).sin().max(0.);
                s.mouth = s.mouth.max(0.40 * puff * k);
                s.nod += 0.12 * puff * k;
                s.lean += 0.06 * puff * k;
                to(&mut s.wide, 0.7);
            }
            Do::Porter => {
                to(&mut s.nosy, 0.25);
                to(&mut s.rise, 1.);
                s.lids *= 1. - 0.15 * k;
                to(&mut s.cross, -0.2);
                to(&mut s.nod, -0.05);
            }
            Do::Gnaw => {
                let bite = (u * 15.).sin();
                to(&mut s.nosy, 0.15);
                s.nod += k * (0.04 + 0.05 * bite);
                to(&mut s.mouth, 0.30 + 0.25 * bite);
                s.lids *= 1. - 0.30 * k;
                to(&mut s.cross, -0.2);
            }
            Do::Munch => {
                let bite = (u * 15. + own).sin();
                to(&mut s.mouth, 0.22 + 0.22 * bite);
                s.nod += 0.05 * bite * k;
                s.lids *= 1. - 0.55 * k;
                to(&mut s.cross, -0.5);
            }
            Do::Clutch => {
                to(&mut s.rise, 0.95);
                s.lean -= 0.07 * k;
                to(&mut s.cross, -0.45);
                s.roll += 0.05 * k * (t * 4.3).sin();
            }
            Do::Hat => {
                // it waits a moment, then tries to see what it's wearing
                to(&mut s.wide, 1. - 0.4 * smooth(0.6, 1.2, u));
                to(&mut s.nosy, 0.1);
                s.cock += 0.16 * k * (u * 4.).sin() * smooth(0.7, 1.0, u);
                to(&mut s.cross, -0.4);
            }
            Do::Point => {
                to(&mut s.rise, 1.);
                s.hop += 0.06 * b.size * (t * 9.).sin().abs() * k * (1. - s.sit);
                to(&mut s.mouth, 0.45);
                to(&mut s.wide, 0.3);
            }
        }
    }

    pub fn bones(&self, who: usize, t: f32) -> Bones {
        Bones::new(&self.stance(who, t), &BUILDS[who])
    }

    /// The same, but for where it's looking. That may well be at something that depends on where the rest of it is.
    fn trunk(&self, who: usize, t: f32) -> Bones {
        Bones::new(&self.posed(who, t, Vec3::Y), &BUILDS[who])
    }

    /// Where one has another by the tail.
    fn hold(&self, leader: usize, by: usize, t: f32) -> Vec3 {
        let (l, g) = (self.walk(leader, t), self.walk(by, t));
        let (sl, sg) = (BUILDS[leader].size, BUILDS[by].size);
        let to = (l.at - g.at).with_y(0.).normalize_or(Vec3::X);
        let rump = l.at + Vec3::Y * 0.50 * sl - to * 0.35 * sl;
        let paws = if by >= BIG { g.at + Vec3::Y * 1.46 * sg + to * 0.10 * sg } else { g.at + Vec3::Y * 1.05 * sg + to * 0.72 * sg };
        let p = eased(&self.script.pulls, t - 0.05 * by as f32);
        rump + (paws - to * 0.10 * p - rump).clamp_length_max(1.55 * sl)
    }

    fn held_tail(&self, who: usize, t: f32) -> Option<(Vec3, f32, f32)> {
        (0..FAMILY).find_map(|by| {
            let act = self.script.acts[by].iter().find(|a| matches!(a.what, Do::Tug(on) | Do::Haul(on) if on == who) && a.weight(t) > 0.)?;
            Some((self.hold(who, by, t), 0.6 + 0.4 * eased(&self.script.pulls, t).abs(), act.weight(t)))
        })
    }

    // ---------------------------------------------------------------- hands

    pub fn paws(&self, who: usize, o: &Bones, t: f32) -> [Paw; 2] {
        let mut hands = [o.tuck(1., t + who as f32), o.tuck(-1., t + who as f32)];
        // on the move the forepaws swing with the stride
        let w = self.walk(who, t);
        if w.pace > 0. {
            let phase = w.gone / (0.34 * o.build.size) * PI;
            for (i, side) in [1f32, -1.].into_iter().enumerate() {
                let (low, far) = match w.gait { Gait::Scurry => (0.62, 0.34), Gait::Sneak => (0.86, 0.20), _ => (0.90, 0.16) };
                let swing = (phase + if i == 0 { PI } else { 0. }).cos();
                let rot = facing(o.way(0., -0.75, 0.75), o.ahead * 0.6 + Vec3::Y * 0.6);
                hands[i].mix(Paw { at: o.on(side * 0.24, low + 0.10 * swing.max(0.), 0.46 - far * swing), rot, curl: 0.25 }, w.pace * 0.85);
            }
        }
        for grip in 0..5 {
            for act in self.script.acts[who].iter().filter(|a| a.what.grip() == grip) {
                let k = act.weight(t);
                if k <= 0. { continue; }
                let (u, d) = (t - act.at, act.end - act.at);
                if let Some(to) = self.reach(who, act.what, u, d, t, o) {
                    for (hand, to) in hands.iter_mut().zip(to) {
                        if let Some(to) = to { hand.mix(to, k); }
                    }
                }
            }
        }
        // they come down on the ground, not into it
        for p in &mut hands {
            let palm = p.at + p.rot * (super::rig::GRASP * o.build.paw);
            p.at.y += (GROUND + 0.04 - palm.y.min(p.at.y)).max(0.);
        }
        hands
    }

    /// Both hands round something, palms in.
    fn cup(o: &Bones, at: Vec3, half: f32, up: f32) -> [Option<Paw>; 2] {
        [1f32, -1.].map(|s| {
            let rot = facing(o.way(-0.25 * s, up, 0.9), o.left * s + Vec3::Y * 0.25);
            Some(Paw { at: o.grasp(at + o.left * s * half, rot), rot, curl: 0.35 })
        })
    }

    fn reach(&self, who: usize, what: Do, u: f32, d: f32, t: f32, o: &Bones) -> Option<[Option<Paw>; 2]> {
        let own = who as f32 * 1.7;
        let size = o.build.size;
        let paw = |at: Vec3, rot: Quat, curl: f32| Some(Paw { at, rot, curl });
        // fingers up and the palm to whoever it's for
        let raised = |s: f32, x: f32, y: f32, z: f32, tip: f32| paw(o.on(s * x, y, z), facing(o.way(s * tip, 1., 0.05), -o.ahead), 0.05);
        let both = |f: &dyn Fn(f32) -> Option<Paw>| Some([f(1.), f(-1.)]);
        match what {
            Do::Heist => Some(self.heist(t).paws(o).map(Some)),
            Do::Statue | Do::Stoop => {
                let p = if what == Do::Stoop { smooth(0., 0.35, u) * (1. - smooth(d - 0.35, d, u)) } else { 0. };
                both(&|s| { let mut h = o.tuck(s, t); h.at = h.at.lerp(o.on(s * 0.20, 0.62, 0.85), p); Some(h) })
            }
            Do::Beckon => {
                // come on, come on
                let wave = (u * 9.).sin();
                let back = o.way(0., 0., -1.);
                Some([raised(1., 0.55, 1.62, 0.20, 0.3).map(|mut p| {
                    p.rot = facing(Vec3::Y * (0.75 - 0.5 * wave) + back * (0.45 * wave) + o.left * 0.25, o.ahead);
                    p.curl = 0.25 + 0.25 * wave;
                    p
                }), None])
            }
            Do::Shush => {
                let rot = facing(o.face * Vec3::new(0.15, 1., 0.05), o.face * Vec3::new(-0.6, 0., 0.8));
                Some([None, paw(o.nose() - rot * Vec3::new(0., 0., 0.30) * o.build.paw + o.face * Vec3::Z * 0.03, rot, 0.55)])
            }
            Do::Bump | Do::Jolt | Do::Tumble => {
                // up they go; after a tumble they come down to prop it
                let down = if what == Do::Tumble { smooth(0.32, 0.72, u) } else { 0. };
                let flap = 0.18 * (t * 30. + own).sin() * (1. - down);
                both(&|s| {
                    let mut p = raised(s, 0.62, 1.85 + flap, 0.35, 0.5)?;
                    let rot = facing(o.way(s * 0.4, -0.35, 0.3), Vec3::Y);
                    p.mix(Paw { at: o.on(s * 0.52, 0.30, 0.10), rot, curl: 0.1 }, down);
                    Some(p)
                })
            }
            Do::Carry => Some(Self::cup(o, o.on(0., 1.02, 0.66), 0.10 * size, 0.35)),
            Do::Offer => Some(Self::cup(o, o.on(0., 1.50, 0.95), 0.10 * size, 0.65)),
            Do::Aloft => Some(Self::cup(o, o.on(0., 2.42, 0.18), 0.14 * size, 1.4)),
            Do::Beg => both(&|s| {
                let wring = 0.03 * (t * 8. + own).sin();
                paw(o.on(s * 0.085, 1.20 + wring * s, 0.56), facing(o.way(-0.15 * s, 1., 0.55), o.left * s), 0.25)
            }),
            Do::Wave => Some([None, raised(-1., 0.58, 1.98, 0.30, 0.45 * (t * 11.).sin())]),
            Do::Cheer => both(&|s| raised(s, 0.52, 2.05 + 0.12 * (t * 7.5 + own).sin(), 0.22, 0.25 + 0.2 * (t * 15.).sin())),
            Do::Tug(on) => {
                let at = self.hold(on, who, t);
                let along = (self.walk(on, t).at - self.walk(who, t).at).with_y(0.).normalize_or(Vec3::X);
                both(&|s| {
                    let rot = facing(along + Vec3::Y * 0.10 - o.left * s * 0.25, Vec3::Y * 0.5 + o.left * s);
                    paw(o.grasp(at + along * 0.10 * s * size, rot), rot, 0.62)
                })
            }
            Do::Haul(on) => {
                // over the left shoulder, one paw above the other
                let at = self.hold(on, who, t);
                both(&|s| {
                    let rot = facing(o.way(0.25 * s, 0.75, -0.55), o.ahead * 0.8 + o.left * 0.3);
                    paw(o.grasp(at + o.way(0.10, -0.03 - 0.05 * s, 0.16) * size, rot), rot, 0.7)
                })
            }
            Do::Giggle => both(&|s| {
                let rot = facing(o.face * Vec3::new(-0.55 * s, 0.75, 0.2), o.face * Vec3::new(0.25 * s, 0., 1.));
                paw(o.mouth() + o.face * Vec3::new(0.16 * s, -0.20, 0.14) * size, rot, 0.25)
            }),
            Do::Belly => both(&|s| {
                let rub = (t * 4. + own).sin() * 0.05;
                paw(o.on(s * 0.33, 0.86 + rub * s, 0.50), facing(o.way(-s, 0.10, 0.25), o.ahead + Vec3::Y * 0.2), 0.15)
            }),
            Do::Droop => both(&|s| paw(o.on(s * 0.30, 0.66, 0.34), facing(o.way(0.1 * s, -1., 0.15), o.ahead), 0.2)),
            Do::Ride(on) => {
                // hanging on by the ears
                let seat = self.bones(on, t);
                both(&|s| {
                    let rot = facing(o.way(0., -0.55, 0.85), Vec3::Y + o.left * s * 0.3);
                    paw(o.grasp(seat.head.transform_point3(Vec3::new(s * 0.20, 0.30, -0.02)), rot), rot, 0.5)
                })
            }
            Do::Pole => {
                let pole = self.pole(who, o, t);
                let (grip, way) = (pole.w_axis.truncate(), pole.y_axis.truncate().normalize());
                let rot = facing(o.ahead * 0.7 - o.left * 0.5, way * 0.3 + o.left);
                Some([paw(o.grasp(grip, rot), rot, 0.75), None])
            }
            Do::Roast => None,
            Do::Fish => {
                let pole = self.pole(who, o, t);
                let (grip, way) = (pole.w_axis.truncate(), pole.y_axis.truncate().normalize());
                both(&|s| {
                    let rot = facing(way * 0.45 + o.ahead * 0.6 - o.left * s * 0.5, o.left * s + Vec3::Y * 0.5);
                    paw(o.grasp(grip + way * size * if s > 0. { 0.20 } else { -0.02 }, rot), rot, 0.7)
                })
            }
            Do::Porter | Do::Hat => {
                let top = o.head.transform_point3(Vec3::Y * 0.36);
                both(&|s| paw(top + o.left * s * 0.24 * size - Vec3::Y * 0.14 * size, facing(o.way(-0.1 * s, 1., 0.1), -o.ahead * 0.3 + o.left * s), 0.3))
            }
            Do::Gnaw | Do::Munch => both(&|s| {
                let rot = facing(o.face * Vec3::new(-0.25 * s, 0.35, 0.8), o.face * Vec3::new(s, 0.2, 0.));
                paw(o.mouth() + o.face * Vec3::new(0.13 * s, -0.10, 0.02) * size - rot * Vec3::Z * 0.10, rot, 0.45)
            }),
            Do::Clutch => both(&|s| {
                paw(o.on(s * 0.30, 1.02 + 0.10 * s, 0.66), facing(o.way(-0.85 * s, 0.15, 0.55), o.ahead * 0.7 + o.left * s * 0.5), 0.4)
            }),
            Do::Point => {
                let to = self.rest.0 - o.on(-0.27, 1.34, 0.08);
                let way = to.normalize();
                let rot = facing(way, Vec3::Y);
                Some([None, paw(o.on(-0.27, 1.45, 0.08) + way * 1.0 * size, rot, 0.35)])
            }
            _ => None,
        }
    }

    pub fn figure(&self, who: usize, t: f32) -> Figure {
        let s = self.stance(who, t);
        let o = Bones::new(&s, &BUILDS[who]);
        o.figure(&s, self.paws(who, &o, t), self.held_tail(who, t), t)
    }

    // ---------------------------------------------------------------- the rod, the line and the fork

    /// A stick in somebody's paws: its foot at the grip and y along it.
    fn pole(&self, who: usize, o: &Bones, t: f32) -> Mat4 {
        let (grip, way) = if self.script.rod[0].is_empty() {
            // upright by its side, or over the stones and into the edge of the flames
            let k = self.script.acts[who].iter().filter(|a| a.what == Do::Roast).map(|a| a.weight(t)).fold(0., f32::max);
            let grip = o.on(0.42 - 0.12 * k, 0.96, 0.62);
            let flames = Vec3::new(-1.35, 0.46 + 0.03 * (t * 3.).sin(), 0.92 + 0.03 * (t * 2.3).cos());
            (grip, o.way(0.10, 0.97, 0.28).normalize().lerp((flames - grip).normalize(), k))
        } else {
            let up = eased(&self.script.rod[0], t);
            (o.on(0., 1.05, 0.72), o.way(0., up.sin(), up.cos()))
        };
        let y = way.normalize();
        let x = y.cross(o.ahead + Vec3::Y * 0.01).normalize_or(o.left);
        Mat4::from_cols(x.extend(0.), y.extend(0.), x.cross(y).extend(0.), grip.extend(1.))
    }

    /// The end of the rod.
    pub fn tip(&self, t: f32) -> Vec3 {
        self.pole(PA, &self.trunk(PA, t), t).transform_point3(Vec3::Y * super::swag::ROD)
    }

    pub fn hook(&self, t: f32) -> Vec3 {
        let [_, out, there, sway] = [0, 1, 2, 3].map(|i| eased(&self.script.rod[i], t));
        let hang = Vec3::new(sway * (t * 3.1).sin(), -(1. - 0.25 * sway * sway).max(0.3), sway * 0.55 * (t * 2.3).cos());
        let free = self.tip(t) + hang * out;
        let pan = self.ends[0] + Vec3::Y * (0.03 + 0.02 * (t * 12.).sin());
        free.lerp(pan, there) + Vec3::Y * 0.5 * (PI * there).sin()
    }

    /// The line, as a curve from the rod to the hook, until it burns.
    pub fn string(&self, t: f32) -> Option<Mat3> {
        if self.script.rod[0].is_empty() { return None; }
        let (a, b) = (self.tip(t), self.hook(t));
        let gone = smooth(self.script.snap, self.script.snap + 0.35, t);
        let b = b.lerp(a - Vec3::Y * 0.22, gone);
        let slack = eased(&self.script.rod[2], t) * 0.35;
        Some(Mat3::from_cols(a, (a + b) * 0.5 - Vec3::Y * slack, b))
    }

    // ---------------------------------------------------------------- the rasher

    fn lay(&self, m: Meat, t: f32) -> (Vec3, Quat, Vec3, Vec2) {
        let along = |x: Vec3, up: Vec3| { let x = x.normalize_or(Vec3::X); let y = (up - x * up.dot(x)).normalize_or(Vec3::Y); Quat::from_mat3(&Mat3::from_cols(x, y, x.cross(y))) };
        // hung by one end with its face to the lens
        let hung = |top: Vec3, lean: Vec3| {
            let x = (Vec3::NEG_Y + lean).normalize();
            (top + x * (self.half - 0.07), along(x, Vec3::new(0.12, 0.2, 0.96)), Vec3::ONE, Vec2::new(0.03, 0.05))
        };
        match m {
            Meat::Pan | Meat::Gone => (self.rest.0, self.rest.1, Vec3::ONE, Vec2::ZERO),
            Meat::Heist => { let s = self.heist(t).rasher(); (s.at, s.rot, s.size, s.sag) }
            Meat::Hook => {
                let e = 0.04;
                let drift = (self.hook(t) - self.hook(t - e)) / e;
                hung(self.hook(t) + Vec3::Y * 0.02, (-drift * 0.10).clamp_length_max(0.5))
            }
            Meat::Fist => {
                let h = self.hand(t, Vec3::new(-0.92, 1.1, 0.4)).map_or(heist::HIS, |h| h.at);
                hung(h - Vec3::new(0.02, 0.06, -0.06), Vec3::new(0.10 * (t * 2.9).sin(), 0., 0.06))
            }
            Meat::Paws(who) => {
                let o = self.bones(who, t);
                let p = self.paws(who, &o, t).map(|p| p.at + p.rot * (super::rig::GRASP * o.build.paw));
                ((p[0] + p[1]) * 0.5, along(o.left, o.ahead * 0.9 + Vec3::Y * 0.5), Vec3::ONE, Vec2::new(-0.10, 0.))
            }
            Meat::Hug(who) => {
                let o = self.bones(who, t);
                (o.on(0.02, 1.16, 0.50) + Vec3::Y * 0.06, along(o.way(0.22, 1., 0.05), o.ahead), Vec3::ONE, Vec2::new(-0.03, 0.06))
            }
            Meat::Hat(who) => {
                let o = self.bones(who, t);
                let top = o.head.transform_point3(Vec3::Y * 0.40);
                (top + Vec3::Y * 0.02, along(o.face * Vec3::X, o.face * Vec3::Y), Vec3::ONE, Vec2::new(-0.30, 0.))
            }
            Meat::Heads(a, b) => {
                let [a, b] = [a, b].map(|i| self.bones(i, t).head.transform_point3(Vec3::Y * 0.41));
                ((a + b) * 0.5 + Vec3::Y * 0.03, along(a - b, Vec3::Y), Vec3::ONE, Vec2::new(0.03 + 0.015 * (t * 9.).sin(), 0.))
            }
            Meat::Mouths(a, b) => {
                let [a, b] = [a, b].map(|i| self.bones(i, t).mouth());
                ((a + b) * 0.5, along(b - a, Vec3::new(0., 0.35, 0.94)), Vec3::ONE, Vec2::new(0.03, 0.))
            }
            Meat::Mouth(who) => {
                let o = self.bones(who, t);
                (o.mouth(), along(o.left, Vec3::Y), Vec3::ONE, Vec2::ZERO)
            }
        }
    }

    /// How much of its length is left, from the middle out, once two of them have started on it.
    pub fn left(&self, t: f32) -> f32 {
        let (a, b) = self.script.gnaw;
        if b <= a { 1. } else { 1. - 0.68 * ((t - a) / (b - a)).clamp(0., 1.) }
    }

    /// The marshmallow.
    pub fn mallow(&self, t: f32) -> Vec3 {
        self.pole(PA, &self.trunk(PA, t), t).transform_point3(Vec3::Y * super::swag::FORK)
    }

    /// How far out of the light whoever has the rasher is.
    pub fn dusk(&self, t: f32) -> f32 {
        let out = |who: usize| super::swag::dusk(self.walk(who, t).at);
        match self.script.meat.iter().rfind(|h| h.at <= t).map(|h| h.to) {
            Some(Meat::Paws(w) | Meat::Hug(w) | Meat::Hat(w) | Meat::Mouth(w)) => out(w),
            Some(Meat::Heads(a, b)) => out(a).min(out(b)),
            _ => 0.,
        }
    }

    /// The rasher, if it's anywhere but the pan and can be seen.
    pub fn rasher(&self, t: f32) -> Option<Slice> {
        let hops = &self.script.meat;
        let i = hops.iter().rposition(|h| h.at <= t)?;
        if self.dusk(t) >= 1. { return None; }
        let h = hops[i];
        let u = if h.dur > 0. { ((t - h.at) / h.dur).min(1.) } else { 1. };
        if u >= 1. && matches!(h.to, Meat::Pan | Meat::Gone) { return None; }
        let from = if i == 0 { Meat::Pan } else { hops[i - 1].to };
        // eaten where it is
        if h.to == Meat::Gone {
            let (at, rot, size, sag) = self.lay(from, t);
            return Some(Slice { at, rot, size: size * (1. - 0.8 * u), sag });
        }
        let (at, rot, size, sag) = self.lay(h.to, t);
        if u >= 1. { return Some(Slice { at, rot, size, sag }); }
        // it leaves from where it was let go, and lands wherever its new owner is by then
        let (at0, rot0, size0, sag0) = self.lay(from, h.at);
        let k = if h.arc > 0. { u } else { smooth(0., 1., u) };
        let over = Quat::from_axis_angle(Vec3::new(0.2, 0.1, 1.).normalize(), TAU * h.spin * k);
        Some(Slice {
            at: at0.lerp(at, k) + Vec3::Y * 4. * h.arc * u * (1. - u),
            rot: over * rot0.slerp(rot, smooth(0., 1., u)),
            size: size0.lerp(size, k),
            sag: sag0.lerp(sag, k) + Vec2::X * 0.12 * (u * 20.).sin() * h.spin.min(1.) * (1. - u),
        })
    }

    /// Whether it's back in the pan, or was never out of it.
    pub fn home(&self, t: f32) -> bool {
        self.script.meat.iter().rfind(|h| h.at <= t).is_none_or(|h| h.to == Meat::Pan && t >= h.at + h.dur)
    }

    pub fn gone(&self, t: f32) -> bool {
        self.script.meat.iter().rfind(|h| h.at <= t).is_some_and(|h| h.to == Meat::Gone && t >= h.at + h.dur)
    }

    // ---------------------------------------------------------------- what they brought

    fn stand(&self, kind: Kind, p: Place, t: f32) -> (Mat4, f32) {
        match p {
            Place::Paws(who) => {
                let o = self.trunk(who, t);
                let low = GROUND + if kind.long() { 0.05 } else { kind.foot() };
                let p = self.paws(who, &o, t).map(|p| p.at + p.rot * (super::rig::GRASP * o.build.paw));
                let rot = Quat::from_rotation_y(heading(o.ahead)) * Quat::from_rotation_z(0.12 * (t * 2.3).sin());
                let at = (p[0] + p[1]) * 0.5;
                (Mat4::from_rotation_translation(rot, at.with_y(at.y.max(low))), 1.)
            }
            Place::Rod(who) | Place::Fork(who) => (self.pole(who, &self.trunk(who, t), t), 1.),
            Place::Fist => {
                let h = self.hand(t, Vec3::new(0.92, 1.1, 0.4)).map_or(self.lips, |h| h.at);
                (Mat4::from_rotation_translation(Quat::from_rotation_y(0.3) * Quat::from_rotation_z(0.15 * (t * 2.).sin()), h - Vec3::Y * 0.10), 1.)
            }
            Place::Ground(at, yaw) => (self.laid(kind, at, yaw), 1.),
            Place::Lips => (Mat4::from_translation(self.lips), 0.35),
            Place::Logs(side) => (Mat4::from_translation(Vec3::new(0.64 * side, -0.28, 0.64)), 1.),
            Place::Head(who) => {
                let o = self.bones(who, t);
                (o.head * Mat4::from_translation(Vec3::new(0., 0.325, -0.03)) * Mat4::from_rotation_x(-0.10), 1.)
            }
            Place::Gone => (Mat4::from_translation(Vec3::NEG_Y * 9.), 0.),
        }
    }

    /// Standing on the ground, or lying on it.
    pub fn laid(&self, kind: Kind, at: Vec3, yaw: f32) -> Mat4 {
        let lie = Quat::from_rotation_y(yaw) * if kind.long() { Quat::from_rotation_z(-PI * 0.5) } else { Quat::IDENTITY };
        Mat4::from_rotation_translation(lie, at.with_y(GROUND + if kind.long() { 0.05 } else { kind.foot() }))
    }

    pub fn props(&self, t: f32) -> Vec<Prop> {
        let mut out = Vec::new();
        // a long stick fades with whoever has it
        let pa = super::swag::dusk(self.walk(PA, t).at);
        for g in &self.script.gifts {
            let Some(i) = g.hops.iter().rposition(|h| h.at <= t) else { continue };
            let h = g.hops[i];
            let u = if h.dur > 0. { ((t - h.at) / h.dur).min(1.) } else { 1. };
            if h.to == Place::Gone && u >= 1. { continue; }
            let (m, size) = self.stand(g.kind, h.to, t);
            let (m, size) = if u < 1. && i > 0 {
                let (from, was) = self.stand(g.kind, g.hops[i - 1].to, h.at);
                let ((_, r0, p0), (_, r1, p1)) = (from.to_scale_rotation_translation(), m.to_scale_rotation_translation());
                let k = smooth(0., 1., u);
                // what goes is used up where it is
                let p1 = if h.to == Place::Gone { p0 } else { p1 };
                let over = Quat::from_axis_angle(Vec3::new(1., 0.2, 0.3).normalize(), TAU * h.spin * u);
                (Mat4::from_rotation_translation(over * r0.slerp(r1, k), p0.lerp(p1, if h.arc > 0. { u } else { k }) + Vec3::Y * 4. * h.arc * u * (1. - u)), was + (size - was) * k)
            } else { (m, size) };
            out.push(Prop { kind: g.kind, model: m * Mat4::from_scale(Vec3::splat(size * g.kind.size())), toast: eased(&self.script.toast, t), bend: None, dim: if matches!(h.to, Place::Rod(_) | Place::Fork(_)) { pa } else { super::swag::dusk(m.w_axis.truncate()) } });
        }
        if let Some(bend) = self.string(t) {
            out.push(Prop { kind: Kind::Line, model: Mat4::IDENTITY, toast: 0., bend: Some(bend), dim: pa });
        }
        out
    }

    // ---------------------------------------------------------------- the fire

    fn task(&self, t: f32) -> Option<&Task> {
        self.script.tasks.iter().find(|k| k.at <= t && t < k.end)
    }

    pub fn side(&self, t: f32) -> f32 {
        self.script.tasks.iter().rfind(|k| k.at <= t + 0.05).map_or(-1., |k| k.side)
    }

    pub fn hand(&self, t: f32, side: Vec3) -> Option<Hand> {
        let task = self.task(t)?;
        if task.keys.is_empty() { return Some(self.heist(t).hand(side)); }
        let find = |s: Spot| match s {
            Spot::Side => side,
            Spot::At(v) => v,
            Spot::Lips => self.lips + Vec3::new(0.34 * task.side, -0.16, 0.16),
            Spot::Rasher => self.ends[1] + Vec3::new(0.02, 0.10, 0.06),
            Spot::Gift(i) => {
                // wherever it is when the hand closes on it
                let g = &self.script.gifts[i];
                let Some(h) = g.hops.iter().position(|h| h.to == Place::Fist).filter(|&h| h > 0) else { return self.lips };
                self.stand(g.kind, g.hops[h - 1].to, g.hops[h].at).0.w_axis.truncate() + Vec3::Y * 0.10
            }
        };
        let keys = &task.keys;
        let i = keys.iter().rposition(|k| k.0 <= t).unwrap_or(0).min(keys.len() - 2);
        let ((t0, a, g0), (t1, b, g1)) = (keys[i], keys[i + 1]);
        let u = ((t - t0) / (t1 - t0)).clamp(0., 1.);
        let (p, q) = (find(a), find(b));
        let far = p.distance(q);
        // round the front of him, not through him
        let round = Vec3::new(0.16 * task.side, 0.10, 0.22) * far.min(1.4) * (PI * u).sin();
        let at = p.lerp(q, ease_io(u)) + round + Vec3::Y * 0.012 * (t * 5.).sin();
        let home = |s: Spot| matches!(s, Spot::Side);
        let ext = match (home(a), home(b)) {
            (true, true) => 0.,
            (true, false) => smooth(0., 0.45, u),
            (false, true) => 1. - smooth(0.55, 1., u),
            _ => 1.,
        };
        let way = at - side;
        let via = side + way * 0.5 + Vec3::new(0.30 * task.side, -0.10, 0.34) * smooth(0.2, 1.2, way.length());
        Some(Hand { at, ext, grip: g0 + (g1 - g0) * smooth(0.75, 1., u), via: Some(via) })
    }

    pub fn value(&self, which: &[(f32, f32)], t: f32) -> f32 {
        eased(which, t)
    }

    /// Find what the camera has to take in for each part of the story: as far out as any of them goes, in every direction.
    pub fn frame(&mut self) {
        let times = &self.script.stage;
        let shots = times.iter().enumerate().map(|(i, &at)| {
            let (a, b) = (at + if i == 0 { 0. } else { 0.5 }, times.get(i + 1).map_or(self.script.end - 2.4, |b| b + 1.2));
            let n = ((b - a) / 0.34).ceil().max(1.);
            let mut far = [(f32::MIN, Vec3::ZERO); 26];
            let mut see = |p: Vec3| for (i, far) in far.iter_mut().enumerate() {
                let i = i + usize::from(i >= 13);
                let d = p.dot(Vec3::new((i % 3) as f32 - 1., (i / 3 % 3) as f32 - 1., (i / 9) as f32 - 1.).normalize());
                if d > far.0 { *far = (d, p); }
            };
            // he keeps his place in it, stones and all
            for p in [Vec3::new(0., 2.25, 0.), Vec3::new(1.5, GROUND, 1.7), Vec3::new(2.2, GROUND, 0.9), Vec3::new(-1.9, GROUND, 1.2)] { see(p); }
            for j in 0..=n as usize {
                let t = a + (b - a) * j as f32 / n;
                // whoever has gone into the dark has left the picture
                for who in (0..FAMILY).filter(|&who| super::swag::dusk(self.walk(who, t).at) < 0.10) {
                    let f = self.figure(who, t);
                    for p in [f.head.transform_point3(Vec3::Y * 0.42), f.feet[0].w_axis.truncate(), f.feet[1].w_axis.truncate(), f.tail.z_axis, f.tail.y_axis] { see(p); }
                    if who == PA && !self.script.rod[0].is_empty() { see(self.tip(t)); see(self.hook(t)); }
                }
            }
            (at, far.map(|f| f.1))
        }).collect();
        self.shots = shots;
    }
}
