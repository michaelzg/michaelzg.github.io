//! The Catch of the Day. A fish drops out of the sky into the skillet, finds out how hot it is, and takes breakfast
//! apart trying to leave. The spirit can't look away for a second of it.
//!
//! The whole visit is a list of hops, rolled at the start. Everything else (the bend of the spine, the tilt of the
//! pan, where the bacon went) is worked out from the time since the last one landed. What ends up on the ground is
//! left there, and `ants.rs` takes it from there.

pub(crate) mod body;

use glam::{vec3, Mat3, Mat4, Quat, Vec2, Vec3, Vec4};
use web_sys::WebGl2RenderingContext as GL;

use crate::face::{Expr, Mood};
use crate::guest::{keys, Cue, Look, Slice, GROUND};
use crate::pets::Rotation;
use crate::{gfx, shaders, smooth, sound, srgb, Piece, Pose, Rng, PI, TAU};

use body::{Species, SPECIES};

pub const KIND: usize = 7;
/// How many kinds of fish there are.
pub const KINDS: usize = SPECIES.len();
pub const END: f32 = 30.;

// Seconds from the start.
const FALL: f32 = 0.70;
const SPLAT: f32 = 1.85;
const HOT: f32 = 3.45;
const PANT: f32 = 7.86;
/// Two goes at getting out that come down in the pan again, a deep breath, and one that doesn't.
const TRIES: [(f32, f32, f32); 2] = [(9.20, 9.80, 0.80), (10.15, 10.90, 1.25)];
const BREATH: f32 = 11.20;
const ESCAPE: f32 = 12.05;
const GROUNDED: f32 = 13.02;
const SCREAM: f32 = 14.85;
const TURN: f32 = 15.50;
const SOAK: f32 = 16.00;
const WRONG_WAY: f32 = 16.90;
const LAST_LOOK: f32 = 20.10;
const OFF: f32 = 21.55;
const PLUNGE: f32 = 24.95;
const ANTS: f32 = 25.85;
const YOU: f32 = 28.95;
/// How long a piece lies there before it stops being part of the visit.
const SETTLE: f32 = 0.5;

/// The top of the food in the pan.
const PAN: f32 = 0.99;
/// Where it falls from.
const SKY: f32 = 6.4;

/// How far each part is inked.
pub const INK: [(f32, u32); body::PARTS] =
    [(1.8, 0x1c1220), (1.35, 0x2a1624), (1.35, 0x2a1624), (1.5, 0x140c16), (1.35, 0x2a1220), (0.8, 0x2a1624)];

fn hold(t: f32, a: f32, b: f32, c: f32, d: f32) -> f32 {
    smooth(a, b, t) * (1. - smooth(c, d, t))
}

/// From one place to the next, in the air between `go` and `land`.
#[derive(Clone, Copy)]
struct Hop {
    go: f32,
    land: f32,
    at: Vec3,
    /// Heading, nose up, and roll about its own length. They aren't wrapped, so a full turn stays a full turn.
    turn: Vec3,
    height: f32,
    on: On,
}

#[derive(Clone, Copy, PartialEq)]
enum On {
    Pan,
    Ground,
    Nothing,
}

/// Where a piece of breakfast is, or who has it.
#[derive(Clone, Copy)]
enum Spot {
    /// Somewhere in the pan, which may be tipping.
    Pan(Vec3, Quat),
    Out(Vec3, Quat),
    Hat,
}

#[derive(Clone, Copy)]
struct Leg {
    go: f32,
    land: f32,
    to: Spot,
    height: f32,
    turns: f32,
}

/// One piece of breakfast, and everywhere it goes.
struct Morsel {
    node: usize,
    egg: bool,
    home: (Vec3, Quat),
    axis: Vec3,
    legs: Vec<Leg>,
}

impl Morsel {
    /// When it's on the ground for good.
    fn down(&self) -> Option<f32> {
        self.legs.last().filter(|l| matches!(l.to, Spot::Out(..))).map(|l| l.land + SETTLE)
    }
}

pub struct Flop {
    pub t: f32,
    kind: usize,
    coat: usize,
    seed: f32,
    size: f32,
    stage: Mat3,
    /// The way it leaves: 1 for the viewer's right.
    side: f32,
    hops: Vec<Hop>,
    morsels: Vec<Morsel>,
    reduced: bool,
    /// The skillet's movement away from rest, and the spirit's mouth, as they are in this frame.
    pub pan: Mat4,
    pub mouth: Vec3,
}

/// A piece in the pan as the visit begins: its node, whether it's an egg, and its place.
pub type Plate = (usize, bool, Vec3, Quat);

impl Flop {
    pub fn new(kind: usize, theta: f32, reduced: bool, rng: &mut Rng, plates: &[Plate]) -> Self {
        let species = &SPECIES[kind];
        let stage = Mat3::from_rotation_y(theta);
        let side = if rng.next() < 0.5 { 1. } else { -1. };
        let size = rng.range(0.94, 1.08);
        let mut v = Self {
            t: 0., kind, coat: (rng.next() * species.coats.len() as f32) as usize % species.coats.len(),
            seed: rng.range(0., 40.), size, stage, side, hops: vec![], morsels: vec![], reduced,
            pan: Mat4::IDENTITY, mouth: stage * vec3(0., 0.3, 1.),
        };
        v.choreograph(theta, rng);
        v.serve(plates, rng);
        v
    }

    fn species(&self) -> &'static Species {
        &SPECIES[self.kind]
    }

    fn place(&self, x: f32, z: f32, y: f32) -> Vec3 {
        (self.stage * vec3(x, 0., z)).with_y(y)
    }

    fn choreograph(&mut self, theta: f32, rng: &mut Rng) {
        let (s, calm) = (self.side, if self.reduced { 0.4 } else { 1. });
        // The heading whose nose points along a direction on the ground.
        let heading = |d: Vec3| f32::atan2(-d.z, d.x);
        let near = |want: f32, last: f32| last + (want - last + PI).rem_euclid(TAU) - PI;
        let quarter = PI * 0.5;

        let across = theta + if s > 0. { 0. } else { PI };
        // Out of a clear sky, turning over as it comes. A quarter of the drop as the height makes it a free fall.
        let mut turn = vec3(across - 0.9 * s, if self.reduced { 0. } else { 0.6 - TAU }, 0.);
        self.hops.push(Hop { go: -1., land: FALL, at: self.place(0.12 * s, -0.15, SKY), turn, height: 0., on: On::Nothing });
        let mut roll = if rng.next() < 0.5 { 1. } else { -1. };
        turn = vec3(across + 0.35 * s, 0., roll * quarter);
        self.hops.push(Hop { go: FALL, land: SPLAT, at: self.place(0., 0.05, PAN), turn, height: (SKY - PAN) * 0.25, on: On::Pan });

        let beats = [(4.00, 4.42), (4.62, 5.02), (5.18, 5.58), (5.74, 6.14), (6.30, 6.72), (6.85, 7.26), (7.40, PANT)];
        for (i, (go, land)) in beats.into_iter().enumerate() {
            let jitter = if i == 6 { 0. } else { rng.range(-0.03, 0.03) };
            // over onto the other cheek, and round to face somewhere new
            let way = if rng.next() < 0.5 { 1. } else { -1. };
            turn.z += way * PI * if i % 3 == 2 && !self.reduced { 3. } else { 1. };
            turn.x += rng.range(0.7, 2.3) * calm * if rng.next() < 0.5 { 1. } else { -1. };
            if i == 6 {
                // end up across the pan, where he can see its face
                turn.x = near(theta + 0.25 * s, turn.x);
            }
            let (a, r) = (rng.range(0., TAU), if i == 6 { 0.08 } else { rng.range(0.05, 0.26) });
            let height = (0.28 + 0.09 * i as f32 + rng.range(0., 0.14)) * calm;
            self.hops.push(Hop { go: go + jitter, land: land + jitter, at: vec3(a.cos() * r, PAN, a.sin() * r), turn, height, on: On::Pan });
        }

        // It has a go at leaving, and another, each higher than the last and each straight back down.
        for (i, (go, land, height)) in TRIES.into_iter().enumerate() {
            turn.z += roll * PI * if self.reduced { 1. } else { 3. };
            turn.x = near(theta + [0.9, -0.5][i] * s, turn.x);
            if i == 1 && !self.reduced { turn.y -= TAU; }
            self.hops.push(Hop { go, land, at: self.place([-0.12, 0.05][i] * s, [0.10, 0.22][i], PAN), turn, height: height * calm, on: On::Pan });
        }

        // Clean over the stones, face to face with him, off the wrong way, and then away into the dark.
        let trail: [(f32, f32, f32, f32, f32); 15] = [
            (ESCAPE, GROUNDED, 0.62 * s, 3.42, 1.55),
            (TURN, SOAK, -0.30 * s, 3.42, 0.50),
            (16.48, WRONG_WAY, -0.70 * s, 3.36, 0.32),
            (17.62, 18.04, 0.25 * s, 3.45, 0.52),
            (18.16, 18.52, 1.15 * s, 3.40, 0.40),
            (18.64, 19.02, 2.00 * s, 3.15, 0.60),
            (19.14, 19.54, 2.75 * s, 2.75, 0.38),
            (19.68, LAST_LOOK, 3.30 * s, 2.30, 0.50),
            (OFF, 21.98, 4.10 * s, 1.95, 0.44),
            (22.08, 22.42, 4.85 * s, 1.60, 0.30),
            (22.50, 22.82, 5.60 * s, 1.30, 0.34),
            (22.92, 23.26, 6.40 * s, 1.00, 0.28),
            (23.34, 23.68, 7.20 * s, 0.70, 0.32),
            (23.76, 24.12, 8.10 * s, 0.40, 0.30),
            (24.22, PLUNGE, 10.2 * s, 0.00, 1.10),
        ];
        let mut from = self.place(0., 0.2, GROUND);
        for (i, (go, land, x, z, height)) in trail.into_iter().enumerate() {
            let at = self.place(x, z, GROUND);
            let way = (at - from).with_y(0.).normalize();
            roll = -roll;
            turn.z = near(roll * quarter, turn.z) + roll * if i == 0 && !self.reduced { TAU } else { 0. };
            let toward = match i {
                // in profile to the viewer, with its nose to him
                0 => heading(self.stage * vec3(-0.90 * s, 0., -0.44)),
                // one look back before it goes
                7 => heading(self.stage * vec3(-s, 0., 0.55)),
                2 => heading(way) + 0.15,
                // mostly sideways on to the way it's going: it isn't good at this
                _ => heading(way) + rng.range(0.2, 1.0) * roll,
            };
            turn.x = near(toward, turn.x);
            if i == 3 && !self.reduced { turn.y += TAU; }
            self.hops.push(Hop { go, land, at, turn, height: height * if i == 0 { 1. } else { calm.max(0.6) }, on: if i == 14 { On::Nothing } else { On::Ground } });
            from = at;
        }
    }

    /// Everything jumps when it lands, and each piece has its own way out of the pan.
    fn serve(&mut self, plates: &[Plate], rng: &mut Rng) {
        let s = self.side;
        let mut count = [0; 2];
        let slaps: Vec<Hop> = self.hops.iter().copied().filter(|h| h.on == On::Pan).collect();
        for &(node, egg, at, rot) in plates {
            let n = count[egg as usize];
            count[egg as usize] += 1;
            let spin = Quat::from_rotation_y(rng.range(0., TAU));
            let ground = |x: f32, z: f32| Spot::Out(self.place(x * s, z, GROUND + if egg { 0.005 } else { 0.03 }), spin);
            let (go, dur, to, height) = match (egg, n) {
                (true, 1) => (slaps[3].land, 1.00, ground(-1.95, 2.85), 1.9),
                (false, 0) => (slaps[4].land, 1.02, ground(-3.25, 0.75), 1.7),
                (false, 1) => (slaps[5].land, 1.10, ground(-0.85, 4.45), 2.1),
                (false, _) => (slaps[6].land, 1.08, ground(1.75, 4.35), 2.0),
                // the egg it will be wearing from now on
                (true, 0) => (PANT, 1.06, Spot::Hat, 1.25),
                (true, _) => (slaps[8].land, 1.00, ground(-3.0, 1.95), 1.9),
            };
            let (mut legs, leave) = (vec![], go);
            let (mut spot, mut facing) = (at, rot);
            for slap in &slaps {
                let land = slap.land + rng.range(0.005, 0.05);
                if land > leave - 0.01 { break; }
                // away from where it came down, but not out of the pan yet
                let push = (spot - slap.at).with_y(0.).normalize_or(Vec3::X) * rng.range(0.05, 0.26);
                let p = (spot + push + vec3(rng.range(-0.15, 0.15), 0., rng.range(-0.15, 0.15))).with_y(0.).clamp_length_max(if egg { 0.56 } else { 0.42 });
                spot = p.with_y(at.y + rng.range(0., 0.03));
                facing = Quat::from_rotation_y(rng.range(-0.9, 0.9)) * facing;
                let height = rng.range(0.12, 0.42) + if slap.land == SPLAT { 0.28 } else { 0. };
                legs.push(Leg { go: land, land: land + 0.40, to: Spot::Pan(spot, facing), height: height * if self.reduced { 0.4 } else { 1. }, turns: if rng.next() < 0.4 { 1. } else { 0. } });
            }
            // leave from wherever the last slap has got it to
            legs.push(Leg { go, land: go + dur, to, height, turns: if egg { 1. } else { 2. } });
            if matches!(to, Spot::Hat) {
                // it can't keep it on for ever
                legs.push(Leg { go: OFF, land: OFF + 0.40, to: ground(3.15, 2.45), height: 0.16, turns: 0. });
            }
            let a = rng.range(0., TAU);
            self.morsels.push(Morsel { node, egg, home: (at, rot), axis: vec3(a.cos(), 0.2, a.sin()).normalize(), legs });
        }
    }

    /// On its way down from the sky.
    pub fn falling(&self) -> bool {
        (FALL..SPLAT).contains(&self.t)
    }

    /// Whether it has come down in the pan yet.
    pub fn landed(&self) -> bool {
        self.t >= SPLAT
    }

    /// Half its thickness as it lies there, puffed up or not.
    fn half(&self) -> f32 {
        self.species().flat() * self.size
    }

    /// The hop it's on, or the one it has just finished.
    fn hop(&self) -> usize {
        self.hops.iter().rposition(|h| self.t >= h.go).unwrap_or(0).max(1)
    }

    /// Time since it last came down, if it is down.
    fn down(&self) -> Option<(Hop, f32)> {
        let h = self.hops[self.hop()];
        (self.t >= h.land).then_some((h, self.t - h.land))
    }

    /// The slaps so far, with the time since each.
    fn slaps(&self) -> impl Iterator<Item = (&Hop, f32)> {
        self.hops.iter().filter(|h| self.t >= h.land && !matches!(h.on, On::Nothing)).map(|h| (h, self.t - h.land))
    }

    fn energy(&self) -> f32 {
        if self.reduced { 0.3 } else { 1. }
    }

    pub fn step(&mut self, dt: f32) -> Vec<Cue> {
        let before = self.t;
        self.t += dt;
        let mut cues = vec![];
        let due = |at: f32| before < at && self.t >= at;
        for (i, h) in self.hops.iter().enumerate().skip(1) {
            if due(h.land) && h.on != On::Nothing {
                let weight = if h.land == SPLAT { 1.3 } else { (0.55 + 0.65 * h.height).min(1.1) };
                let along = (h.at - self.hops[i - 1].at).with_y(0.).normalize_or(self.stage.z_axis);
                // the last few are out in the dark
                let weight = weight * (1. - 0.7 * smooth(5., 8.5, h.at.with_y(0.).length()));
                cues.push(Cue::Slap { at: h.at, along, weight, pan: h.on != On::Ground });
            }
        }
        if due(FALL) { cues.push(Cue::Foley(sound::WHOOSH)); }
        if due(PLUNGE) { cues.push(Cue::Foley(sound::GULP | sound::DROP)); }
        // (the first hot fat of the visit, too small to see: see `cast`)
        if due(0.02) { cues.push(Cue::Splash { at: self.hops[1].at - Vec3::Y * 0.5, n: 1 }); }
        if due(HOT) { cues.push(Cue::Foley(sound::BACON)); }
        if due(BREATH) { cues.push(Cue::Foley(sound::BREATH)); }
        if due(ESCAPE) {
            cues.push(Cue::Foley(sound::LAUNCH | sound::WHOOSH));
            cues.push(Cue::Splash { at: self.pose().w_axis.truncate(), n: 14 });
        }
        if due(SOAK + 0.10) {
            // a tailful of pond, straight at him
            cues.push(Cue::Spray { at: self.hops[self.hop()].at + Vec3::Y * 0.1, to: self.mouth });
        }
        for m in &self.morsels {
            for leg in m.legs.iter().filter(|l| due(l.land)) {
                match leg.to {
                    Spot::Out(at, _) => {
                        cues.push(Cue::Foley(if m.egg { sound::EGG } else { sound::BACON }));
                        cues.push(Cue::Mess { at, n: 16 });
                    }
                    Spot::Hat => {
                        cues.push(Cue::Foley(sound::EGG));
                        cues.push(Cue::Mess { at: self.hat().w_axis.truncate(), n: 10 });
                    }
                    Spot::Pan(..) => {}
                }
            }
            if m.down().is_some_and(due) {
                if let Some(s) = self.lie(m) { cues.push(Cue::Litter { node: m.node, lie: s }); }
            }
        }
        cues
    }

    pub fn over(&self) -> bool {
        self.t >= END
    }

    // ---------------------------------------------------------------- the fish

    /// How much it has swelled up. Most gulp a little air; one of them means it.
    fn puff(&self) -> f32 {
        let fright = hold(self.t, HOT + 0.25, HOT + 0.55, WRONG_WAY, WRONG_WAY + 0.8);
        let pant = 0.5 + 0.5 * (self.t * 6.5).sin();
        self.species().puff * if self.species().puff > 0.3 { fright } else { pant * smooth(SPLAT, SPLAT + 0.3, self.t) }
    }

    /// The bend of the spine toward the sky, for the half whose movement lags by `late` seconds.
    fn bend(&self, late: f32) -> f32 {
        let t = self.t - late;
        let i = self.hops.iter().rposition(|h| t >= h.go).unwrap_or(0).max(1);
        let h = &self.hops[i];
        let e = self.energy();
        if t < FALL { return 0.; }
        if t < h.land {
            // thrown open as it leaves, then thrashing all the way down
            let (u, q) = ((t - h.go) / (h.land - h.go), t - h.go);
            return e * (1.5 * (1. - smooth(0., 0.16, u)) - 1.35 * hold(u, 0., 0.2, 0.3, 0.75) + 0.75 * (q * 27.).sin() * smooth(0.2, 0.5, u));
        }
        let (q, left) = (t - h.land, self.hops.get(i + 1).map_or(9., |n| n.go - t));
        let slap = 0.85 * (-6. * q).exp() * (q * 23.).cos();
        let coil = 1.5 * smooth(0.15, 0., left);
        // lying there, the tail still has opinions
        // one huge breath before the last go, and a head lifted to look at him
        let brace = 0.5 * hold(t, BREATH, BREATH + 0.5, ESCAPE - 0.1, ESCAPE);
        let twitch = (1. - 2. * brace) * 0.42 * (t * 11.).sin() * ((t * 1.9).sin() * 1.6 - 0.5).clamp(0., 1.) * smooth(0.3, 0.6, q);
        e * (slap + coil + twitch + brace)
    }

    /// Turn and stretch at this moment, then where its middle is, in world space.
    fn pose(&self) -> Mat4 {
        let (i, t, e) = (self.hop(), self.t, self.energy());
        let (a, h) = (&self.hops[i - 1], &self.hops[i]);
        let u = ((t - h.go) / (h.land - h.go)).clamp(0., 1.);
        let turn = a.turn.lerp(h.turn, u);
        let thick = self.half() * (1. + self.puff());
        let rest = |h: &Hop| h.at + Vec3::Y * if h.on == On::Nothing { 0. } else { thick };
        let mut at = rest(a).lerp(rest(h), u) + Vec3::Y * (4. * h.height * u * (1. - u));

        // it lands flat, spreads, and springs back
        let mut squash = 0.;
        if let Some((h, q)) = self.down().filter(|(h, _)| h.on != On::Nothing) {
            squash = e * (-9. * q).exp() * (q * 21.).cos() * if h.land == SPLAT { 0.42 } else { 0.30 };
            at.y -= thick * squash;
        }
        // Don't let a tail that whips down go through the pan.
        let b = self.bend(0.).min(0.);
        if b < -0.05 && t >= h.land { at.y += (1. - (b * 0.5).cos()) / -b; }
        let tremble = hold(t, HOT, HOT + 0.1, 3.95, 4.) * e;
        at += Vec3::X * 0.014 * tremble * (t * 61.).sin();

        let rot = Mat4::from_rotation_y(turn.x) * Mat4::from_rotation_z(turn.y) * Mat4::from_rotation_x(turn.z);
        let stretch = vec3(1. + 0.45 * squash, 1. - squash, 1. + 0.45 * squash) * self.size;
        let world = Mat4::from_translation(at) * Mat4::from_scale(stretch) * rot;
        // it rides on the pan for as long as it's in it
        let riding = smooth(SPLAT - 0.05, SPLAT, t) * (1. - smooth(ESCAPE, ESCAPE + 0.25, t));
        if riding <= 0. { return world; }
        let moved = self.pan * world;
        Mat4::from_cols(
            world.x_axis.lerp(moved.x_axis, riding),
            world.y_axis.lerp(moved.y_axis, riding),
            world.z_axis.lerp(moved.z_axis, riding),
            world.w_axis.lerp(moved.w_axis, riding),
        )
    }

    /// The curve of the front half and the back half, toward its own left.
    fn curves(&self, pose: &Mat4) -> Vec2 {
        let up = pose.z_axis.truncate().normalize().y;
        let t = self.t;
        let mut c = Vec2::new(self.bend(0.), 1.2 * self.bend(0.055)) * up;
        // it lifts its head to get a better look at him, and shakes all over when it has
        let look = self.energy() * hold(t, GROUNDED + 0.35, GROUNDED + 0.7, TURN - 0.15, TURN);
        c.x += look * up * (0.75 + 0.10 * (t * 3.1).sin());
        c + Vec2::new(0.16, -0.30) * look * smooth(SCREAM, SCREAM + 0.1, t) * (t * 31.).sin()
    }

    /// A point on the bent fish, and which way is forward there. Matches bend 14 in the shared vertex shader.
    fn bent(&self, curves: Vec2, p: Vec3) -> (Vec3, Vec3) {
        let k = if p.x > 0. { curves.x } else { curves.y };
        let (s, c) = (k * p.x).sin_cos();
        let spine = if k.abs() < 1e-3 { vec3(p.x, 0., 0.) } else { vec3(s, 0., 1. - c) / k };
        let swell = 1. + self.puff() * (-7. * p.x * p.x).exp();
        (spine + vec3(-s * p.z * swell, p.y * swell, c * p.z * swell), vec3(c, 0., s))
    }

    /// A seat on its uppermost side: y away from the skin, x toward its nose.
    fn seat(&self, t: f32, lean: f32) -> Mat4 {
        let (pose, species) = (self.pose(), self.species());
        let curves = self.curves(&pose);
        let up = pose.z_axis.truncate().normalize().y;
        let out = vec3(0., (1. - lean * up.abs()).max(0.15), lean * up * 1.5).normalize();
        let g = species.girth(t);
        let on = vec3(species.x(t), out.y * g.x, out.z * g.z) * 0.98;
        let (at, fore) = self.bent(curves, on);
        let side = vec3(-fore.z, 0., fore.x);
        let n = (Vec3::Y * out.y + side * out.z).normalize();
        let x = (fore - n * fore.dot(n)).normalize();
        pose * Mat4::from_cols(x.extend(0.), n.extend(0.), x.cross(n).extend(0.), at.extend(1.))
    }

    fn hat(&self) -> Mat4 {
        self.seat(0.43, 0.80) * Mat4::from_rotation_z(0.10)
    }

    /// Where its face is, which is what he watches.
    pub fn at(&self) -> Vec3 {
        let pose = self.pose();
        pose.transform_point3(self.bent(self.curves(&pose), self.species().eye().with_z(0.)).0)
    }

    pub fn dusk(&self) -> f32 {
        smooth(5.6, 7.9, self.pose().w_axis.truncate().with_y(0.).length())
    }

    /// The gasping O of its mouth, as a share of full size.
    fn gape(&self) -> f32 {
        let t = self.t;
        let pant = |hz: f32, mid: f32, by: f32| mid + by * (t * hz).sin();
        let calm = if t < SPLAT { 0.7 }
            else if t < HOT { pant(4.6, 0.75, 0.45) }
            else if t < 4.0 { 1.75 }
            else if t < PANT { pant(21., 1.15, 0.40) }
            else if t < TRIES[0].0 { pant(10., 0.9, 0.45) }
            else if t < BREATH { pant(17., 1.0, 0.35) }
            else if t < ESCAPE { 0.7 + 1.1 * smooth(BREATH, BREATH + 0.5, t) - 1.5 * smooth(BREATH + 0.6, BREATH + 0.68, t) }
            else if t < GROUNDED + 0.3 { 1.5 }
            else if t < SCREAM { pant(3.4, 0.62, 0.20) }
            else if t < SOAK { 1.9 }
            else if t < LAST_LOOK { pant(15., 1.05, 0.35) }
            else { pant(8., 0.95, 0.45) };
        calm.max(0.25)
    }

    /// How its eyes are: open, dizzy, and how small its pupils have gone.
    fn stare(&self) -> Vec3 {
        let t = self.t;
        let daze = hold(t, SPLAT, SPLAT + 0.02, HOT - 0.12, HOT);
        let blink: f32 = [8.55, 13.62, 13.94, 14.40, 17.20, 17.42, 20.70, 21.25].into_iter().map(|a| hold(t, a, a + 0.06, a + 0.11, a + 0.19)).sum();
        let fright = hold(t, HOT - 0.05, HOT + 0.05, 7.9, 8.3) + hold(t, SCREAM, SCREAM + 0.06, 16.8, 17.1) + hold(t, 21.5, 21.6, 28., 29.);
        vec3(1. - blink, daze, 1. - 0.45 * fright)
    }

    /// Where the left and right pupils sit, -1 to 1 each way.
    fn gaze(&self) -> Vec4 {
        let (pose, t) = (self.pose(), self.t);
        let you = self.place(0., 9., 5.);
        // at the hot iron, at the viewer for help, at him, and at where it thinks the pond is
        let want = if t < 3.72 { self.hops[1].at - Vec3::Y }
            else if t < 4.0 { you }
            else if (PANT..TRIES[0].0).contains(&t) || (GROUNDED..TURN).contains(&t) { self.mouth + Vec3::Y * 0.25 }
            else if (WRONG_WAY..17.62).contains(&t) { you }
            else if (LAST_LOOK..OFF).contains(&t) { self.mouth + Vec3::Y * 0.25 }
            else { self.place(9. * self.side, 1., 0.) };
        let eye = self.species().eye();
        let d = pose.inverse().transform_point3(want) - eye.with_z(0.);
        let d = (d * vec3(1., 1., 0.)).normalize_or_zero() * 0.5;
        // it was never quite looking the same way with both
        let wild = 0.34 * hold(t, 4., 4.1, 7.7, 8.1) * self.energy();
        let (s, c) = (t * 17.).sin_cos();
        Vec4::new(d.x + wild * s, d.y + wild * c, d.x - wild * c, d.y + wild * s)
    }

    // ---------------------------------------------------------------- breakfast

    fn spot(&self, spot: &Spot) -> (Vec3, Quat, Vec3) {
        let seated = |seat: Mat4, size: f32, lift: f32| {
            let (_, r, p) = Mat4::from_cols(seat.x_axis.normalize(), seat.y_axis.normalize(), seat.z_axis.normalize(), seat.w_axis).to_scale_rotation_translation();
            (p + r * Vec3::Y * lift, r, Vec3::splat(size))
        };
        match *spot {
            Spot::Pan(at, rot) => {
                let (_, r, _) = self.pan.to_scale_rotation_translation();
                (self.pan.transform_point3(at), r * rot, Vec3::ONE)
            }
            Spot::Out(at, rot) => (at, rot, Vec3::ONE),
            Spot::Hat => seated(self.hat(), 0.52, -0.02),
        }
    }

    /// Where a piece of breakfast is now, or nothing once it has been left for the ants.
    pub fn slice(&self, node: usize) -> Option<Slice> {
        let m = self.morsels.iter().find(|m| m.node == node)?;
        if m.down().is_some_and(|at| self.t >= at) { None } else { self.lie(m) }
    }

    fn lie(&self, m: &Morsel) -> Option<Slice> {
        let i = m.legs.iter().rposition(|l| self.t >= l.go);
        let home = Spot::Pan(m.home.0, m.home.1);
        let Some(i) = i else {
            let (at, rot, size) = self.spot(&home);
            return Some(Slice { at, rot, size, sag: Vec2::ZERO });
        };
        let leg = &m.legs[i];
        let from = self.spot(if i > 0 { &m.legs[i - 1].to } else { &home });
        let to = self.spot(&leg.to);
        let u = ((self.t - leg.go) / (leg.land - leg.go)).clamp(0., 1.);
        let spin = Quat::from_axis_angle(m.axis, TAU * leg.turns * smooth(0., 1., u) * if self.reduced { 0. } else { 1. });
        // it keeps its size until the last moment
        let size = from.2.lerp(to.2, u * u * u);
        let splat = if m.egg { 0.45 * (-9. * (self.t - leg.land).max(0.)).exp() * smooth(0.9, 1., u) } else { 0. };
        Some(Slice {
            at: from.0.lerp(to.0, u) + Vec3::Y * (4. * leg.height * u * (1. - u)),
            rot: from.1.slerp(to.1, smooth(0., 1., u)) * spin,
            size: size * vec3(1. + 0.3 * splat, 1. - splat, 1. + 0.3 * splat),
            sag: Vec2::ZERO,
        })
    }

    // ---------------------------------------------------------------- what it does to everything else

    /// How hard something wet is frying.
    pub fn sizzle(&self) -> f32 {
        let down = self.down().is_some_and(|(h, _)| h.on == On::Pan);
        hold(self.t, SPLAT, SPLAT + 0.08, ESCAPE, ESCAPE + 0.5) * if down { 1. } else { 0.45 }
    }

    /// Fat going over the side into the fire.
    pub fn flare(&self) -> f32 {
        let fat: f32 = self.slaps().filter(|(h, _)| h.on == On::Pan).map(|(h, q)| (0.35 + 0.45 * h.height) * (-3.4 * q).exp()).sum();
        let fright = 0.8 * hold(self.t, SCREAM + 0.05, SCREAM + 0.3, TURN, TURN + 0.5);
        (fat.min(0.8) + fright).min(1.) * if self.reduced { 0.4 } else { 1. }
    }

    /// How low the soaking has beaten the fire.
    pub fn sputter(&self) -> f32 {
        hold(self.t, SOAK + 0.28, SOAK + 0.38, SOAK + 0.6, SOAK + 1.5) * self.energy()
    }

    /// Which way the skillet tips, and by how much.
    pub fn rock(&self) -> Vec3 {
        let mut tip = Vec3::ZERO;
        for (h, q) in self.slaps().filter(|(h, q)| h.on == On::Pan && *q < 1.4) {
            tip += (h.at.with_y(0.) * 3. + self.stage.x_axis * 0.4) * (0.13 * (-4.6 * q).exp() * (q * 19.).cos());
        }
        tip * self.energy()
    }

    /// He ducks, shrinks back from it, and cranes after it as it goes.
    pub fn lean(&self) -> Vec3 {
        let t = self.t;
        let duck = self.slaps().map(|(h, q)| if h.on == On::Pan { 0.10 * (-4. * q).exp() } else { 0. }).fold(0., f32::max);
        let shy = hold(t, GROUNDED - 0.1, GROUNDED + 0.3, TURN, TURN + 0.5);
        let crane = hold(t, 17.2, 19.6, 24.9, 26.);
        let wet = self.sputter();
        let peer = hold(t, ANTS - 0.2, ANTS + 0.7, YOU - 0.2, YOU + 0.5);
        -Vec3::Y * (duck + 0.10 * wet) - self.stage.z_axis * (0.13 * shy) - self.stage.z_axis * (0.12 * wet)
            + (self.stage.x_axis * self.side * 0.16 + Vec3::Y * 0.05) * (crane - 0.9 * peer)
    }

    /// Fish frying, then fish smoking quietly to itself.
    pub fn smoke(&self) -> Option<(Vec3, f32)> {
        let amount = hold(self.t, SPLAT + 0.1, SPLAT + 0.9, 21.5, 24.);
        (amount > 0.).then(|| (self.pose().w_axis.truncate() + Vec3::Y * 0.10, 0.34 * amount))
    }

    /// How browned it is.
    fn seared(&self) -> f32 {
        smooth(SPLAT + 0.6, TRIES[1].0, self.t)
    }

    // ---------------------------------------------------------------- the spirit

    pub fn mind(&self) -> (Mood, Look) {
        let t = self.t;
        let slapped = self.slaps().last().is_some_and(|(h, q)| h.on == On::Pan && q < 0.24);
        let mood = match t {
            t if t < FALL + 0.1 => Mood::Alert,
            t if t < SPLAT + 0.75 => Mood::Surprised,
            t if t < HOT => Mood::Agog,
            t if t < 4.1 => Mood::Surprised,
            t if t < BREATH => if slapped { Mood::Surprised } else { Mood::Agog },
            t if t < ESCAPE => Mood::Agog,
            t if t < GROUNDED + 0.3 => Mood::Surprised,
            t if t < SCREAM => Mood::Agog,
            t if t < SOAK + 0.26 => Mood::Surprised,
            t if t < SOAK + 0.95 => Mood::Ouch,
            t if t < 17.9 => Mood::Agog,
            t if t < 18.8 => Mood::Surprised,
            t if t < PLUNGE + 0.1 => Mood::Agog,
            t if t < PLUNGE + 0.75 => Mood::Surprised,
            t if t < ANTS => Mood::Agog,
            t if t < YOU => return (Mood::Wonder, Look::At(self.place(-1.95 * self.side, 2.85, GROUND))),
            _ => return (Mood::Agog, Look::You),
        };
        (mood, Look::At(if t < FALL { self.place(0., 1.2, 4.5) } else { self.at() }))
    }

    /// A stare that never lets go.
    pub fn expression(&self, e: &mut Expr) {
        // eye to eye, his mouth goes the same shape as the fish's
        let same = hold(self.t, GROUNDED + 0.4, GROUNDED + 0.7, SCREAM, SCREAM + 0.1);
        e.gape += (0.55 * self.gape() - e.gape) * same;
        let shy = smooth(YOU, YOU + 0.3, self.t);
        e.gape *= 1. - 0.55 * shy;
    }

    /// He blinks when it does, one beat late.
    pub fn lid(&self) -> f32 {
        let blinks: f32 = [2.95, 8.8, 13.78, 14.16, 17.6, 20.98, 23.2, 26.5, 29.2, 29.5].into_iter().map(|a| hold(self.t, a, a + 0.07, a + 0.1, a + 0.19)).sum();
        1. - blinks
    }

    pub fn turn(&self) -> f32 {
        keys(&[(0., 0.), (SPLAT, 0.5), (ESCAPE, 0.5), (GROUNDED + 0.3, 0.9), (17.6, 0.9), (19.6, 1.5), (ANTS - 0.5, 1.3), (ANTS + 0.3, 1.2), (YOU - 0.3, 1.2), (29.9, 0.)], self.t)
    }

    // ---------------------------------------------------------------- the camera

    pub fn wide(&self) -> f32 {
        if self.reduced { 1. } else { hold(self.t, 0.1, 1.5, 28.2, 29.95) }
    }

    pub fn framing(&self, aspect: f32, target: Vec3, radius: f32, view: Vec2) -> (Vec3, f32) {
        let k = self.wide();
        if k == 0. { return (target, radius); }
        let on = |a, b, c, d| if self.reduced { 1. } else { hold(self.t, a, b, c, d) };
        let (high, front, away) = (on(0.1, 0.9, 2.3, 3.0) + on(3.4, 4.3, 11.9, 12.9), on(11.7, 12.9, 20.5, 22.4), on(17.6, 19.8, 23.8, 26.));
        let crumbs = if self.reduced { 0. } else { smooth(23.5, 26.0, self.t) };
        let s = self.side;
        let at = |x: f32, y: f32, z: f32| self.stage * vec3(x, y, z);
        let center = at(0., 0.78 + 0.18 * high - 0.40 * front, 0.80 * front) + at(s * 1.25, -0.2, 0.3) * away + at(-s * 1.45, -0.50, 1.30) * crumbs;
        // while the ants have the stage, all that matters on the other side is his face
        let trim = 0.35 * away + 0.45 * crumbs;
        let points = [
            at(-1.5 + trim * if s > 0. { 2. * (1. - crumbs) } else { 0. }, 0.9, 0.), at(1.5 - trim * if s < 0. { 2. * (1. - crumbs) } else { 0. }, 0.9, 0.), at(0., 2.05 + 0.62 * high - 0.55 * front - 0.45 * crumbs, 0.), at(0., -0.45, 1.55),
            at(-1.6 * front * (1. - 0.3 * away), -0.6 * front, 3.75 * front), at(1.6 * front * (1. - 0.3 * away), -0.6 * front, 3.75 * front),
            at(s * (1.5 + 2.3 * away), 0.9 - 1.3 * away, 2.9 * away), at(s * (1.5 + 2.3 * away), 0.9, 1.2 * away),
            at(-s * (1.5 + 2.1 * crumbs), 0.9 - 1.5 * crumbs, 1.8 * crumbs), at(-1.9 * s * crumbs, -0.6 * crumbs, 3.35 * crumbs),
        ];
        let fit = crate::frame_radius(view, aspect, center, points);
        // once it's on the ground, no creeping in and out between one thing and the next
        let stay = on(11.7, 12.9, 28.2, 29.95);
        let distance = (radius - 2.3).max(6.9 + 3.6 * stay).max(fit);
        (target.lerp(center, k), radius + (distance - radius) * k)
    }

    /// The line it throws its shadow from, and how far off the ground it is.
    pub fn shadow(&self) -> (Vec4, f32) {
        let pose = self.pose();
        let (at, x) = (pose.w_axis.truncate(), pose.x_axis.truncate() * 0.42);
        (Vec4::new(at.x - x.x, at.z - x.z, at.x + x.x, at.z + x.z), ((at.y - GROUND - 0.15) / 1.2).clamp(0., 1.))
    }

    /// What he turns to: the fish, then what it has left behind.
    pub fn draw(&self) -> Vec3 {
        let what = self.place(-1.95 * self.side, 2.85, GROUND);
        self.at().clamp_length_max(4.).lerp(what, smooth(ANTS - 0.5, ANTS + 0.3, self.t))
    }

    pub fn mid(&self) -> Vec3 {
        self.pose().w_axis.truncate()
    }
}

/// The fish themselves. Each kind is built the first time it comes.
pub struct Shoal {
    made: [Option<Vec<Piece>>; SPECIES.len()],
    paint: Option<gfx::Prog>,
    next: Rotation<usize>,
}

impl Shoal {
    pub fn new() -> Self {
        Self { made: [const { None }; SPECIES.len()], paint: None, next: Rotation::new() }
    }

    /// One of each before any comes twice.
    pub fn draw(&mut self, rng: &mut Rng) -> usize {
        self.next.draw(rng, &std::array::from_fn::<usize, { SPECIES.len() }, _>(|i| i), &[])
    }

    pub fn land(&mut self, gl: &GL, kind: usize) -> Result<(), String> {
        if self.paint.is_none() {
            self.paint = Some(gfx::program(gl, "fish", &shaders::cel_vs(), &shaders::fish_fs())?);
        }
        if self.made[kind].is_none() {
            self.made[kind] = Some(SPECIES[kind].build().iter().enumerate().filter(|(_, s)| !s.idx.is_empty())
                .map(|(i, s)| Piece { mesh: gfx::mesh(gl, &[(0, 3, &s.pos), (1, 3, &s.nrm), (2, 2, &s.uv)], Some(&s.idx)), part: i as f32 })
                .collect());
        }
        Ok(())
    }

    pub fn cast<'a>(&'a self, v: &Flop, out: &mut Vec<(&'a Piece, Pose)>) {
        let Some(parts) = &self.made[v.kind] else { return };
        // A speck of it is drawn as the visit begins, so a browser that is slow to
        // prepare a new shader does it then and not in the middle of the leap.
        let warming = v.t < 0.1;
        if !warming && (v.dusk() >= 1. || v.t < FALL) { return; }
        let (model, species) = (v.pose() * Mat4::from_scale(Vec3::splat(if warming { 1e-3 } else { 1. })), v.species());
        let curves = v.curves(&model);
        let flap = 0.42 + v.energy() * if v.down().is_some() { 0.34 * (v.t * 9.).sin() } else { 0.62 * (v.t * 34.).sin() };
        for p in parts {
            let (wob, flop) = match p.part as usize {
                body::PADDLES => (Vec2::new(flap, 0.), species.paddle()),
                body::LIPS => (Vec2::new(0., v.gape()), species.mouth()),
                _ => (Vec2::ZERO, Vec3::ZERO),
            };
            out.push((p, Pose { model, deform: Vec4::new(14., curves.x, curves.y, v.puff()), wob, flop, limb: Mat3::IDENTITY }));
        }
    }

    pub fn paint<'a>(&'a self, gl: &'a GL, v: &Flop) -> Option<gfx::U<'a>> {
        let u = self.paint.as_ref()?.bind(gl);
        let species = v.species();
        let [back, side, belly, mark, fin] = species.coats[v.coat].map(srgb);
        u.i("uKind", v.kind as i32).f("uSeed", v.seed).f("uDusk", v.dusk()).f("uSear", v.seared())
            .v3("uBack", back).v3("uSide", side).v3("uBelly", belly).v3("uMark", mark).v3("uFin", fin)
            .v3("uStare", v.stare()).v4("uGaze", v.gaze()).f("uLen", species.len).i("uPaint", 5);
        Some(u)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{camera_fov, DEFAULT_PHI, DEFAULT_RADIUS, DEFAULT_TARGET, NEAR_FAR};

    const PLATES: [Plate; 6] = [
        (1, false, Vec3::new(-0.33, 0.96, 0.02), Quat::IDENTITY),
        (2, false, Vec3::new(-0.26, 0.99, -0.26), Quat::IDENTITY),
        (3, false, Vec3::new(-0.15, 1.0, -0.54), Quat::IDENTITY),
        (4, true, Vec3::new(0.12, 0.95, 0.42), Quat::IDENTITY),
        (5, true, Vec3::new(0.52, 0.95, 0.05), Quat::IDENTITY),
        (6, true, Vec3::new(0.40, 0.95, -0.37), Quat::IDENTITY),
    ];

    fn visits() -> impl Iterator<Item = Flop> {
        (0..56).map(|i| {
            let mut rng = Rng(i * 7919 + 1);
            Flop::new(i as usize % SPECIES.len(), i as f32 * 0.37, i % 8 == 7, &mut rng, &PLATES)
        })
    }

    #[test]
    fn hops_follow_on_and_the_fish_never_jumps_a_frame() {
        for mut v in visits() {
            assert!(v.hops.windows(2).all(|h| h[0].land <= h[1].go && h[1].go < h[1].land));
            v.t = FALL;
            let mut last = v.pose();
            while !v.over() {
                v.step(0.01);
                let pose = v.pose();
                assert!(pose.is_finite());
                let moved = pose.w_axis.distance(last.w_axis);
                // the squash on landing is meant to be sudden
                assert!(moved < if v.slaps().last().is_some_and(|(_, q)| q < 0.011) { 0.25 } else { 0.16 }, "{}: {moved} at {}", v.species().name, v.t);
                last = pose;
            }
        }
    }

    #[test]
    fn it_stays_in_the_pan_then_over_the_ground_and_is_gone_by_the_end() {
        for mut v in visits() {
            while !v.over() {
                let (at, low) = (v.mid(), if v.t < ESCAPE && v.t > SPLAT { PAN } else { GROUND - 0.21 });
                assert!(at.y > low, "{} at {}: {at}", v.species().name, v.t);
                if (SPLAT..ESCAPE).contains(&v.t) { assert!(at.with_y(0.).length() < 0.45); }
                // clear of the stones all the way round
                if (GROUNDED..24.).contains(&v.t) { assert!(at.with_y(0.).length() > 3., "{} {at}", v.t); }
                v.step(0.02);
            }
            assert_eq!(v.dusk(), 1.);
            assert!((END..END + 0.03).contains(&v.t));
        }
    }

    #[test]
    fn every_piece_of_breakfast_is_left_on_the_ground_clear_of_the_stones_and_the_fish() {
        for mut v in visits() {
            let (mut slaps, mut left) = (0, vec![]);
            while !v.over() {
                for cue in v.step(0.02) {
                    match cue {
                        Cue::Slap { .. } => slaps += 1,
                        Cue::Litter { node, lie } => left.push((node, lie.at, v.t)),
                        _ => {}
                    }
                }
                for p in &PLATES {
                    let s = v.slice(p.0);
                    assert_eq!(s.is_none(), left.iter().any(|l| l.0 == p.0), "{} at {}", p.0, v.t);
                    if let Some(s) = s { assert!(s.at.is_finite() && s.rot.is_finite() && s.at.y > GROUND - 0.3, "{} at {}", s.at, v.t); }
                }
            }
            assert_eq!((slaps, left.len()), (24, PLATES.len()));
            for (i, &(_, at, _)) in left.iter().enumerate() {
                assert!(at.y < GROUND + 0.05 && (3.2..4.9).contains(&at.with_y(0.).length()), "{at}");
                assert!(left[i + 1..].iter().all(|o| o.1.distance(at) > 0.85));
            }
        }
    }

    #[test]
    fn he_watches_it_from_the_first_splash_to_the_last() {
        for mut v in visits() {
            while v.t < YOU {
                let (mood, look) = v.mind();
                assert!(matches!(mood, Mood::Alert | Mood::Surprised | Mood::Agog | Mood::Ouch | Mood::Wonder));
                assert!(matches!(look, Look::At(_)));
                v.step(0.05);
            }
        }
    }

    #[test]
    fn in_frame_until_it_leaves_on_desktop_and_phone() {
        for mut v in visits().step_by(3) {
            let theta = v.stage.x_axis.z.atan2(v.stage.x_axis.x) * -1.;
            for i in 0..210 {
                v.t = 1.7 + i as f32 * 0.1;
                if v.t > 21.6 { break; }
                for aspect in [0.46, 1., 1.78] {
                    let (target, r) = v.framing(aspect, DEFAULT_TARGET, DEFAULT_RADIUS, Vec2::new(theta, DEFAULT_PHI));
                    let eye = target + v.stage * vec3(0., DEFAULT_PHI.cos(), DEFAULT_PHI.sin()) * r;
                    let vp = Mat4::perspective_rh_gl(camera_fov(aspect), aspect, NEAR_FAR.x, NEAR_FAR.y) * Mat4::look_at_rh(eye, target, Vec3::Y);
                    for p in [v.mid(), v.at(), Vec3::Y * 0.2] {
                        let ndc = vp.project_point3(p);
                        assert!(ndc.truncate().abs().max_element() < 0.99, "{} at {} aspect {aspect}: {ndc}", v.species().name, v.t);
                    }
                }
            }
        }
    }

    #[test]
    fn every_kind_comes_before_any_comes_back() {
        let (mut shoal, mut rng) = (Shoal::new(), Rng(77));
        let mut last = usize::MAX;
        for _ in 0..6 {
            let mut seen = [false; SPECIES.len()];
            for _ in 0..SPECIES.len() {
                let k = shoal.draw(&mut rng);
                assert!(!seen[k] && k != last);
                (seen[k], last) = (true, k);
            }
        }
    }
}
