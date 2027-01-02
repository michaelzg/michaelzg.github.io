//! A family of raccoons comes for the bacon. What they try, what they've brought to help, whether it works and what they do
//! about it afterward are rolled anew each time. See `thief/script.rs` for the screenplay, `play.rs` for the acting and `rig.rs`
//! for what a raccoon is made of.
//!
//! Like `hiker.rs`, everything is a function of the time since it began. A tap that jogs the pan before anyone has the bacon
//! sends them all running: the script is torn up, each of them bolts from where it stands, and the two poses are mixed.

use glam::{Mat4, Vec2, Vec3};

use crate::face::Mood;
use crate::guest::{Cue, Hand, Look, Slice, GROUND};
use crate::{smooth, Rng};

mod heist;
mod play;
mod rig;
mod script;
pub mod swag;
#[cfg(test)]
mod tests;

use play::{Beat, Gait, Gaze, Gift, Hop, Place, Play, FAMILY, PA};
pub use rig::Figure;
use rig::SIZE;
use script::{Fate, Plan, Roll, FATES, GIFTS, PLANS, SHELF};
use swag::{Kind, Prop};

/// How big a grown one is, for the pen.
pub const GROWN: f32 = SIZE;
/// Feet below this are on the ground.
pub const FLOOR: f32 = GROUND + 0.35;

/// How far from its ends a rasher is held.
const INSET: f32 = 0.07;

/// What the family, and the clearing, remember from one raid to the next.
#[derive(Default)]
pub struct Memory {
    last: Option<Plan>,
    /// How many times running they've had the bacon, or, under nothing, gone without.
    streak: i32,
    gifts: Vec<Kind>,
    /// What he has been given and kept, by the place where he put it.
    pub kept: Vec<(usize, Kind, Mat4)>,
}

impl Memory {
    fn roll(&mut self, rng: &mut Rng) -> Roll {
        let pick = |rng: &mut Rng, n: usize| (rng.next() * n as f32) as usize % n;
        // They get it about half the time, so there's no telling. Never the same plan twice running, never three
        // disappointments, and three breakfasts in a row are enough for anybody.
        let (owed, full) = (self.streak <= -2, self.streak >= 3);
        let plans: Vec<Plan> = PLANS.into_iter().filter(|&p| self.last != Some(p) && !(full && p == Plan::Trade)).collect();
        let plan = plans[pick(rng, plans.len())];
        let fate = match rng.next() {
            _ if plan == Plan::Trade => Fate::Win,
            _ if full => Fate::Lose,
            u if u < 0.25 => Fate::Win,
            u if u < 0.40 => Fate::Mercy,
            _ if owed => if rng.next() < 0.6 { Fate::Win } else { Fate::Mercy },
            _ => Fate::Lose,
        };
        self.last = Some(plan);
        self.streak = if fate == Fate::Lose { self.streak.min(0) - 1 } else { self.streak.max(0) + 1 };
        // everything they can bring comes round once before anything comes back. With nowhere left to put it, it's something he can use up
        let free: Vec<usize> = (0..SHELF.len()).filter(|i| self.kept.iter().all(|k| k.0 != *i)).collect();
        let keeps = |k: &Kind| !matches!(k, Kind::Cone | Kind::Berry);
        if self.gifts.is_empty() { self.gifts = GIFTS.to_vec(); }
        let choices: Vec<usize> = (0..self.gifts.len()).filter(|&i| !free.is_empty() || !keeps(&self.gifts[i])).collect();
        let gift = if choices.is_empty() { [Kind::Cone, Kind::Berry][pick(rng, 2)] } else { self.gifts.swap_remove(choices[pick(rng, choices.len())]) };
        let shelf = if free.is_empty() { 0 } else { free[pick(rng, free.len())] };
        Roll { plan, fate, gift, shelf, arrival: pick(rng, 3), party: pick(rng, 2), luck: Vec2::new(rng.next(), rng.next()) }
    }
}

pub struct Raid {
    pub t: f32,
    /// The rasher's node.
    pub node: usize,
    play: Play,
    pub roll: Roll,
    scared: Option<Box<Startle>>,
    /// How many half strides each has taken, for the footfalls.
    feet: [f32; FAMILY],
}

/// Keep the interrupted moment, to run from.
struct Startle {
    time: f32,
    poses: Vec<Figure>,
}

impl Raid {
    /// `rest` is how the rasher lies in the pan, in the world.
    pub fn new(node: usize, rest: &Mat4, half: f32, rng: &mut Rng, memory: &mut Memory) -> Raid {
        let roll = memory.roll(rng);
        Raid::from(node, rest, half, roll)
    }

    pub fn from(node: usize, rest: &Mat4, half: f32, roll: Roll) -> Raid {
        let end = |s: f32| rest.transform_point3(Vec3::new(s * (half - INSET), 0.0, 0.0));
        let (_, rot, at) = rest.to_scale_rotation_translation();
        let play = Play { script: script::write(roll), rest: (at, rot), half, ends: [end(-1.0), end(1.0)], lips: Vec3::new(0., 1.15, 0.95), shots: vec![] };
        let mut raid = Raid { t: 0.0, node, play, roll, scared: None, feet: [0.; FAMILY] };
        raid.play.frame();
        raid.feet = raid.strides();
        raid
    }

    /// Testing aid: a particular plan and how it goes, and the rest by `luck`.
    pub fn rigged(&mut self, plan: usize, fate: usize, luck: u32) {
        let mut rng = Rng(luck.wrapping_mul(7919) | 1);
        let u = [0; 6].map(|_| rng.next());
        self.roll = Roll {
            plan: PLANS[plan % PLANS.len()],
            fate: FATES[fate % FATES.len()],
            gift: GIFTS[(luck as usize) % GIFTS.len()],
            shelf: (luck as usize / 2) % SHELF.len(),
            arrival: luck as usize % 3,
            party: (luck as usize / 3) % 2,
            luck: Vec2::new(u[0], u[1]),
        };
        self.play.script = script::write(self.roll);
        self.play.frame();
        self.feet = self.strides();
    }

    pub fn over(&self) -> bool {
        self.t > self.play.script.end
    }

    pub fn length(&self) -> f32 {
        self.play.script.end
    }

    /// Keep up with where his mouth is.
    pub fn listen(&mut self, lips: Vec3) {
        self.play.lips = lips;
    }

    /// Return true only on the tap that sends them running.
    pub fn startle(&mut self) -> bool {
        let t = self.t;
        if self.scared.is_some() || t < 0.8 || t >= self.play.script.safe - 0.05 { return false; }
        let poses = self.figures().collect();
        let from = std::array::from_fn(|i| self.play.stance(i, t).at.with_y(GROUND));
        let carried = self.play.script.gifts.iter().map(|g| {
            let to = g.hops.iter().rfind(|h| h.at <= t).map_or(Place::Gone, |h| h.to);
            let mut hops = vec![Hop { at: 0., dur: 0., arc: 0., spin: 0., to }];
            // what had been put down is snatched up again
            if let Place::Ground(..) = to {
                let to = if g.kind == Kind::Fork { Place::Fork(PA) } else { Place::Paws(play::TINY) };
                hops.push(Hop { at: t + 0.15, dur: 0.15, arc: 0., spin: 0., to });
            }
            Gift { kind: g.kind, hops }
        }).collect();
        let s = &self.play.script;
        let next = script::scatter(t, from, carried, self.play.value(&s.hush, t), self.turn());
        self.play.script = next;
        // the camera stays with what it was on
        self.play.shots.retain(|s| s.0 <= t);
        self.feet = self.strides();
        self.scared = Some(Box::new(Startle { time: t, poses }));
        true
    }

    // ---------------------------------------------------------------- the rasher

    /// Once somebody has hold of it, and until it's back in the pan or eaten.
    pub fn rasher(&self) -> Option<Slice> {
        self.play.rasher(self.t)
    }

    /// How much of it is left, from the middle out.
    pub fn left(&self) -> f32 {
        self.play.left(self.t)
    }

    /// How far out of the light it has been carried.
    pub fn dusk(&self) -> f32 {
        self.play.dusk(self.t)
    }

    pub fn home(&self) -> bool {
        self.play.home(self.t)
    }

    pub fn eaten(&self) -> bool {
        self.play.gone(self.t)
    }

    // ---------------------------------------------------------------- the fire's part

    pub fn hand(&self, side: Vec3) -> Option<Hand> {
        self.play.hand(self.t, side)
    }

    /// Which of his arms it is, 1 for the right.
    pub fn side(&self) -> f32 {
        self.play.side(self.t)
    }

    pub fn mind(&self) -> (Mood, Look) {
        let track = &self.play.script.mind;
        let Some(&(_, mood, gaze)) = track.iter().rfind(|k| k.0 <= self.t).or(track.first()) else { return (Mood::Content, Look::You) };
        let look = if gaze == Gaze::You { Look::You } else { Look::At(self.play.gaze(&[(0., gaze)], self.t)) };
        (mood, look)
    }

    pub fn turn(&self) -> f32 {
        self.play.value(&self.play.script.turns, self.t)
    }

    pub fn wide(&self) -> f32 {
        smooth(0.0, 2.2, self.t) * (1.0 - smooth(self.play.script.end - 2.4, self.play.script.end - 0.1, self.t))
    }

    /// Move over and back until everyone in this part of it fits.
    pub fn framing(&self, aspect: f32, target: Vec3, radius: f32, view: Vec2) -> (Vec3, f32) {
        let (k, shots) = (self.wide(), &self.play.shots);
        let i = shots.iter().rposition(|s| s.0 <= self.t).unwrap_or(0);
        let fit = |i: usize| crate::frame_fit(view, aspect, target, shots[i].1);
        let (mut to, mut fits) = fit(i);
        // a slow pan from the last place to this one
        let u = smooth(shots[i].0, shots[i].0 + 1.5, self.t);
        if i > 0 && u < 1. {
            let was = fit(i - 1);
            (to, fits) = (was.0.lerp(to, u), was.1 + (fits - was.1) * u);
        }
        (target.lerp(to, k), radius + k * (fits - radius).max(-2.4))
    }

    /// How low the flames are burning on that side. He lets them drop, not minding the shop.
    pub fn hush(&self) -> f32 {
        self.play.value(&self.play.script.hush, self.t)
    }

    /// The breath he sends down the rasher.
    pub fn blast(&self) -> f32 {
        self.play.value(&self.play.script.blast, self.t)
    }

    // ---------------------------------------------------------------- the raccoons

    pub fn figures(&self) -> impl Iterator<Item = Figure> + '_ {
        (0..FAMILY).map(|who| {
            let now = self.play.figure(who, self.t);
            // finish blending before the turn reaches half a revolution and slerp changes direction
            match &self.scared {
                Some(s) if self.t < s.time + 0.20 => s.poses[who].mix(&now, smooth(s.time, s.time + 0.20, self.t)),
                _ => now,
            }
        })
    }

    pub fn props(&self) -> Vec<Prop> {
        self.play.props(self.t)
    }

    /// Everything that will be needed before it's over.
    pub fn packed(&self) -> impl Iterator<Item = Kind> + '_ {
        self.play.script.gifts.iter().map(|g| g.kind).chain((self.roll.plan == Plan::Fish).then_some(Kind::Line))
    }

    /// Put away what he was given.
    pub fn leave(&self, memory: &mut Memory) {
        for g in &self.play.script.gifts {
            if let Some(Place::Ground(at, yaw)) = g.hops.last().map(|h| h.to) {
                let shelf = SHELF.iter().position(|s| *s == at);
                if let Some(shelf) = shelf { memory.kept.push((shelf, g.kind, self.play.laid(g.kind, at, yaw))); }
            }
        }
    }

    // ---------------------------------------------------------------- what the scene hears of it

    fn strides(&self) -> [f32; FAMILY] {
        std::array::from_fn(|who| self.play.strides(who, self.t).0)
    }

    pub fn step(&mut self, dt: f32) -> Vec<Cue> {
        let (from, to) = (self.t, self.t + dt);
        self.t = to;
        let p = &self.play;
        let due = |t: f32| t > from && t <= to;
        let mut out = Vec::new();
        for who in 0..FAMILY {
            let (gone, pace, gait) = p.strides(who, to);
            let was = self.feet[who];
            // every other step for the quick ones, so it's a patter and not a drum roll
            let every = if gait == Gait::Scurry { 2. } else { 3. };
            if (gone / every).floor() != (was / every).floor() && pace > 0.3 {
                let now = p.place(who, to);
                let along = (now - p.place(who, to - 0.05)).with_y(0.).normalize_or(Vec3::X);
                let weight = match gait { Gait::Scurry => 0.75, Gait::Sneak | Gait::Back => 0.16, _ => 0.28 } * (rig_size(who) / SIZE);
                if swag::dusk(now) < 1. {
                    out.push(Cue::Patter { at: now, along, weight });
                }
            }
            self.feet[who] = gone;
        }

        // the thief's own business, by its own clock
        let (c0, c1) = (p.clock(from), p.clock(to));
        let tick = |c: f32| c > c0 && c <= c1;
        let [a0, b0] = p.ends;
        use heist::{DOWN, FLARE, GRAB, LIFT, PATS, YELP};
        for (c, at, n) in [(GRAB, a0, 6), (LIFT + 0.02, a0, 14), (LIFT + 0.35, a0.lerp(b0, 0.5), 8), (LIFT + 0.6, a0.lerp(b0, 0.8), 6), (DOWN, a0.lerp(b0, 0.4), 22), (DOWN + 0.02, b0, 10), (PATS[0], b0, 5), (PATS[1], a0, 7)] {
            if tick(c) { out.push(Cue::Splash { at, n }); }
        }
        for (c, weight) in [(LIFT, 0.28), (DOWN, 0.45), (PATS[0], 0.28), (PATS[1], 0.32)] {
            if tick(c) { out.push(Cue::Jolt { weight }); }
        }
        if c1 > c0 && (FLARE..YELP + 0.04).contains(&c1) {
            let [a, b] = p.heist(to).grips();
            let k = ((c1 - FLARE) / (YELP - FLARE)).min(1.0);
            out.push(Cue::Scorch { from: b, to: b.lerp(a, k), ignited: tick(FLARE) });
        }

        for &(at, beat) in p.script.beats.iter().filter(|b| due(b.0)) {
            let feet = |who: usize| p.place(who, at);
            out.push(match beat {
                Beat::Sound(bits) => Cue::Foley(bits),
                Beat::Dust(who) => Cue::Dust { at: feet(who), along: (feet(who).with_y(0.).normalize_or(Vec3::X)) * 0.5 },
                Beat::Crumbs(who) => Cue::Crumbs(p.bones(who, at).mouth()),
                Beat::Splash(k, n) => Cue::Splash { at: a0.lerp(b0, k), n },
                Beat::Jolt(weight) => Cue::Jolt { weight },
                Beat::Knock(who) => Cue::Knock { at: feet(who), weight: 0.55 },
                // sparks and no smoke, which would drift across his face
                Beat::Sparks(at) => Cue::Scorch { from: at, to: at + Vec3::Y * 0.12, ignited: false },
                Beat::Burn => {
                    let (tip, hook) = (p.tip(at), p.hook(p.script.snap));
                    let k = ((at - p.script.snap) / 0.35).clamp(0., 1.);
                    Cue::Scorch { from: hook.lerp(tip, k), to: hook.lerp(tip, (k + 0.12).min(1.)), ignited: false }
                }
                Beat::Bite => Cue::Crumbs(p.lips),
                Beat::Alight => { let at = p.mallow(at); Cue::Scorch { from: at, to: at + Vec3::Y * 0.1, ignited: false } }
            });
        }
        out
    }
}

fn rig_size(who: usize) -> f32 {
    play::BUILDS[who].size
}

impl Figure {
    /// Part of the way from one pose to another.
    fn mix(&self, to: &Figure, k: f32) -> Figure {
        let m = |a: &Mat4, b: &Mat4| {
            let ((s, r, t), (s1, r1, t1)) = (a.to_scale_rotation_translation(), b.to_scale_rotation_translation());
            Mat4::from_scale_rotation_translation(s.lerp(s1, k), r.slerp(r1, k), t.lerp(t1, k))
        };
        let bend = |a: &rig::Bend, b: &rig::Bend| *a * (1.0 - k) + *b * k;
        let two = |a: &[Mat4; 2], b: &[Mat4; 2]| [m(&a[0], &b[0]), m(&a[1], &b[1])];
        Figure {
            body: m(&self.body, &to.body),
            feet: two(&self.feet, &to.feet),
            head: m(&self.head, &to.head),
            ears: two(&self.ears, &to.ears),
            arms: [0, 1].map(|i| bend(&self.arms[i], &to.arms[i])),
            hands: [0, 1].map(|i| (m(&self.hands[i].0, &to.hands[i].0), self.hands[i].1 + (to.hands[i].1 - self.hands[i].1) * k)),
            tail: bend(&self.tail, &to.tail),
            square: self.square.lerp(to.square, k).normalize_or(to.square),
            puff: self.puff + (to.puff - self.puff) * k,
            eyes: self.eyes.lerp(to.eyes, k),
            mien: self.mien.lerp(to.mien, k),
            dim: self.dim + (to.dim - self.dim) * k,
            ..*to
        }
    }
}
