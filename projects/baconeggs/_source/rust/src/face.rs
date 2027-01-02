//! What the spirit's painted face can do. Each expression is a set of numbers the shader draws from, so one can
//! melt into the next; the comic-strip eyes (`arc`, `spiral`, `shock`, `squeeze`) switch over between drawings.

use glam::{Vec2, Vec4};

use crate::Rng;

macro_rules! expr {
    ($($name:ident: $ty:ty = $start:expr),* $(,)?) => {
        #[derive(Clone, Copy)]
        pub struct Expr { $(pub $name: $ty),* }
        impl Expr {
            pub const REST: Expr = Expr { $($name: $start),* };
            pub fn lerp(&self, to: &Expr, k: f32) -> Expr {
                Expr { $($name: self.$name + (to.$name - self.$name) * k),* }
            }
        }
    };
}

// Pairs are (left eye, right eye) as seen on screen.
expr! {
    open: Vec2 = Vec2::ONE,                   // upper lids: 0 shut, 1 open, a little more for wide
    low: Vec2 = Vec2::ZERO,                  // lower lids pushed up by the cheeks
    slant: Vec2 = Vec2::ZERO,           // + inner corners cut down (cross), - outer corners droop (worried)
    size: Vec2 = Vec2::ONE,
    gaze: Vec2 = Vec2::ZERO,
    iris: f32 = 1.10,
    pupil: f32 = 1.0,
    shine: f32 = 0.0,                   // bigger, trembling highlights
    arc: f32 = 0.0,                     // ^ ^
    spiral: f32 = 0.0,                  // @ @
    shock: f32 = 0.0,                   // blank discs
    squeeze: f32 = 0.0,                 // > <
    brow: Vec4 = Vec4::new(-0.20, 0.0, -0.20, 0.0), // left angle, raise; right angle, raise
    tilt: f32 = 0.0,
    wide: f32 = 0.70,
    smile: f32 = 0.6,                   // + corners up, - corners down
    gape: f32 = 0.0,
    round: f32 = 0.0,                   // 0 a grin that hangs from the lip, 1 an "o"
    skew: f32 = 0.0,
    wave: f32 = 0.22,
    teeth: f32 = 0.0,
    fang: f32 = 0.0,
    blush: f32 = 0.0,
    sweat: f32 = 0.0,
    vein: f32 = 0.0,
    drool: f32 = 0.0,
    bubble: f32 = 0.0,                  // the sleeper's nose balloon
    puff: Vec2 = Vec2::ZERO,            // cheeks full of air, or bacon
    heat: f32 = 0.0,                    // the fire surges, taller and a brighter gold
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mood {
    Content,
    Confused,
    Dizzy,
    Surprised,
    Happy,
    Sleepy,
    Gobble,
    Chew,
    Smug,
    Hungry,
    Effort,
    Ouch,
    Alert,
    Cross,
    Deadpan,
    Wonder,
    Blow,
    Sheepish,
    Careful,
    Tender,
    Chilly,
    Grateful,
    Nestled,
    Agog,
}

impl Mood {
    pub const ALL: [Mood; 24] = [
        Mood::Content, Mood::Confused, Mood::Dizzy, Mood::Surprised, Mood::Happy, Mood::Sleepy,
        Mood::Gobble, Mood::Chew, Mood::Smug, Mood::Hungry, Mood::Effort, Mood::Ouch,
        Mood::Alert, Mood::Cross, Mood::Deadpan,
        Mood::Wonder, Mood::Blow, Mood::Sheepish, Mood::Careful, Mood::Tender, Mood::Chilly, Mood::Grateful, Mood::Nestled, Mood::Agog,
    ];
}

impl Expr {
    /// `s` is the side (-1 or 1) a lopsided expression leans to.
    pub fn of(mood: Mood, s: f32, rng: &mut Rng) -> Expr {
        let r = Expr::REST;
        let pair = |lead: f32, other: f32| if s > 0.0 { Vec2::new(lead, other) } else { Vec2::new(other, lead) };
        let brows = |lead: Vec2, other: Vec2| {
            let (a, b) = if s > 0.0 { (lead, other) } else { (other, lead) };
            Vec4::new(a.x, a.y, b.x, b.y)
        };
        match mood {
            Mood::Content => r,
            Mood::Happy => Expr { arc: 1.0, brow: Vec4::new(-0.10, 0.030, -0.10, 0.030), wide: 1.25, smile: 1.0, gape: 0.95, teeth: 1.0, wave: 0.0, blush: 1.0, ..r },
            Mood::Smug => Expr {
                open: pair(0.50, 0.62),
                low: Vec2::splat(0.12),
                slant: Vec2::splat(0.35),
                gaze: Vec2::new(0.030 * s, 0.004),
                brow: brows(Vec2::new(0.30, -0.012), Vec2::new(-0.12, 0.042)),
                tilt: 0.07 * s,
                wide: 1.05,
                smile: 1.0,
                skew: 1.1 * s,
                blush: 0.5,
                ..r
            },
            Mood::Sleepy => Expr {
                open: Vec2::splat(0.03),
                low: Vec2::splat(0.10),
                slant: Vec2::splat(-0.3),
                brow: Vec4::new(-0.16, 0.012, -0.16, 0.012),
                tilt: 0.10 * s,
                wide: 0.42,
                smile: 0.1,
                gape: 0.36,
                round: 1.0,
                drool: 0.7,
                teeth: 0.0,
                fang: 0.0,
                bubble: 1.0,
                blush: 0.6,
                wave: 0.0,
                ..r
            },
            Mood::Confused => Expr {
                open: pair(0.62, 1.10),
                slant: pair(0.25, -0.15),
                size: pair(0.95, 1.06),
                gaze: Vec2::new(0.034 * s, 0.024),
                iris: 0.88,
                brow: brows(Vec2::new(0.34, -0.010), Vec2::new(-0.26, 0.060)),
                tilt: rng.range(0.11, 0.17) * s,
                wide: 0.66,
                smile: -0.25,
                wave: rng.range(0.7, 1.0),
                sweat: 1.0,
                fang: 0.0,
                ..r
            },
            Mood::Dizzy => Expr {
                spiral: 1.0,
                size: Vec2::splat(1.06),
                brow: Vec4::new(-0.34, 0.040, -0.34, 0.040),
                wide: 0.80,
                smile: -0.2,
                gape: 0.85,
                wave: 0.9,
                teeth: 0.0,
                fang: 0.0,
                sweat: 1.0,
                ..r
            },
            Mood::Surprised => Expr {
                shock: 1.0,
                size: Vec2::splat(1.10),
                gaze: Vec2::new(0.0, 0.050),
                brow: Vec4::new(-0.18, 0.050, -0.18, 0.050),
                wide: 0.52,
                gape: 1.25,
                round: 1.0,
                fang: 0.0,
                blush: 0.0,
                wave: 0.0,
                ..r
            },
            Mood::Gobble => Expr {
                open: Vec2::splat(1.12),
                size: Vec2::splat(1.06),
                gaze: Vec2::new(0.0, 0.03),
                iris: 1.18,
                shine: 1.0,
                brow: Vec4::new(-0.22, 0.040, -0.22, 0.040),
                wide: 1.45,
                smile: 0.55,
                gape: 1.75,
                teeth: 1.0,
                drool: 1.0,
                blush: 1.0,
                wave: 0.0,
                ..r
            },
            Mood::Chew => Expr { arc: 1.0, brow: Vec4::new(-0.12, 0.020, -0.12, 0.020), wide: 0.72, smile: 0.6, fang: 0.0, blush: 1.0, wave: 0.0, ..r },
            Mood::Hungry => Expr {
                open: Vec2::splat(1.08),
                gaze: Vec2::new(0.026 * s, 0.050),
                iris: 1.18,
                pupil: 1.12,
                shine: 1.0,
                brow: Vec4::new(-0.28, 0.034, -0.28, 0.034),
                tilt: -0.05 * s,
                wide: 0.85,
                smile: 0.85,
                gape: 0.42,
                drool: 1.0,
                blush: 1.0,
                wave: 0.0,
                ..r
            },
            Mood::Effort => Expr {
                open: Vec2::splat(0.62),
                low: Vec2::splat(0.14),
                slant: Vec2::splat(0.95),
                gaze: Vec2::new(0.0, 0.030),
                iris: 0.90,
                brow: Vec4::new(0.52, -0.030, 0.52, -0.030),
                wide: 0.34,
                smile: -0.2,
                gape: 0.30,
                round: 1.0,
                fang: 0.0,
                vein: 1.0,
                blush: 0.9,
                puff: Vec2::ONE,
                heat: 1.0,
                wave: 0.0,
                ..r
            },
            // for things that happen round the fire: something's out there, somebody's to blame, and a look at you
            Mood::Alert => Expr {
                open: Vec2::splat(1.12),
                size: Vec2::splat(1.05),
                slant: Vec2::splat(-0.12),
                iris: 0.92,
                brow: Vec4::new(-0.30, 0.046, -0.30, 0.046),
                wide: 0.36,
                smile: 0.0,
                gape: 0.20,
                round: 1.0,
                wave: 0.0,
                sweat: 0.8,
                ..r
            },
            Mood::Cross => Expr {
                open: Vec2::splat(0.66),
                low: Vec2::splat(0.10),
                slant: Vec2::splat(0.72),
                iris: 0.96,
                brow: Vec4::new(0.46, -0.024, 0.46, -0.024),
                wide: 0.60,
                smile: -0.62,
                skew: 0.35 * s,
                wave: 0.45,
                vein: 1.0,
                puff: Vec2::splat(0.35),
                ..r
            },
            Mood::Chilly => Expr {
                open: Vec2::new(0.76, 0.71), low: Vec2::splat(0.055), slant: Vec2::splat(-0.38),
                brow: Vec4::new(-0.46, 0.003, -0.43, 0.010), shine: 0.36, blush: 0.55,
                wide: 0.44, smile: 0.16, wave: 0.08, tilt: 0.05, ..r
            },
            Mood::Grateful => Expr {
                size: Vec2::splat(1.09), open: Vec2::splat(1.10), low: Vec2::splat(0.10),
                pupil: 1.17, shine: 0.98, blush: 0.95, slant: Vec2::splat(-0.14),
                brow: Vec4::new(-0.32, 0.032, -0.25, 0.042),
                wide: 0.89, smile: 1.02, gape: 0.16, wave: 0.0, ..r
            },
            Mood::Nestled => Expr {
                low: Vec2::splat(0.08), brow: Vec4::new(-0.15, 0.0, -0.15, 0.0), blush: 1.,
                wide: 0.88, smile: 1.06, wave: 0.0, ..r
            },
            // can't believe it, can't look away
            Mood::Agog => Expr {
                open: Vec2::splat(1.16), size: pair(1.20, 1.12), iris: 0.86, pupil: 0.74,
                brow: brows(Vec2::new(-0.26, 0.066), Vec2::new(-0.20, 0.050)),
                wide: 0.50, gape: 0.62, round: 1.0, smile: 0.0, wave: 0.0, sweat: 1.0, tilt: 0.03 * s, ..r
            },
            Mood::Wonder => Expr {
                open: Vec2::splat(1.08), size: Vec2::splat(1.04), shine: 0.85,
                brow: Vec4::new(-0.27, 0.036, -0.16, 0.045), tilt: -0.062,
                wide: 0.40, gape: 0.34, round: 1.0, smile: 0.08, wave: 0.0, ..r
            },
            Mood::Blow => Expr {
                open: Vec2::splat(0.77), low: Vec2::splat(0.16), puff: Vec2::splat(0.94),
                brow: Vec4::new(0.14, 0.0, 0.14, 0.0), heat: 0.46,
                wide: 0.44, smile: 0.0, gape: 0.58, round: 1.0, wave: 0.0, ..r
            },
            Mood::Sheepish => Expr {
                open: Vec2::new(0.62, 0.69), slant: Vec2::splat(-0.48),
                brow: Vec4::new(-0.49, -0.01, -0.44, 0.016), tilt: 0.108, blush: 1.0,
                wide: 0.62, smile: -0.14, skew: -0.82, wave: 0.54, ..r
            },
            Mood::Careful => Expr {
                open: Vec2::new(0.76, 0.86), low: Vec2::splat(0.09), shine: 0.32,
                brow: Vec4::new(0.14, -0.01, -0.24, 0.018), tilt: -0.04,
                wide: 0.34, smile: 0.04, round: 0.90, gape: 0.15, wave: 0.0, ..r
            },
            Mood::Tender => Expr {
                open: Vec2::splat(0.87), low: Vec2::splat(0.21), shine: 0.76, blush: 0.82,
                brow: Vec4::new(-0.28, 0.018, -0.22, 0.016), tilt: -0.055,
                wide: 0.94, smile: 0.92, wave: 0.02, ..r
            },
            Mood::Deadpan => Expr { open: Vec2::splat(0.47), low: Vec2::splat(0.05), brow: Vec4::new(-0.02, -0.004, -0.02, -0.004), wide: 0.56, smile: -0.05, wave: 0.0, ..r },
            Mood::Ouch => Expr { squeeze: 1.0, brow: Vec4::new(-0.30, 0.012, -0.30, 0.012), wide: 0.92, smile: -0.45, gape: 0.66, round: 0.55, wave: 0.35, teeth: 2.0, fang: 0.0, sweat: 1.0, blush: 0.7, ..r },
        }
    }
}
