//! The raccoons' screenplay. Every raid is put together afresh: how they arrive, what they've brought, which of their plans
//! they try tonight, how it goes, and what they do about it afterward.

use glam::{Vec2, Vec3};

use super::heist::{BACK, BOLT, CAUGHT, CREEP, DOWN, FLARE, GRAB, HOME, LIFT, OUT, PULL, SNATCH, YELP};
use super::play::*;
use super::swag::Kind;
use crate::face::Mood;
use crate::guest::GROUND;
use crate::sound;

/// The path in from the trees, with a pause to see if the fire is watching.
pub const TREES: Vec3 = Vec3::new(-8.80, GROUND, -4.65);
const PAUSE: Vec3 = Vec3::new(-3.70, GROUND, -2.55);
const STAND: Vec3 = Vec3::new(-2.62, GROUND, -0.50);

/// Where they wait, strung out behind her, and where they pull from.
const HUDDLE: [Vec3; FAMILY] = [PAUSE, at(-4.95, -2.35), at(-4.92, -1.12), at(-4.50, -0.34), at(-3.98, 0.24)];
const CHAIN: [Vec3; FAMILY] = [STAND, at(-4.36, 0.02), at(-4.98, 1.46), at(-4.46, 2.58), at(-3.50, 3.18)];
/// Where gifts are set down by the stones, and stay.
pub const SHELF: [Vec3; 5] = [at(-1.45, 2.62), at(1.42, 2.60), at(-2.38, 1.98), at(2.40, 1.92), at(0.32, 2.98)];

const fn at(x: f32, z: f32) -> Vec3 {
    Vec3::new(x, GROUND, z)
}

/// What they try tonight.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Plan {
    /// Ma goes in alone. When the fire grabs the other end, everyone takes hold of the tail in front.
    Tug,
    /// The smallest brings the fire a present while she goes round the back.
    Decoy,
    /// Pa has made a fishing rod.
    Fish,
    /// Nobody steals anything. They ask.
    Trade,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fate {
    Win,
    Lose,
    /// It goes wrong, and the fire gives them some anyway.
    Mercy,
}

pub const PLANS: [Plan; 4] = [Plan::Tug, Plan::Decoy, Plan::Fish, Plan::Trade];
pub const FATES: [Fate; 3] = [Fate::Win, Fate::Lose, Fate::Mercy];

/// What the smallest can bring. The first two are used up.
pub const GIFTS: [Kind; 5] = [Kind::Cone, Kind::Berry, Kind::Daisy, Kind::Spoon, Kind::Toadstool];

/// What was rolled for this one.
#[derive(Clone, Copy, Debug)]
pub struct Roll {
    pub plan: Plan,
    pub fate: Fate,
    pub gift: Kind,
    /// Which shelf it ends up on.
    pub shelf: usize,
    pub arrival: usize,
    pub party: usize,
    pub luck: Vec2,
}

/// Where the smallest waits for its share.
const WING: Vec3 = at(-1.72, 3.10);

const GIFT: usize = 0;
const TOOL: usize = 2;

const KIDS: [usize; 3] = [BIG, MID, TINY];
const ALL: [usize; FAMILY] = [MA, PA, BIG, MID, TINY];

struct Pen {
    s: Script,
    now: [Vec3; FAMILY],
    roll: Roll,
}

impl Pen {
    /// Walk somewhere in a given time.
    fn walk(&mut self, who: usize, t: f32, dur: f32, to: Vec3, yaw: f32, gait: Gait) -> f32 {
        // never in two places at once
        if let Some(last) = self.s.legs[who].last() { debug_assert!(t >= last.end - 1e-3, "{who} sets off at {t} before {}", last.end); }
        let mut leg = Leg { at: t, end: t + dur, to, yaw: yaw.to_radians(), gait, bend: 0. };
        if !matches!(gait, Gait::Thrown | Gait::Back) { leg.bend = self.way_round(who, leg); }
        self.s.legs[who].push(leg);
        self.now[who] = to;
        t + dur
    }

    /// How far to bend a walk so as to miss the fire, and everybody else.
    fn way_round(&self, who: usize, leg: Leg) -> f32 {
        let from = self.now[who];
        let long = from.distance(leg.to);
        if long < 0.5 { return 0.; }
        let rides = |i: usize, t: f32| self.s.acts[i].iter().any(|a| matches!(a.what, Do::Ride(_)) && a.at <= t && t < a.end);
        let cost = |bend: f32| {
            let leg = Leg { bend, ..leg };
            // as little as it can get away with
            let mut sum: f32 = 0.02 * bend * bend * long;
            for i in 1..14 {
                let t = leg.at + (leg.end - leg.at) * i as f32 / 14.;
                let at = stroll(from, &[leg], t).at;
                sum += 6. * (2.62 - at.with_y(0.).length()).max(0.).powi(2);
                for o in ALL.into_iter().filter(|&o| o != who && !rides(o, t) && !rides(who, t)) {
                    let need = (BUILDS[who].size + BUILDS[o].size) * 0.36;
                    sum += (need - at.distance(stroll(self.s.from[o], &self.s.legs[o], t).at)).max(0.).powi(2);
                }
            }
            sum
        };
        let mut best = (cost(0.), 0.);
        for i in 1..=6 {
            for side in [1., -1.] {
                let bend = (0.20 * side * i as f32 / long).clamp(-0.5, 0.5);
                let c = cost(bend);
                if c < best.0 { best = (c, bend); }
            }
        }
        best.1
    }

    /// Walk somewhere at its own speed.
    fn go(&mut self, who: usize, t: f32, to: Vec3, yaw: f32, gait: Gait) -> f32 {
        let pace = match gait { Gait::Sneak => 1.15, Gait::Trot => 2.1, Gait::Scurry => 3.6, Gait::March => 1.35, Gait::Thrown => 2.4, Gait::Back => 0.9 };
        let small = BUILDS[who].size / BUILDS[MA].size;
        let dur = self.now[who].distance(to) / (pace * small.powf(0.35));
        self.walk(who, t, dur.max(0.25), to, yaw, gait)
    }

    fn bend(&mut self, who: usize, by: f32) {
        if let Some(l) = self.s.legs[who].last_mut() { l.bend = by; }
    }

    fn act(&mut self, who: usize, t: f32, dur: f32, what: Do) {
        self.ease(who, t, dur, 0.22f32.min(dur * 0.3), what);
    }

    fn ease(&mut self, who: usize, t: f32, dur: f32, ease: f32, what: Do) {
        // nothing takes less than a tenth of a second, or it would be a cut
        let ease = ease.max(0.10);
        self.s.acts[who].push(Act { at: t, end: t + dur, ease, out: ease, what });
    }

    /// It goes on doing this until it's told to stop.
    fn keep(&mut self, who: usize, t: f32, what: Do) {
        self.s.acts[who].push(Act { at: t, end: 999., ease: 0., out: 0.2, what });
    }

    fn stop(&mut self, who: usize, t: f32, out: f32, which: impl Fn(Do) -> bool) {
        for a in self.s.acts[who].iter_mut().filter(|a| a.end > t && which(a.what)) { (a.end, a.out) = (t.max(a.at), out); }
    }

    /// Where one of the things they brought is by now.
    fn lies(&self, gift: usize) -> Option<Vec3> {
        match self.s.gifts.get(gift)?.hops.last()?.to { Place::Ground(at, _) => Some(at), _ => None }
    }

    fn has(&self, gift: usize, place: Place) -> bool {
        self.s.gifts.get(gift).is_some_and(|g| g.hops.last().is_some_and(|h| h.to == place))
    }

    fn look(&mut self, who: usize, t: f32, at: Gaze) {
        self.s.looks[who].push((t, at));
    }

    fn all_look(&mut self, t: f32, at: Gaze) {
        for who in ALL { if at != Gaze::Who(who) { self.look(who, t + 0.04 * who as f32, at); } }
    }

    fn think(&mut self, t: f32, mood: Mood, at: Gaze) {
        self.s.mind.push((t, mood, at));
    }

    fn turn(&mut self, t: f32, to: f32, dur: f32) {
        let was = self.s.turns.last().map_or(0., |k| k.1);
        self.s.turns.extend([(t, was), (t + dur, to)]);
    }

    fn hush(&mut self, t: f32, to: f32, dur: f32) {
        let was = self.s.hush.last().map_or(0., |k| k.1);
        self.s.hush.extend([(t, was), (t + dur, to)]);
    }

    fn beat(&mut self, t: f32, b: Beat) {
        self.s.beats.push((t, b));
    }

    fn sound(&mut self, t: f32, bits: u32) {
        self.beat(t, Beat::Sound(bits));
    }

    fn meat(&mut self, at: f32, dur: f32, arc: f32, spin: f32, to: Meat) {
        self.s.meat.push(Hop { at, dur, arc, spin, to });
    }

    fn gift(&mut self, i: usize, at: f32, dur: f32, arc: f32, to: Place) {
        self.s.gifts[i].hops.push(Hop { at, dur, arc, spin: 0., to });
    }

    fn bring(&mut self, kind: Kind, to: Place) {
        self.s.gifts.push(super::play::Gift { kind, hops: vec![Hop { at: 0., dur: 0., arc: 0., spin: 0., to }] });
    }

    /// Everyone at once holds perfectly still with their eyes shut.
    fn statues(&mut self, t: f32, dur: f32, who: &[usize]) {
        for (i, &w) in who.iter().enumerate() {
            self.ease(w, t + 0.05 * i as f32, dur - 0.05 * i as f32, 0.07, Do::Statue);
        }
    }

    // ---------------------------------------------------------------- arriving

    /// She comes first and calls the others in. Somebody always gives them away. Returns when the coast is clear.
    fn arrive(&mut self) -> f32 {
        self.s.stage.push(0.);
        self.hush(0., 0., 0.1);
        self.turn(0., 0., 0.1);
        self.all_look(0., Gaze::Fire);
        self.walk(MA, 0., 1.5, PAUSE, 38., Gait::Scurry);
        self.ease(MA, 0., 1.5, 0., Do::Low(0.10));
        self.ease(MA, 1.44, 1.56, 0.07, Do::Statue);
        self.ease(MA, 1.35, 2.6, 0.2, Do::Low(0.12));
        self.ease(MA, 3.0, 0.75, 0., Do::Peek);
        self.think(0., Mood::Content, Gaze::You);
        self.think(1.15, Mood::Alert, Gaze::Spot(PAUSE + Vec3::Y * 0.9));
        self.turn(1.1, -0.8, 0.4);
        self.think(2.5, Mood::Deadpan, Gaze::You);
        self.turn(2.4, 0., 0.4);
        self.think(3.25, Mood::Content, Gaze::You);

        // come on!
        self.look(MA, 3.75, Gaze::Spot(at(-7., -3.4) + Vec3::Y * 0.8));
        self.act(MA, 3.85, 1.5, Do::Beckon);
        self.s.stage.push(3.8);
        let riding = self.roll.arrival == 2;
        let wait = |who: usize| (STAND - HUDDLE[who]).x.atan2((STAND - HUDDLE[who]).z).to_degrees();
        self.look(MA, 5.5, Gaze::Who(PA));
        let pa = self.walk(PA, 4.3, 2.0, HUDDLE[PA], wait(PA), Gait::Sneak);
        self.ease(PA, 4.3, 2.2, 0.2, Do::Low(0.45));
        let big = self.walk(BIG, 4.9, 1.9, HUDDLE[BIG], wait(BIG), Gait::Trot);
        self.walk(MID, 5.2, 2.0, HUDDLE[MID], wait(MID), Gait::Trot);
        self.bend(BIG, -0.10);
        self.bend(MID, -0.16);
        self.look(BIG, big, Gaze::Meat);
        self.look(MID, big + 0.3, Gaze::Meat);
        self.look(PA, pa + 0.3, Gaze::Who(MA));

        let oops = 8.0;
        if riding {
            // the smallest has the best seat, and can't contain itself
            self.keep(TINY, 0., Do::Ride(PA));
            self.look(TINY, 6.4, Gaze::Meat);
            self.act(TINY, 7.0, 1.55, Do::Point);
            self.sound(7.5, sound::WHISPER);
            self.act(PA, 7.9, 0.7, Do::Bump);
            self.beat(oops, Beat::Knock(PA));
        } else {
            self.s.stage.push(6.2);
            self.walk(TINY, 6.15, 1.75, HUDDLE[TINY], wait(TINY), Gait::Scurry);
            self.bend(TINY, -0.20);
            self.look(TINY, 7.9, Gaze::Who(MID));
            if self.roll.arrival == 0 {
                // it can't stop in time, and they go down the line like dominoes
                for (i, who) in [TINY, MID, BIG, PA, MA].into_iter().enumerate() {
                    self.ease(who, oops - 0.06 + 0.15 * i as f32, 0.95, 0.05, Do::Bump);
                    self.beat(oops + 0.15 * i as f32, if i == 3 { Beat::Knock(who) } else { Beat::Dust(who) });
                }
            } else {
                // ah... ah...
                self.ease(TINY, oops - 0.35, 2.3, 0.1, Do::Sneeze);
                self.sound(oops - 0.3, sound::BREATH);
                self.beat(oops + 0.50, Beat::Dust(TINY));
                self.sound(oops + 0.50, sound::RUFFLE);
                for who in [PA, BIG, MID] { self.ease(who, oops + 0.55 + 0.05 * who as f32, 0.6, 0.05, Do::Bump); }
            }
        }
        let heard = oops + 1.10;
        self.look(MA, heard - 0.3, Gaze::Who(if riding { PA } else { MID }));
        self.ease(MA, heard - 0.25, 0.95, 0.12, Do::Shush);
        self.sound(heard - 0.1, sound::WHISPER);
        self.think(heard + 0.25, Mood::Alert, Gaze::Spot(at(-4.7, -1.6) + Vec3::Y * 0.8));
        self.turn(heard + 0.15, -0.9, 0.35);
        // nobody here but us tree stumps
        self.statues(heard + 0.55, 1.95, &[PA, BIG, MID]);
        self.ease(MA, heard + 0.72, 1.85, 0.07, Do::Statue);
        self.ease(TINY, heard + 0.75, 0.95, 0.07, Do::Statue);
        self.ease(TINY, heard + 1.70, 0.8, 0., Do::Peek);
        self.look(MA, heard + 0.7, Gaze::Fire);
        self.look(TINY, heard + 1.2, Gaze::Fire);
        self.think(heard + 1.85, Mood::Deadpan, Gaze::You);
        self.turn(heard + 1.7, 0., 0.4);
        self.think(heard + 2.55, Mood::Content, Gaze::You);
        let clear = heard + 2.7;
        self.all_look(clear, Gaze::Meat);
        clear
    }

    /// Something in the paws goes on the ground.
    fn set_down(&mut self, who: usize, gift: usize, t: f32) {
        let yaw = self.s.legs[who].last().map_or(0.6, |l| l.yaw);
        let spot = self.now[who] + Vec3::new((yaw + 0.6).sin(), 0., (yaw + 0.6).cos()) * 0.95 * BUILDS[who].size;
        self.ease(who, t, 0.85, 0.05, Do::Stoop);
        self.stop(who, t + 0.45, 0.1, |d| matches!(d, Do::Carry | Do::Pole));
        self.gift(gift, t + 0.36, 0.14, 0., Place::Ground(spot, 0.7));
    }

    /// Go over to where it was left, and pick it up again. Returns when it has it.
    fn fetch(&mut self, who: usize, gift: usize, t: f32, gait: Gait) -> f32 {
        let Some(spot) = self.lies(gift) else { return t };
        let (to, hold) = if gift == TOOL { (Place::Fork(who), Do::Pole) } else { (Place::Paws(who), Do::Carry) };
        let beside = spot + (self.now[who] - spot).with_y(0.).normalize_or(Vec3::Z) * 0.95 * BUILDS[who].size;
        let way = spot - beside;
        self.look(who, t, Gaze::Gift(gift));
        let t = self.go(who, t, beside, way.x.atan2(way.z).to_degrees(), gait);
        self.ease(who, t, 0.85, 0.05, Do::Stoop);
        self.gift(gift, t + 0.40, 0.18, 0., to);
        self.s.acts[who].push(Act { at: t + 0.40, end: 999., ease: 0.3, out: 0.2, what: hold });
        t + 0.80
    }

    // ---------------------------------------------------------------- the plans

    /// Set the thief's clock going, and do everything that goes with it up to the moment she has the rasher in the air.
    fn sneak(&mut self, t: f32, hush: bool) -> f32 {
        let o = t - CREEP;
        self.s.clock = vec![(0., CREEP), (t, CREEP)];
        self.walk(MA, t, 1.15, STAND, 68., Gait::Sneak);
        self.s.acts[MA].push(Act { at: t, end: 999., ease: 0.25, out: 0.03, what: Do::Heist });
        if hush { self.hush(o + 4.75, 1., 1.0); }
        self.meat(o + GRAB, 0., 0., 0., Meat::Heist);
        o
    }

    /// They all take hold, one behind another. Returns when something has to give.
    fn tug(&mut self, o: f32) -> f32 {
        let pull = o + PULL + 0.22;
        let long = 7.2 + 1.3 * self.roll.luck.x;
        let end = pull + long;
        self.s.clock.extend([(pull, PULL + 0.22), (end, FLARE - 0.05)]);
        self.s.tasks.push(Task { at: o + SNATCH, end, side: -1., keys: vec![] });
        // caught
        self.think(o + OUT - 0.35, Mood::Alert, Gaze::Meat);
        self.turn(o + OUT - 0.4, -0.95, 0.5);
        self.think(o + CAUGHT, Mood::Surprised, Gaze::Who(MA));
        self.think(o + CAUGHT + 0.60, Mood::Cross, Gaze::Who(MA));
        self.think(o + SNATCH + 0.30, Mood::Effort, Gaze::Meat);
        self.beat(o + SNATCH + 0.24, Beat::Jolt(0.35));

        // one comes to help, and then another, and then another
        let mut p = vec![(pull - 0.3, 0.), (pull + 0.1, 0.9), (pull + 0.55, 0.7), (pull + 1.0, -1.0)];
        let joins = [0.75, 1.95, 2.95, 3.95].map(|k| pull + k);
        if self.has(TOOL, Place::Fork(PA)) { self.set_down(PA, TOOL, joins[0] - 1.25); }
        if self.has(GIFT, Place::Paws(TINY)) { self.set_down(TINY, GIFT, joins[3] - 1.25); }
        for (i, who) in [PA, BIG, MID, TINY].into_iter().enumerate() {
            let t = joins[i];
            let there = self.go(who, t - 0.35, CHAIN[who], 0., if who == TINY { Gait::Scurry } else { Gait::Trot });
            // Pa faces whoever is in front. The little ones turn their backs and haul
            let way = (CHAIN[who - 1] - CHAIN[who]) * if who == PA { 1. } else { -1. };
            if let Some(l) = self.s.legs[who].last_mut() { l.yaw = way.x.atan2(way.z); }
            self.look(who, t, Gaze::Who(who - 1));
            self.ease(who, there - 0.05, end - there + 0.05, 0.16, if who == PA { Do::Tug(MA) } else { Do::Haul(who - 1) });
            self.sound(there, sound::RUFFLE);
            // each one helps for a moment, and then he digs in
            p.extend([(there + 0.05, -0.75 + 0.12 * i as f32), (there + 0.35, 0.55), (there + 0.62, -0.25)]);
            self.beat(there + 0.2, Beat::Dust(who));
        }
        self.think(joins[0] + 0.5, Mood::Surprised, Gaze::Who(PA));
        self.think(joins[0] + 1.0, Mood::Effort, Gaze::Meat);
        self.think(joins[2] + 0.3, Mood::Agog, Gaze::Who(MID));
        self.think(joins[2] + 0.9, Mood::Effort, Gaze::Meat);
        // heave! heave! heave!
        for (i, k) in [1.75, 1.10, 0.45].into_iter().enumerate() {
            p.extend([(end - k - 0.12, -0.35), (end - k + 0.14, 0.7 + 0.15 * i as f32), (end - k + 0.34, 0.25)]);
            self.beat(end - k, Beat::Jolt(0.35 + 0.08 * i as f32));
            self.beat(end - k, Beat::Dust([PA, BIG, MID][i]));
        }
        p.push((end, 1.0));
        p.sort_by(|a, b| a.0.total_cmp(&b.0));
        p.dedup_by(|b, a| b.0 - a.0 < 0.08);
        self.s.pulls = p;
        end
    }

    /// The rasher comes away in their hands, and so does everything else. Returns when they've got their breath back.
    fn snap(&mut self, t: f32) -> f32 {
        self.cut(t);
        self.sound(t, sound::SLAP | sound::WHOOSH);
        self.beat(t, Beat::Jolt(0.9));
        let back = [1.0, 0.75, 0.62, 0.55, 0.50];
        for who in ALL {
            let way = if who == MA { CHAIN[PA] - CHAIN[MA] } else { self.now[who] - self.now[who - 1] };
            let yaw = self.s.legs[who].last().map_or(0., |l| l.yaw.to_degrees());
            let to = self.now[who] + way.with_y(0.).normalize() * 0.34 * back[who];
            let d = t + 0.05 * who as f32;
            self.walk(who, d, 0.45, to, yaw, Gait::Thrown);
            self.ease(who, d, 2.3 - 0.06 * who as f32, 0.06, Do::Tumble);
            self.beat(d + 0.40, if who < BIG { Beat::Knock(who) } else { Beat::Dust(who) });
        }
        // it turns over in the air, everyone watches, and it comes down on the smallest
        self.all_look(t + 0.15, Gaze::Meat);
        self.meat(t, 1.35, 1.35, 2., Meat::Hat(TINY));
        self.sound(t + 1.35, sound::SLAP);
        self.beat(t + 1.35, Beat::Crumbs(TINY));
        self.ease(TINY, t + 1.35, 2.35, 0.12, Do::Hat);
        self.all_look(t + 1.5, Gaze::Who(TINY));
        // he is left holding nothing
        self.s.tasks.push(Task { at: t, end: t + 1.9, side: -1., keys: vec![(t, Spot::At(Vec3::new(-1.1, 1.38, 0.5)), 1.), (t + 0.22, Spot::At(Vec3::new(-0.72, 2.0, 0.9)), 0.), (t + 0.9, Spot::At(Vec3::new(-0.95, 1.55, 0.95)), 0.), (t + 1.9, Spot::Side, 0.)] });
        self.think(t, Mood::Dizzy, Gaze::You);
        self.turn(t, -0.25, 0.35);
        self.think(t + 1.1, Mood::Surprised, Gaze::Meat);
        self.turn(t + 1.0, -0.8, 0.4);
        self.think(t + 2.1, Mood::Cross, Gaze::Who(TINY));
        let t = t + 2.75;
        for who in [MA, PA, BIG, MID] { self.act(who, t + 0.07 * who as f32, 1.7, Do::Cheer); }
        self.sound(t, sound::WHISPER);
        self.meat(t + 0.95, 0.30, 0., 0., Meat::Hug(TINY));
        self.act(TINY, t + 0.90, 1.0, Do::Clutch);
        self.think(t + 0.7, Mood::Deadpan, Gaze::You);
        t + 1.9
    }

    /// Whatever anyone was in the middle of stops here.
    fn cut(&mut self, t: f32) {
        for who in ALL { self.stop(who, t, 0.12, |d| !matches!(d, Do::Carry | Do::Pole | Do::Fish)); }
    }

    /// He sends a flame down the rasher, they let go, and he puts it back. Returns when he has patted it flat.
    fn scorch(&mut self, t: f32, spared: bool) -> f32 {
        let o = t - (FLARE - 0.05);
        self.s.clock.push((t + 9., FLARE - 0.05 + 9.));
        if let Some(k) = self.s.tasks.last_mut() { k.end = o + HOME; }
        self.s.blast = vec![(o + FLARE, 0.), (o + YELP - 0.08, 1.), (o + YELP + 0.05, 1.), (o + YELP + 0.9, 0.)];
        self.hush(o + FLARE + 0.15, 0., 0.27);
        self.s.pulls.extend([(o + FLARE + 0.1, -0.35), (o + YELP, 0.35), (o + YELP + 0.1, 0.)]);
        self.beat(o + YELP, Beat::Jolt(0.55));
        self.think(t, Mood::Effort, Gaze::Meat);
        self.think(o + YELP + 0.25, Mood::Cross, Gaze::Who(PA));
        // it goes down the line of them like a bell rope
        for who in [PA, BIG, MID, TINY] {
            let hit = o + YELP + 0.11 * who as f32;
            self.stop(who, hit, 0.12, |_| true);
            self.ease(who, hit, 1.1, 0.04, Do::Jolt);
            self.beat(hit + 0.33, Beat::Dust(who));
        }
        self.all_look(o + YELP + 0.3, Gaze::Fire);
        self.stop(MA, o + BOLT, 0.15, |_| true);
        let run = [BOLT, YELP + 1.15, YELP + 0.95, YELP + 1.02, YELP + 1.10];
        for who in ALL {
            if spared && who == TINY { continue; }
            self.flee(who, o + run[who]);
        }
        if spared {
            // all but one
            self.ease(TINY, o + YELP + 1.45, 2.9, 0.07, Do::Statue);
        }
        self.meat(o + DOWN, 0., 0., 0., Meat::Pan);
        self.think(o + 15.0, Mood::Content, Gaze::Meat);
        self.turn(o + 15.0, -0.3, 1.2);
        o + BACK
    }

    fn flee(&mut self, who: usize, t: f32) -> f32 {
        let speed = [4.6, 4.4, 3.9, 3.7, 3.5][who];
        // not without that
        let (gift, to, hold) = if who == PA { (TOOL, Place::Fork(PA), Do::Pole) } else { (GIFT, Place::Paws(TINY), Do::Carry) };
        let mut t = t;
        if let Some(spot) = self.lies(gift).filter(|s| (who == PA || who == TINY) && !SHELF.contains(s)) {
            let past = spot + (spot - self.now[who]).with_y(0.).normalize_or(Vec3::Z).cross(Vec3::Y) * 0.35;
            let d = (self.now[who].distance(past) / speed).max(0.2);
            self.ease(who, t - 0.1, d + 0.1, 0.1, Do::Low(0.12));
            t = self.walk(who, t, d, past, -100., Gait::Scurry);
            self.gift(gift, t - 0.06, 0.12, 0., to);
            self.s.acts[who].push(Act { at: t - 0.1, end: 999., ease: 0.1, out: 0.2, what: hold });
        }
        let d = self.now[who].distance(TREES) / speed;
        self.ease(who, t - 0.1, d + 0.2, 0.1, Do::Low(0.12));
        self.walk(who, t, d, TREES + Vec3::new(0., 0., 0.3 * who as f32 - 0.6), -120., Gait::Scurry)
    }

    /// The smallest holds its present up to him, he takes it, and does whatever one does with it. Returns when his hand is free.
    fn present(&mut self, t: f32, side: f32) -> f32 {
        let (take, look) = (t + 1.35, Vec3::new(0.95 * side, 1.28, 1.18));
        self.think(t, Mood::Wonder, Gaze::Gift(GIFT));
        self.turn(t, 0.85 * side, 0.5);
        self.gift(GIFT, take, 0.12, 0., Place::Fist);
        self.sound(take, sound::SLEEVE);
        self.stop(TINY, take + 0.1, 0.1, |d| d == Do::Carry);
        self.look(TINY, t, Gaze::Fire);
        self.think(take + 0.5, Mood::Careful, Gaze::Gift(GIFT));
        let mut keys = vec![(t + 0.35, Spot::Side, 0.), (take, Spot::Gift(GIFT), 1.), (take + 1.0, Spot::At(look), 1.), (take + 1.9, Spot::At(look + Vec3::Y * 0.05), 1.)];
        let out = match self.roll.gift {
            Kind::Berry => {
                let bite = take + 2.5;
                keys.extend([(bite, Spot::Lips, 1.), (bite + 0.25, Spot::Lips, 0.), (bite + 0.9, Spot::Side, 0.)]);
                self.gift(GIFT, bite, 0.22, 0., Place::Lips);
                self.gift(GIFT, bite + 0.22, 0., 0., Place::Gone);
                self.think(bite - 0.5, Mood::Hungry, Gaze::Gift(GIFT));
                self.think(bite, Mood::Gobble, Gaze::You);
                self.beat(bite + 0.1, Beat::Bite);
                self.sound(bite + 0.1, sound::CRUNCH);
                self.think(bite + 0.45, Mood::Chew, Gaze::You);
                self.sound(bite + 1.0, sound::GULP);
                bite + 1.1
            }
            Kind::Cone => {
                // just the thing. It goes on the fire, and the fire is him. Down his own side, clear of his eyes
                let drop = take + 2.4;
                keys.extend([(drop, Spot::At(Vec3::new(0.90 * side, 0.50, 1.02)), 0.), (drop + 0.9, Spot::Side, 0.)]);
                self.gift(GIFT, drop - 0.05, 0.42, 0.06, Place::Logs(side));
                self.gift(GIFT, drop + 0.9, 1.3, 0., Place::Gone);
                self.sound(drop + 0.35, sound::KINDLE | sound::CRACKLE);
                for k in 0..5 { self.beat(drop + 0.36 + 0.22 * k as f32, Beat::Sparks(Vec3::new(0.64 * side, 0.0, 0.76))); }
                self.think(drop + 0.4, Mood::Agog, Gaze::Spot(Vec3::new(0.5 * side, 0.3, 1.2)));
                drop + 1.3
            }
            _ => {
                let spot = SHELF[self.roll.shelf];
                let down = take + 3.1;
                let over = spot.with_y(GROUND + 0.42);
                keys.extend([(down, Spot::At(over), 1.), (down + 0.3, Spot::At(over + Vec3::Y * 0.12), 0.), (down + 1.2, Spot::Side, 0.)]);
                self.gift(GIFT, down, 0.16, 0., Place::Ground(spot, 0.5 + self.roll.luck.y));
                self.sound(down + 0.12, sound::SET_DOWN);
                self.think(take + 1.1, Mood::Happy, Gaze::Gift(GIFT));
                self.think(down - 0.5, Mood::Careful, Gaze::Gift(GIFT));
                down + 0.9
            }
        };
        let end = keys.last().unwrap().0;
        self.s.tasks.push(Task { at: t + 0.35, end, side, keys });
        // look! it likes it!
        self.act(TINY, take + 0.35, 1.6, Do::Beg);
        self.think(out, Mood::Tender, Gaze::Who(TINY));
        out.max(end - 0.2)
    }

    /// He picks the rasher out of the pan himself and holds it down to the smallest. Returns when it has it.
    fn hand_over(&mut self, t: f32) -> f32 {
        let (grab, give) = (t + 1.5, t + 3.3);
        self.look(TINY, t, Gaze::Fire);
        self.think(t, Mood::Tender, Gaze::Who(TINY));
        self.think(t + 0.7, Mood::Careful, Gaze::Meat);
        self.turn(t + 0.5, -0.45, 0.5);
        let down = self.now[TINY].lerp(Vec3::new(0., GROUND, 0.4), 0.14).with_y(GROUND + 1.62);
        self.s.tasks.push(Task { at: t + 0.8, end: give + 1.3, side: -1., keys: vec![
            (t + 0.8, Spot::Side, 0.), (grab, Spot::Rasher, 1.), (grab + 0.75, Spot::At(Vec3::new(-1.05, 2.15, 0.75)), 1.),
            (give, Spot::At(down), 1.), (give + 0.35, Spot::At(down + Vec3::new(0.15, 0.12, 0.)), 0.), (give + 1.3, Spot::Side, 0.)] });
        self.meat(grab, 0.16, 0., 0., Meat::Fist);
        self.beat(grab + 0.05, Beat::Splash(0.6, 12));
        self.beat(grab + 0.05, Beat::Jolt(0.25));
        self.look(TINY, grab, Gaze::Meat);
        self.ease(TINY, grab + 0.2, give - grab - 0.1, 0.25, Do::Offer);
        self.turn(grab + 0.6, -0.9, 0.6);
        self.think(grab + 0.9, Mood::Tender, Gaze::Who(TINY));
        self.meat(give + 0.06, 0.22, 0., 0., Meat::Hug(TINY));
        self.sound(give + 0.1, sound::SLAP);
        self.ease(TINY, give, 2.2, 0.18, Do::Clutch);
        self.think(give + 0.9, Mood::Happy, Gaze::Who(TINY));
        give + 0.8
    }

    fn tug_plan(&mut self, t: f32) -> f32 {
        let o = self.sneak(t, true);
        self.s.stage.push(t + 0.8);
        // up come the others to watch, when he isn't looking
        for (i, who) in [PA, BIG, MID, TINY].into_iter().enumerate() {
            let go = t + 1.1 + 0.45 * i as f32;
            let near = HUDDLE[who].lerp(CHAIN[who], 0.55);
            let way = Vec3::new(-0.9, GROUND, 0.2) - near;
            self.go(who, go, near, way.x.atan2(way.z).to_degrees(), Gait::Sneak);
            self.act(who, go, 3.0, Do::Low(0.35));
        }
        self.think(o + GRAB + 0.35, Mood::Confused, Gaze::Spot(Vec3::new(-0.45, 1.1, 0.5)));
        for who in [BIG, MID, TINY] { self.act(who, o + LIFT + 0.2 + 0.1 * who as f32, 1.1, Do::Giggle); }
        self.statues(o + CAUGHT - 0.1, 1.15, &[PA, BIG, MID, TINY]);
        let end = self.tug(o);
        self.ending(end)
    }

    /// The rope gives one way or the other. Returns when it's all over.
    fn ending(&mut self, end: f32) -> f32 {
        match self.roll.fate {
            Fate::Win => {
                self.hush(end, 0., 0.5);
                let t = self.snap(end);
                self.spoils(t)
            }
            Fate::Lose => {
                let t = self.scorch(end, false);
                self.smug(t)
            }
            Fate::Mercy => {
                let t = self.scorch(end, true);
                self.mercy(t - 1.0)
            }
        }
    }

    fn smug(&mut self, t: f32) -> f32 {
        self.turn(t, 0., 0.6);
        self.think(t, if self.roll.luck.y < 0.5 { Mood::Smug } else { Mood::Happy }, Gaze::You);
        self.s.stage.push(t + 0.3);
        // two eyes in the dark, and then not
        self.think(t + 1.6, Mood::Deadpan, Gaze::Spot(PAUSE + Vec3::Y * 0.9));
        self.turn(t + 1.5, -0.5, 0.3);
        self.turn(t + 2.2, 0., 0.4);
        self.think(t + 2.35, Mood::Deadpan, Gaze::You);
        t + 3.2
    }

    /// Everyone ran but the smallest, which opens one eye and finds itself alone with him.
    fn mercy(&mut self, t: f32) -> f32 {
        self.s.stage.push(t);
        self.stop(TINY, t, 0., |d| d == Do::Statue);
        self.ease(TINY, t, 0.8, 0., Do::Peek);
        self.look(TINY, t + 0.1, Gaze::Spot(at(-7., -3.) + Vec3::Y));
        self.look(TINY, t + 0.95, Gaze::Fire);
        self.think(t + 0.9, Mood::Cross, Gaze::Who(TINY));
        self.turn(t + 0.8, -0.9, 0.5);
        self.ease(TINY, t + 1.05, 0.8, 0.04, Do::Jolt);
        self.act(TINY, t + 1.9, 1.3, Do::Beg);
        // it does have one thing
        let near = at(-2.66, 1.92);
        let go = self.fetch(TINY, GIFT, t + 3.0, Gait::Scurry);
        self.think(t + 3.2, Mood::Deadpan, Gaze::Who(TINY));
        self.look(TINY, go, Gaze::Fire);
        let there = self.go(TINY, go, near, 118., Gait::Trot);
        self.ease(TINY, there - 0.1, 2.0, 0.25, Do::Offer);
        let took = self.present(there + 0.1, -1.);
        let has = self.hand_over(took);
        // they never went far
        self.s.stage.push(took + 1.0);
        for (i, who) in [MA, PA, BIG, MID].into_iter().enumerate() {
            let peep = [at(-5.0, -1.5), at(-5.9, -1.15), at(-5.35, -0.45), at(-4.75, 0.05)][i];
            let way = self.now[TINY] - peep;
            self.go(who, took + 0.6 + 0.35 * i as f32, peep, way.x.atan2(way.z).to_degrees(), Gait::Sneak);
            self.look(who, took + 1.5, Gaze::Who(TINY));
            self.act(who, took + 0.6, has - took - 0.4, Do::Low(0.3));
            self.act(who, has + 0.15 + 0.06 * i as f32, 1.5, Do::Cheer);
        }
        self.s.gifts[GIFT].hops.sort_by(|a, b| a.at.total_cmp(&b.at));
        self.spoils(has + 1.5)
    }

    fn decoy_plan(&mut self, t: f32) -> f32 {
        // off goes the smallest, round the front, with the present over its head
        self.s.stage.push(t);
        self.s.acts[TINY].push(Act { at: t, end: 999., ease: 0.3, out: 0.25, what: Do::Aloft });
        let mid = self.go(TINY, t + 0.2, at(-2.75, 2.85), 90., Gait::Trot);
        self.look(TINY, t + 0.2, Gaze::Spot(at(2., 3.)));
        let there = self.go(TINY, mid, at(2.12, 2.92), -148., Gait::Trot);
        self.bend(TINY, -0.10);
        self.think(mid - 0.3, Mood::Alert, Gaze::Who(TINY));
        self.turn(mid - 0.3, -0.4, 0.4);
        self.think(mid + 0.6, Mood::Wonder, Gaze::Who(TINY));
        self.turn(mid + 0.5, 0.85, there - mid - 0.5);
        self.stop(TINY, there + 0.1, 0.25, |d| d == Do::Aloft);
        self.ease(TINY, there - 0.15, 2.05, 0.25, Do::Offer);
        // and round the back goes she
        let creep = there - 0.9;
        let o = self.sneak(creep, false);
        for (i, who) in [PA, BIG, MID].into_iter().enumerate() {
            let near = HUDDLE[who].lerp(CHAIN[who], 0.45);
            self.go(who, creep + 0.8 + 0.3 * i as f32, near, 80., Gait::Sneak);
            self.act(who, creep + 0.8, 4.2, Do::Low(0.35));
            self.look(who, creep, Gaze::Who(MA));
        }
        let free = self.present(there + 0.1, 1.);
        let has = o + OUT;
        match self.roll.fate {
            Fate::Win => {
                // away on tiptoe with it, and he's none the wiser
                let off = has + 0.25;
                self.s.clock.extend([(has, OUT), (has + 60., OUT)]);
                self.stop(MA, off, 0.25, |d| d == Do::Heist);
                self.ease(MA, off - 0.25, 2.6, 0.25, Do::Offer);
                self.meat(off - 0.05, 0.3, 0., 0., Meat::Paws(MA));
                let back = self.walk(MA, off + 0.1, 1.6, at(-3.85, -0.30), 60., Gait::Back);
                for who in [PA, BIG, MID] { self.act(who, back - 0.9 + 0.1 * who as f32, 1.2, Do::Giggle); }
                self.meat(back + 0.3, 0.3, 0.05, 0., Meat::Hug(BIG));
                self.ease(BIG, back + 0.25, 2.4, 0.2, Do::Clutch);
                let bye = free.max(back + 0.3);
                // thank you, goodbye
                self.ease(TINY, bye, 1.3, 0.2, Do::Wave);
                self.wave(bye + 0.25, 1.);
                self.think(bye + 0.3, Mood::Happy, Gaze::Who(TINY));
                let t = bye + 1.4;
                let round = self.go(TINY, t, at(-1.2, 3.75), 270., Gait::Scurry);
                let home = self.go(TINY, round, at(-4.35, 1.75), 300., Gait::Scurry);
                self.s.stage.push(t);
                // hm?
                self.think(t + 0.9, Mood::Content, Gaze::You);
                self.turn(t + 0.9, 0., 0.5);
                self.think(t + 2.0, Mood::Confused, Gaze::Spot(Vec3::new(-0.45, 1.1, 0.5)));
                self.turn(t + 1.9, -0.25, 0.4);
                self.think(t + 3.0, Mood::Agog, Gaze::Who(BIG));
                self.turn(t + 2.9, -0.9, 0.3);
                self.think(t + 4.0, Mood::Deadpan, Gaze::You);
                self.turn(t + 3.9, 0., 0.4);
                self.spoils(home.max(t + 3.2))
            }
            Fate::Mercy => {
                // a drip gives her away. He looks at the rasher, and at what he's just been given
                let hold = has.max(free) + 0.7;
                self.s.clock.extend([(has, OUT), (hold, OUT + 0.3), (hold + 0.2, CAUGHT + 0.1), (hold + 60., CAUGHT + 0.2)]);
                self.beat(hold - 0.1, Beat::Splash(0., 10));
                self.sound(hold - 0.1, sound::EGG);
                self.think(hold, Mood::Alert, Gaze::Meat);
                self.turn(hold, -0.9, 0.35);
                self.statues(hold + 0.25, 3.6, &[PA, BIG, MID]);
                self.think(hold + 0.75, Mood::Cross, Gaze::Who(MA));
                self.look(TINY, hold, Gaze::Who(MA));
                self.look(TINY, hold + 1.3, Gaze::Fire);
                self.act(TINY, hold + 1.2, 2.6, Do::Beg);
                self.think(hold + 1.9, Mood::Deadpan, Gaze::Who(TINY));
                self.turn(hold + 1.8, 0.8, 0.5);
                self.sound(hold + 2.7, sound::SIGH);
                self.think(hold + 2.7, Mood::Tender, Gaze::Who(TINY));
                // oh, go on then
                self.think(hold + 3.6, Mood::Happy, Gaze::Who(MA));
                self.turn(hold + 3.5, -0.7, 0.5);
                self.wave(hold + 3.7, -1.);
                let off = hold + 4.3;
                self.stop(MA, off, 0.25, |d| d == Do::Heist);
                self.ease(MA, off - 0.25, 1.9, 0.25, Do::Offer);
                self.meat(off - 0.05, 0.3, 0., 0., Meat::Paws(MA));
                for who in [PA, BIG, MID, TINY] { self.act(who, off + 0.1 + 0.06 * who as f32, 1.4, Do::Cheer); }
                self.meat(off + 1.5, 0.4, 0.15, 0., Meat::Hug(BIG));
                self.ease(BIG, off + 1.45, 2.2, 0.2, Do::Clutch);
                let round = self.go(TINY, off + 1.6, at(-1.2, 3.75), 270., Gait::Scurry);
                let home = self.go(TINY, round, at(-4.35, 1.75), 300., Gait::Scurry);
                self.s.stage.push(off + 1.4);
                self.spoils(home)
            }
            Fate::Lose => {
                // he looks round, and there she is
                let hold = has.max(free) + 0.2;
                let late = hold - has;
                self.s.clock.extend([(has, OUT), (hold, OUT + 0.02)]);
                let o = o + late - 0.02;
                self.look(TINY, hold, Gaze::Who(MA));
                let round = self.go(TINY, hold + 0.3, at(-1.2, 3.75), 270., Gait::Scurry);
                self.go(TINY, round, CHAIN[TINY].lerp(HUDDLE[TINY], 0.35), 40., Gait::Scurry);
                self.s.stage.push(hold);
                self.hush(hold - 0.5, 1., 0.8);
                self.s.clock.push((o + PULL + 0.2, PULL + 0.2));
                self.statues(o + CAUGHT, 1.1, &[PA, BIG, MID]);
                let end = self.tug(o);
                let t = self.scorch(end, false);
                self.smug(t)
            }
        }
    }

    /// A hand goes up, and waggles.
    fn wave(&mut self, t: f32, side: f32) {
        let up = |x: f32| Spot::At(Vec3::new((1.18 + x) * side, 2.0, 0.85));
        self.s.tasks.push(Task { at: t, end: t + 1.95, side, keys: vec![(t, Spot::Side, 0.), (t + 0.45, up(0.), 0.), (t + 0.70, up(0.22), 0.), (t + 0.95, up(-0.05), 0.), (t + 1.20, up(0.22), 0.), (t + 1.95, Spot::Side, 0.)] });
    }

    fn fish_plan(&mut self, t: f32) -> f32 {
        // Pa has been waiting all week for this
        let bank = at(-3.62, 0.42);
        self.s.stage.push(t);
        self.think(t + 0.2, Mood::Content, Gaze::You);
        let there = self.go(PA, t, bank, 92., Gait::Sneak);
        if self.roll.arrival == 2 {
            self.stop(TINY, there, 0.3, |d| matches!(d, Do::Ride(_)));
        }
        let seats = [at(-3.55, -1.30), bank, at(-4.95, 0.65), at(-4.75, 1.75), at(-4.05, 2.45)];
        for who in [MA, BIG, MID, TINY] {
            let way = Vec3::new(-0.9, 0., 0.3) - seats[who];
            let go = if who == TINY && self.roll.arrival == 2 { there } else { t + [1.5, 0., 0.9, 1.15, 1.4][who] };
            self.go(who, go, seats[who], way.x.atan2(way.z).to_degrees(), Gait::Sneak);
            self.look(who, t + 1.5, Gaze::Who(PA));
        }
        let sat = self.s.legs[TINY].last().map_or(there, |l| l.end);
        self.set_down(TINY, GIFT, sat + 0.1);
        self.look(PA, there, Gaze::Meat);
        let up = [(0., 1.15), (there, 1.15)];
        self.s.rod = [up.to_vec(), vec![(0., 0.34), (there, 0.34)], vec![(0., 0.), (there, 0.)], vec![(0., 0.14), (there, 0.14)]];
        // back, and over it goes
        let mut cast = there + 0.5;
        let tries = if self.roll.luck.x < 0.55 { 2 } else { 1 };
        for n in 0..tries {
            let last = n + 1 == tries;
            self.s.rod[0].extend([(cast, 1.15), (cast + 0.55, 2.05), (cast + 0.95, 0.52)]);
            self.s.rod[1].extend([(cast, 0.34), (cast + 0.55, 0.40), (cast + 1.15, 0.90)]);
            self.s.rod[3].extend([(cast, 0.14), (cast + 0.55, 0.55), (cast + 1.2, 0.10)]);
            self.sound(cast + 0.62, sound::WHOOSH);
            if last { break; }
            // not that
            self.s.rod[0].extend([(cast + 1.3, 0.34), (cast + 2.1, 0.34), (cast + 2.7, 1.15)]);
            self.s.rod[1].extend([(cast + 1.35, 1.30), (cast + 2.1, 1.30), (cast + 2.7, 0.34)]);
            self.sound(cast + 1.35, sound::KNOCK);
            self.think(cast + 1.4, Mood::Confused, Gaze::Spot(Vec3::new(-1.5, 0.2, 0.9)));
            self.turn(cast + 1.35, -0.5, 0.3);
            self.statues(cast + 1.55, 1.25, &[MA, BIG, MID, TINY]);
            self.think(cast + 2.3, Mood::Deadpan, Gaze::You);
            self.turn(cast + 2.25, 0., 0.3);
            self.think(cast + 2.9, Mood::Content, Gaze::You);
            cast += 3.3;
        }
        let dip = cast + 1.0;
        self.s.rod[2].extend([(dip, 0.), (dip + 0.45, 1.)]);
        self.beat(dip + 0.45, Beat::Splash(0., 9));
        self.sound(dip + 0.45, sound::EGG);
        for who in [MA, BIG, MID, TINY] { self.look(who, dip, Gaze::Meat); self.ease(who, dip + 0.5, 1.5, 0.25, Do::Low(0.5)); }
        // wait for it...
        let bite = dip + 2.0;
        self.think(bite - 0.6, Mood::Confused, Gaze::Spot(Vec3::new(-0.6, 1.0, 0.5)));
        self.s.rod[0].extend([(bite - 0.1, 0.52), (bite + 0.9, 1.02)]);
        self.s.rod[1].extend([(bite, 0.95), (bite + 0.9, 0.62)]);
        self.s.rod[2].extend([(bite, 1.), (bite + 0.5, 0.)]);
        self.meat(bite, 0.10, 0., 0., Meat::Hook);
        self.beat(bite + 0.05, Beat::Splash(0.3, 16));
        self.beat(bite + 0.05, Beat::Jolt(0.3));
        for who in KIDS { self.act(who, bite + 0.6 + 0.07 * who as f32, 1.5, Do::Giggle); }
        // past his nose it goes, one way and then the other
        self.s.rod[3].extend([(bite + 0.5, 0.15), (bite + 1.4, 0.62), (bite + 4.0, 0.62)]);
        self.think(bite + 0.5, Mood::Alert, Gaze::Meat);
        self.turn(bite + 0.5, -0.55, 0.5);
        self.think(bite + 1.3, Mood::Agog, Gaze::Meat);
        let now = bite + 3.6;
        if self.roll.fate == Fate::Win {
            // heave, and it sails over his head and theirs
            self.s.rod[0].extend([(now - 0.15, 0.95), (now + 0.35, 2.15), (now + 2.0, 1.5)]);
            self.s.rod[1].extend([(now, 0.62), (now + 0.5, 0.40)]);
            self.sound(now + 0.1, sound::WHOOSH);
            self.meat(now + 0.22, 1.15, 1.15, 1., Meat::Hat(TINY));
            self.all_look(now + 0.3, Gaze::Meat);
            self.think(now + 0.1, Mood::Surprised, Gaze::Meat);
            self.turn(now + 0.1, -0.9, 0.5);
            let land = now + 1.37;
            self.sound(land, sound::SLAP);
            self.ease(TINY, land - 0.02, 2.0, 0.08, Do::Hat);
            self.beat(land, Beat::Dust(TINY));
            self.all_look(land + 0.2, Gaze::Who(TINY));
            self.think(land + 0.5, Mood::Cross, Gaze::Who(PA));
            for who in [MA, BIG, MID] { self.act(who, land + 0.8 + 0.07 * who as f32, 1.6, Do::Cheer); }
            self.ease(PA, land + 0.3, 1.4, 0.2, Do::Nod);
            self.meat(land + 1.75, 0.3, 0., 0., Meat::Hug(TINY));
            self.ease(TINY, land + 1.7, 1.3, 0.2, Do::Clutch);
            self.think(land + 1.9, Mood::Deadpan, Gaze::You);
            self.turn(land + 1.8, 0., 0.4);
            return self.spoils(land + 2.6);
        }
        // he takes a breath, and there's no more string
        self.think(now - 0.5, Mood::Deadpan, Gaze::You);
        self.turn(now - 0.5, -0.2, 0.3);
        self.think(now, Mood::Blow, Gaze::Meat);
        self.turn(now, -0.7, 0.3);
        self.sound(now + 0.05, sound::BREATH);
        self.s.snap = now + 0.35;
        for k in 0..8 { self.beat(now + 0.35 + 0.045 * k as f32, Beat::Burn); }
        self.sound(now + 0.35, sound::WHOOSH);
        self.meat(now + 0.38, 0.42, 0., 0., Meat::Pan);
        self.beat(now + 0.80, Beat::Splash(0.4, 24));
        self.sound(now + 0.80, sound::BACON);
        self.beat(now + 0.80, Beat::Jolt(0.45));
        self.s.rod[0].extend([(now + 0.35, 1.02), (now + 0.60, 1.45), (now + 1.6, 0.85)]);
        for (i, who) in [PA, MA, BIG, MID, TINY].into_iter().enumerate() { self.ease(who, now + 0.45 + 0.05 * i as f32, 0.9, 0.05, Do::Jolt); }
        self.think(now + 1.0, Mood::Smug, Gaze::Who(PA));
        // Pa looks at the stick. Everyone looks at Pa
        self.look(PA, now + 1.5, Gaze::Gift(TOOL));
        for who in [MA, BIG, MID, TINY] { self.look(who, now + 1.5, Gaze::Who(PA)); }
        self.ease(PA, now + 1.6, 2.1, 0.3, Do::Droop);
        for who in KIDS { self.ease(who, now + 1.9 + 0.1 * who as f32, 1.8, 0.3, Do::Droop); }
        let t = now + 3.6;
        if self.roll.fate == Fate::Mercy {
            self.think(t - 1.0, Mood::Deadpan, Gaze::Who(TINY));
            self.sound(t - 0.3, sound::SIGH);
            self.think(t - 0.3, Mood::Tender, Gaze::Who(TINY));
            // the smallest goes up to him by itself
            self.look(TINY, t, Gaze::Fire);
            let go = self.fetch(TINY, GIFT, t + 0.1, Gait::Scurry);
            self.look(TINY, go, Gaze::Fire);
            let there = self.go(TINY, go, at(-2.66, 1.92), 118., Gait::Trot);
            self.ease(TINY, there - 0.1, 2.0, 0.25, Do::Offer);
            for who in [MA, PA, BIG, MID] { self.look(who, t + 0.2, Gaze::Who(TINY)); }
            let took = self.present(there + 0.1, -1.);
            let has = self.hand_over(took);
            for who in [MA, PA, BIG, MID] { self.act(who, has + 0.1 + 0.06 * who as f32, 1.5, Do::Cheer); }
            return self.spoils(has + 1.5);
        }
        // home they go, in order of size
        let mut last = t;
        self.cut(t);
        for (i, who) in [PA, MA, BIG, MID, TINY].into_iter().enumerate() {
            let go = t + 0.45 * i as f32;
            // and not without its cone, or whatever it was
            let go = if who == TINY { self.fetch(TINY, GIFT, go - 0.9, Gait::Trot) } else { go };
            last = self.go(who, go, TREES, -120., Gait::Trot);
            self.ease(who, go - 0.1, last - go + 0.3, 0.3, Do::Droop);
            self.look(who, go, Gaze::Spot(at(-9., -4.)));
        }
        self.smug(t + 1.2).max(last + 0.3)
    }

    fn trade_plan(&mut self, t: f32) -> f32 {
        // hats off, best behaviour
        self.s.stage.push(t);
        let line = [at(-3.55, -0.10), at(-4.55, 0.35), at(-4.10, 1.55), at(-3.72, 2.42), at(-2.66, 1.92)];
        for who in [MA, PA, BIG, MID] {
            let way = Vec3::new(-0.4, 0., 0.5) - line[who];
            self.go(who, t + [0.9, 0.7, 0.2, 0.][who], line[who], way.x.atan2(way.z).to_degrees(), Gait::March);
            self.look(who, t + 1.0, Gaze::Fire);
        }
        self.think(t + 0.8, Mood::Alert, Gaze::Who(MA));
        self.turn(t + 0.7, -0.9, 0.4);
        self.think(t + 1.7, Mood::Confused, Gaze::Who(PA));
        let down = t + 2.9;
        if self.roll.arrival == 2 {
            self.stop(TINY, down, 0.3, |d| matches!(d, Do::Ride(_)));
            self.s.from[TINY] = line[PA] + Vec3::new(0.55, 0., 0.5);
            self.now[TINY] = self.s.from[TINY];
        } else {
            self.go(TINY, t + 0.6, at(-4.55, 2.95), 110., Gait::March);
        }
        // go on. Go on!
        let push = self.s.legs[TINY].last().map_or(down, |l| l.end.max(down));
        self.look(MA, push - 0.3, Gaze::Who(TINY));
        self.act(MA, push - 0.2, 1.1, Do::Beckon);
        self.look(TINY, push - 0.2, Gaze::Who(MA));
        self.act(TINY, push - 0.2, 0.8, Do::Nod);
        self.look(TINY, push + 0.6, Gaze::Fire);
        let there = self.go(TINY, push + 0.6, line[TINY], 118., Gait::Trot);
        self.think(push + 0.5, Mood::Deadpan, Gaze::Who(TINY));
        self.ease(TINY, there - 0.1, 2.0, 0.25, Do::Offer);
        self.look(MA, there, Gaze::Fire);
        let took = self.present(there + 0.1, -1.);
        // and now, if it isn't too much trouble
        for who in ALL { self.act(who, took - 0.5 + 0.1 * who as f32, 2.6, Do::Beg); }
        self.all_look(took, Gaze::Fire);
        self.think(took + 0.5, Mood::Confused, Gaze::Who(MA));
        self.think(took + 1.2, Mood::Deadpan, Gaze::Spot(Vec3::new(-0.3, 0.95, 0.2)));
        self.turn(took + 1.1, -0.2, 0.3);
        let has = self.hand_over(took + 2.0);
        for who in [MA, PA, BIG, MID] { self.act(who, has + 0.1 + 0.06 * who as f32, 1.5, Do::Cheer); }
        self.spoils(has + 1.5)
    }

    // ---------------------------------------------------------------- what they do with it

    /// Somebody has the rasher. They eat it here, or carry it home. Returns when they've gone.
    fn spoils(&mut self, t: f32) -> f32 {
        let t = ALL.iter().map(|&w| self.s.legs[w].last().map_or(0., |l| l.end)).fold(t, f32::max);
        for who in ALL { self.stop(who, t + 0.3, 0.3, |d| !matches!(d, Do::Carry | Do::Pole | Do::Fish)); }
        if self.roll.party == 0 { self.feast(t) } else { self.parade(t) }
    }

    /// One at each end, working toward the middle.
    fn feast(&mut self, t: f32) -> f32 {
        self.s.stage.push(t);
        self.think(t + 0.4, Mood::Deadpan, Gaze::Meat);
        self.turn(t + 0.3, -0.6, 0.5);
        let z = 2.72;
        let holder = self.s.meat.iter().rev().find_map(|h| match h.to { Meat::Hug(w) | Meat::Hat(w) | Meat::Paws(w) => Some(w), _ => None }).unwrap_or(TINY);
        let a = self.go(BIG, t, at(-4.81, z), 90., Gait::Trot);
        let b = self.go(MID, t + 0.1, at(-2.65, z), 270., Gait::Trot);
        self.bend(MID, 0.10);
        // the grown-ups settle where they can see
        self.go(MA, t + 0.2, at(-4.44, 0.34), 62., Gait::Trot);
        let ready = a.max(b) + 0.15;
        let over = if holder == TINY {
            // it holds it up between them
            let c = self.go(TINY, t + 0.1, at(-3.66, z + 0.15), 0., Gait::Trot);
            self.ease(TINY, t, c - t + 0.1, 0.2, Do::Clutch);
            self.ease(TINY, c - 0.1, (ready - c).max(0.2) + 0.5, 0.2, Do::Aloft);
            self.meat(c, 0.3, 0., 0., Meat::Paws(TINY));
            ready.max(c + 0.35)
        } else {
            self.go(TINY, t + 0.1, WING, 272., Gait::Trot);
            self.ease(holder, t, ready - t + 0.3, 0.2, Do::Clutch);
            ready
        };
        self.meat(over, 0.28, 0., 0., Meat::Mouths(BIG, MID));
        if holder == TINY {
            // and gets out from between them
            self.go(TINY, over + 0.45, WING, 272., Gait::Trot);
            self.bend(TINY, -0.42);
        }
        for who in [BIG, MID] { self.look(who, over - 0.4, Gaze::Who(BIG + MID - who)); }
        for who in [MA, TINY] { self.look(who, over, Gaze::Meat); }
        let (start, stop) = (over + 0.45, over + 4.35);
        self.s.gnaw = (start, stop);
        for who in [BIG, MID] { self.ease(who, over, stop - over + 0.15, 0.2, Do::Gnaw); }
        // closer, and closer
        let y = [90., 270.];
        for (i, who) in [BIG, MID].into_iter().enumerate() {
            let to = at(if i == 0 { -4.51 } else { -2.97 }, z);
            self.walk(who, start, stop - start, to, y[i], Gait::Thrown);
            if let Some(l) = self.s.legs[who].last_mut() { l.gait = Gait::Back; }
        }
        for k in 0..9 {
            let c = start + 0.2 + 0.43 * k as f32;
            self.beat(c, Beat::Crumbs(if k % 2 == 0 { BIG } else { MID }));
            self.sound(c, if k % 3 == 0 { sound::CRUNCH } else { sound::CRUMBS });
        }
        // he is not watching. He is not hungry at all
        self.think(over + 0.8, Mood::Hungry, Gaze::Meat);
        self.turn(over + 0.7, -0.9, 0.4);
        self.think(over + 2.3, Mood::Deadpan, Gaze::You);
        self.turn(over + 2.2, 0., 0.4);
        self.think(over + 3.1, Mood::Tender, Gaze::Meat);
        self.turn(over + 3.0, -0.8, 0.5);
        let done = self.toast(t + 0.3);
        // and their noses bump, and the last of it goes up in the air
        self.sound(stop + 0.1, sound::KNOCK);
        for (i, who) in [BIG, MID].into_iter().enumerate() {
            self.ease(who, stop + 0.1, 0.8, 0.05, Do::Bump);
            let to = at(if i == 0 { -4.80 } else { -2.70 }, z);
            self.walk(who, stop + 0.12, 0.4, to, y[i], Gait::Thrown);
        }
        self.meat(stop + 0.1, 0.9, 0.95, 2., Meat::Mouth(TINY));
        self.all_look(stop + 0.15, Gaze::Meat);
        self.meat(stop + 1.0, 0.06, 0., 0., Meat::Gone);
        self.ease(TINY, stop + 0.92, 1.3, 0.12, Do::Munch);
        self.beat(stop + 1.05, Beat::Crumbs(TINY));
        self.sound(stop + 1.05, sound::CRUNCH);
        self.sound(stop + 2.1, sound::GULP);
        self.all_look(stop + 1.1, Gaze::Who(TINY));
        for who in [MA, BIG, MID] { self.act(who, stop + 1.2 + 0.05 * who as f32, 1.1, Do::Giggle); }
        self.think(stop + 1.0, Mood::Happy, Gaze::Who(TINY));
        for who in KIDS { self.ease(who, stop + 2.35, 1.6, 0.3, Do::Belly); }
        self.farewell((stop + 3.7).max(done), false)
    }

    /// A marshmallow on a stick, which is what a fire is for. Returns when Pa has finished with it.
    fn toast(&mut self, t: f32) -> f32 {
        let fork = self.has(TOOL, Place::Fork(PA)) || self.lies(TOOL).is_some();
        if !fork || self.s.gifts[TOOL].kind != Kind::Fork {
            self.go(PA, t, at(-5.25, 0.85), 72., Gait::Trot);
            self.look(PA, t, Gaze::Meat);
            return t;
        }
        let go = self.fetch(PA, TOOL, t, Gait::Trot);
        let there = self.go(PA, go, at(-3.56, 1.16), 98., Gait::Trot);
        self.look(PA, go + 0.1, Gaze::Spot(Vec3::new(-1.3, 0.7, 0.9)));
        let (fire, off) = (there + 3.7, there + 6.3);
        self.ease(PA, there - 0.1, off - there, 0.5, Do::Roast);
        // white, gold, and then he looks away for one second
        self.look(PA, there + 2.5, Gaze::Who(MID));
        self.look(PA, fire + 0.35, Gaze::Spot(Vec3::new(-1.3, 0.8, 0.9)));
        self.s.toast = vec![(0., 0.), (there + 0.6, 0.), (there + 3.0, 1.), (fire, 1.15), (fire + 1.6, 2.), (off + 1.55, 2.), (off + 1.6, 3.)];
        self.sound(fire, sound::WHOOSH);
        for k in 0..16 { self.beat(fire + 0.1 * k as f32, Beat::Alight); }
        self.ease(PA, fire + 0.35, 0.8, 0.05, Do::Jolt);
        self.ease(PA, fire + 0.95, 0.95, 0.15, Do::Puff);
        for k in 0..3 { self.sound(fire + 1.0 + 0.28 * k as f32, sound::BREATH); }
        // perfect
        self.look(PA, off - 0.1, Gaze::Gift(TOOL));
        self.ease(PA, off + 0.15, 0.9, 0.2, Do::Nod);
        self.ease(PA, off + 1.1, 1.8, 0.2, Do::Munch);
        self.beat(off + 1.6, Beat::Crumbs(PA));
        self.sound(off + 1.6, sound::CRUNCH);
        off + 3.0
    }

    /// Home with it on their heads, in step.
    fn parade(&mut self, t: f32) -> f32 {
        self.s.stage.push(t);
        self.think(t + 0.5, Mood::Deadpan, Gaze::Meat);
        self.turn(t + 0.4, -0.7, 0.5);
        let holder = self.s.meat.iter().rev().find_map(|h| match h.to { Meat::Hug(w) | Meat::Hat(w) | Meat::Paws(w) => Some(w), _ => None }).unwrap_or(TINY);
        // fall in
        let spots = [at(-3.55, 0.15), at(-5.55, -0.55), at(-4.85, 0.55), at(-4.25, 1.25), at(-3.45, 2.15)];
        let home = |v: Vec3| { let w = TREES - v; w.x.atan2(w.z).to_degrees() };
        let mut ready = t;
        for who in ALL {
            let yaw = match who { PA => home(spots[PA]), BIG => { let w = spots[PA] - spots[BIG]; w.x.atan2(w.z).to_degrees() } _ => { let w = spots[BIG] - spots[MID]; w.x.atan2(w.z).to_degrees() } };
            let t = t + 0.05 * who as f32;
            let t = if who == PA { self.fetch(PA, TOOL, t, Gait::Trot) } else { t };
            ready = ready.max(self.go(who, t, spots[who], yaw, Gait::Trot));
        }
        if holder == TINY || holder == MA { self.ease(holder, t, ready - t + 0.3, 0.2, Do::Clutch); }
        let up = ready + 0.1;
        for who in [BIG, MID] { self.ease(who, up - 0.25, 30., 0.25, Do::Porter); }
        self.meat(up, 0.5, 0.30, 0., Meat::Heads(BIG, MID));
        self.sound(up + 0.5, sound::SLAP);
        for who in [MA, TINY] { self.act(who, up + 0.5, 1.0, Do::Cheer); }
        self.think(up + 0.4, Mood::Agog, Gaze::Meat);
        // left, right, left, right
        let go = up + 1.1;
        let start = spots[BIG];
        let turn_at = at(-5.75, -1.35);
        let mut last = go;
        for (who, lag) in [(PA, -0.55), (BIG, 0.), (MID, 0.), (MA, 0.75)] {
            let t = go + lag;
            // the two with the load keep their distance
            let gap = if who == MID { (spots[MID] - start).length() } else { 0. };
            let first = if who == MID { turn_at - (TREES - turn_at).normalize() * gap } else { turn_at };
            let d = if who == BIG || who == MID { start.distance(turn_at) / 1.25 } else { self.now[who].distance(first) / 1.25 };
            let a = self.walk(who, t, d.max(0.5), first, home(turn_at), Gait::March);
            last = self.walk(who, a, TREES.distance(turn_at) / 1.45, TREES - (TREES - turn_at).normalize() * gap, home(turn_at), Gait::March).max(last);
            self.look(who, t, Gaze::Spot(TREES + Vec3::Y));
        }
        for k in 0..6 { self.sound(go + 0.3 + 0.62 * k as f32, sound::PATTER); }
        self.think(go + 0.9, Mood::Happy, Gaze::Meat);
        let end = self.farewell(go + 1.2, true);
        self.meat(last.max(end - 0.3), 0., 0., 0., Meat::Gone);
        end.max(last + 0.2)
    }

    /// The rest go. The smallest stays a moment to leave him something, or to wave.
    fn farewell(&mut self, t: f32, gone: bool) -> f32 {
        let mut last = t;
        if !gone {
            for (i, who) in [PA, MA, BIG, MID].into_iter().enumerate() {
                let go = t + 0.30 * i as f32;
                last = last.max(self.go(who, go, TREES + Vec3::Z * (0.3 * i as f32 - 0.5), -120., if who < BIG { Gait::Trot } else { Gait::Scurry }));
                self.look(who, go, Gaze::Spot(TREES + Vec3::Y));
            }
        }
        let t = t + 0.5;
        let mut wave = t + 0.2;
        // has he still to be given it?
        if self.has(GIFT, Place::Paws(TINY)) || self.lies(GIFT).is_some_and(|s| !SHELF.contains(&s)) {
            let go = self.fetch(TINY, GIFT, t, Gait::Scurry);
            let near = at(-2.66, 1.92);
            self.look(TINY, go, Gaze::Fire);
            let there = self.go(TINY, go, near, 118., Gait::Scurry);
                self.ease(TINY, there - 0.1, 2.0, 0.25, Do::Offer);
            wave = self.present(there + 0.1, -1.) + 0.2;
        } else {
            let way = Vec3::new(0., 0., 0.4) - self.now[TINY];
            let yaw = way.x.atan2(way.z).to_degrees();
            self.walk(TINY, t, 0.3, self.now[TINY] + way.with_y(0.).normalize() * 0.05, yaw, Gait::Back);
            self.look(TINY, t, Gaze::Fire);
        }
        self.ease(TINY, wave, 1.9, 0.2, Do::Wave);
        self.think(wave + 0.3, Mood::Happy, Gaze::Who(TINY));
        self.turn(wave + 0.2, -0.8, 0.4);
        self.wave(wave + 0.5, -1.);
        let off = wave + 2.0;
        let bye = self.flee(TINY, off);
        self.s.stage.push(off + 1.0);
        self.think(off + 0.7, Mood::Tender, Gaze::Who(TINY));
        self.turn(off + 1.6, 0., 0.6);
        self.think(off + 1.8, Mood::Content, Gaze::You);
        bye.max(last).max(off + 2.5)
    }
}

/// Write the whole thing out.
pub fn write(roll: Roll) -> Script {
    let trees = ALL.map(|who| TREES + Vec3::new(0., 0., 0.25 * who as f32 - 0.5) * if who == MA { 0. } else { 1. });
    let mut p = Pen { s: Script { from: trees, snap: f32::MAX, ..Default::default() }, now: trees, roll };
    p.bring(roll.gift, Place::Paws(TINY));
    p.bring(Kind::Cap, Place::Head(TINY));
    if roll.plan == Plan::Fish {
        p.bring(Kind::Rod, Place::Rod(PA));
        // over his shoulder, until he gets there
        p.s.rod = [vec![(0., 1.15)], vec![(0., 0.34)], vec![(0., 0.)], vec![(0., 0.14)]];
        p.keep(PA, 0., Do::Fish);
    } else {
        p.bring(Kind::Fork, Place::Fork(PA));
        p.keep(PA, 0., Do::Pole);
    }
    p.keep(TINY, 0., Do::Carry);
    let clear = p.arrive();
    if roll.plan == Plan::Tug && roll.arrival == 2 {
        // down you get
        p.stop(TINY, clear + 1.6, 0.3, |d| matches!(d, Do::Ride(_)));
        p.s.from[TINY] = HUDDLE[TINY];
        p.now[TINY] = HUDDLE[TINY];
    }
    if roll.plan == Plan::Decoy && roll.arrival == 2 {
        p.stop(TINY, clear + 0.2, 0.3, |d| matches!(d, Do::Ride(_)));
        p.s.from[TINY] = HUDDLE[TINY];
        p.now[TINY] = HUDDLE[TINY];
    }
    if roll.plan == Plan::Fish && roll.arrival == 2 {
        p.s.from[TINY] = at(-4.05, 1.10);
        p.now[TINY] = p.s.from[TINY];
    }
    let end = match roll.plan {
        Plan::Tug => p.tug_plan(clear),
        Plan::Decoy => p.decoy_plan(clear),
        Plan::Fish => p.fish_plan(clear),
        Plan::Trade => p.trade_plan(clear),
    };
    let mut s = p.s;
    s.end = end + 0.4;
    // until somebody has it, a tap sends them all running
    s.safe = s.meat.iter().map(|h| h.at).chain(s.tasks.iter().map(|k| k.at)).fold(f32::MAX, f32::min);
    for acts in &mut s.acts { acts.sort_by(|a, b| a.at.total_cmp(&b.at)); }
    for looks in &mut s.looks { looks.sort_by(|a, b| a.0.total_cmp(&b.0)); }
    s.mind.sort_by(|a, b| a.0.total_cmp(&b.0));
    for k in [&mut s.turns, &mut s.hush, &mut s.clock] { k.sort_by(|a, b| a.0.total_cmp(&b.0)); }
    s.stage.sort_by(f32::total_cmp);
    s
}

/// Everyone drops what they're doing and runs, each from where it is.
pub fn scatter(t: f32, from: [Vec3; FAMILY], carried: Vec<super::play::Gift>, hush: f32, turn: f32) -> Script {
    let mut p = Pen { s: Script { from, snap: f32::MAX, ..Default::default() }, now: from, roll: Roll { plan: Plan::Tug, fate: Fate::Lose, gift: Kind::Cone, shelf: 0, arrival: 0, party: 0, luck: Vec2::ZERO } };
    p.s.gifts = carried;
    p.s.hush = vec![(t, hush), (t + 0.4, 0.)];
    p.s.turns = vec![(t, turn), (t + 0.25, -1.), (t + 1.7, -0.9), (t + 2.5, 0.)];
    p.all_look(0., Gaze::Fire);
    for i in [GIFT, TOOL] {
        match p.s.gifts.get(i).map(|g| g.hops[0].to) {
            Some(Place::Paws(w)) => p.keep(w, 0., Do::Carry),
            Some(Place::Fork(w)) => p.keep(w, 0., Do::Pole),
            Some(Place::Rod(w)) => {
                p.s.rod = [vec![(0., 1.15)], vec![(0., 0.34)], vec![(0., 0.)], vec![(0., 0.25)]];
                p.keep(w, 0., Do::Fish);
            }
            _ => {}
        }
    }
    let mut end = t;
    for (i, who) in [MA, PA, BIG, MID, TINY].into_iter().enumerate() {
        // those still in the trees stay there
        if from[who].distance(TREES) < 1.5 { continue; }
        p.ease(who, t, 0.5, 0.05, Do::Jolt);
        end = p.flee(who, t + 0.30 + 0.09 * i as f32).max(end);
    }
    p.think(t, Mood::Surprised, Gaze::Who(MA));
    p.think(t + 0.95, Mood::Cross, Gaze::Who(PA));
    p.think(end + 0.4, Mood::Smug, Gaze::You);
    p.s.end = end + 2.2;
    p.s
}
