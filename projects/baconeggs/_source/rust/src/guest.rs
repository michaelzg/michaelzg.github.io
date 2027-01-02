//! Whoever turns up at the fire. Each kind of visit lives in a file of its own; this is what they have in common.

use glam::{Quat, Vec2, Vec3};

use crate::face::Mood;
use crate::firefly::Reply;
use crate::firewood::{self, Gift};
use crate::fish::{self, Flop};
use crate::hiker::Visit;
use crate::owl::{self, Shelter};
use crate::pets::{self, Nap};
use crate::smooth;
use crate::thief::Raid;
use crate::toast::{self, Toast};

/// Height of the bare earth (GROUND in campfire.py).
pub const GROUND: f32 = -0.67;

/// Something that just happened, for the scene to react to.
pub enum Cue {
    Foley(u32),
    Crumbs(Vec3),
    Dust { at: Vec3, along: Vec3 },
    Cinders { at: Vec3, landing: bool },
    /// His first, too-loud reply and the two small lights that follow.
    Breath,
    Whisper,
    /// A boot came down: where its sole is, which way it points, how hard it hit, and which foot (-1 mirrored).
    Step { at: Vec3, along: Vec3, weight: f32, side: f32 },
    /// A boot pushed off.
    Push { at: Vec3, along: Vec3 },
    /// Toe against stone.
    Kick { at: Vec3, along: Vec3 },
    /// Something knocked on the ground.
    Knock { at: Vec3, weight: f32 },
    /// Small feet, pattering.
    Patter { at: Vec3, along: Vec3, weight: f32 },
    /// Hot fat jumped.
    Splash { at: Vec3, n: usize },
    /// The skillet was jogged.
    Jolt { weight: f32 },
    /// Something wet came down flat, in the pan or on the ground.
    Slap { at: Vec3, along: Vec3, weight: f32, pan: bool },
    /// Breakfast hit something it shouldn't have. The grease stays there for a while.
    Mess { at: Vec3, n: usize },
    /// Pond water, thrown at somebody.
    Spray { at: Vec3, to: Vec3 },
    /// A piece of food has come to rest on the ground, and nobody here wants it back.
    Litter { node: usize, lie: Slice },
    /// Fire ran along something, from one end to the other.
    Scorch { from: Vec3, to: Vec3, ignited: bool },
}

/// The hand that puts things right: where it is, how far the arm is out, how closed the fingers are, and what the
/// middle of the arm has to go round, if anything.
pub struct Hand {
    pub at: Vec3,
    pub ext: f32,
    pub grip: f32,
    pub via: Option<Vec3>,
}

pub enum Look {
    You,
    At(Vec3),
}

/// Where a piece of food is while somebody has hold of it: middle, turn, stretch, and how far it sags and droops.
pub struct Slice {
    pub at: Vec3,
    pub rot: Quat,
    pub size: Vec3,
    pub sag: Vec2,
}

/// Values at given times, eased from each to the next.
pub fn keys(k: &[(f32, f32)], u: f32) -> f32 {
    let i = k.iter().rposition(|&(t, _)| u >= t).unwrap_or(0).min(k.len() - 2);
    let ((a, x), (b, y)) = (k[i], k[i + 1]);
    x + (y - x) * smooth(a, b, u)
}

pub enum Guest {
    Hiker(Visit),
    Thief(Raid),
    Firefly(Reply),
    Firewood(Gift),
    Toast(Toast),
    Pets(Nap),
    Owl(Shelter),
    Fish(Flop),
}

/// How many kinds there are, in the order the page numbers its buttons.
pub const KINDS: usize = 8;

/// The log can still be burning when the camper comes back for breakfast.
pub fn choose(random: f32, last: [Option<usize>; 2], wood: bool, toast: bool, pets: bool, owl: bool) -> usize {
    let mut options = [0, 1, 2, fish::KIND, 0, 0, 0, 0];
    let mut count = 4;
    for (ready, kind) in [(wood, firewood::KIND), (toast, toast::KIND), (pets, pets::KIND), (owl, owl::KIND)] {
        if ready {
            options[count] = kind;
            count += 1;
        }
    }
    let i = (random * count as f32) as usize % count;
    if last == [Some(options[i]); 2] { options[(i + 1) % count] } else { options[i] }
}

macro_rules! each {
    ($me:expr, $v:ident => $do:expr) => {
        match $me {
            Guest::Hiker($v) => $do,
            Guest::Thief($v) => $do,
            Guest::Firefly($v) => $do,
            Guest::Firewood($v) => $do,
            Guest::Toast($v) => $do,
            Guest::Pets($v) => $do,
            Guest::Owl($v) => $do,
            Guest::Fish($v) => $do,
        }
    };
}

impl Guest {
    pub fn kind(&self) -> usize {
        match self {
            Guest::Hiker(_) => 0,
            Guest::Thief(_) => 1,
            Guest::Firefly(_) => 2,
            Guest::Firewood(_) => firewood::KIND,
            Guest::Toast(_) => toast::KIND,
            Guest::Pets(_) => pets::KIND,
            Guest::Owl(_) => owl::KIND,
            Guest::Fish(_) => fish::KIND,
        }
    }

    /// Move on by dt, and list what happened on the way.
    pub fn step(&mut self, dt: f32) -> Vec<Cue> {
        each!(self, v => v.step(dt))
    }

    pub fn time(&self) -> f32 {
        each!(self, v => v.t)
    }

    pub fn over(&self) -> bool {
        each!(self, v => v.over())
    }

    /// What the fire makes of it, and where he looks.
    pub fn mind(&self) -> (Mood, Look) {
        each!(self, v => v.mind())
    }

    /// How far he turns toward the action, -1 left to 1 right.
    pub fn turn(&self) -> f32 {
        each!(self, v => v.turn())
    }

    /// How far the camera has eased from the viewer’s framing toward the visitor’s.
    pub fn wide(&self) -> f32 {
        each!(self, v => v.wide())
    }

    /// The side it happens on, 1 for the right.
    pub fn side(&self) -> f32 {
        match self {
            Guest::Hiker(v) => v.dir,
            Guest::Thief(_) => -1.0,
            Guest::Firefly(_) | Guest::Firewood(_) | Guest::Toast(_) | Guest::Pets(_) | Guest::Owl(_) | Guest::Fish(_) => 1.0,
        }
    }

    /// The fire's hand, given where it rests at his side.
    pub fn hand(&self, side: Vec3) -> Option<Hand> {
        match self {
            Guest::Hiker(v) => v.hand(side),
            Guest::Thief(v) => v.hand(side),
            Guest::Firefly(v) => v.hand(side),
            Guest::Toast(v) => v.hand(side),
            Guest::Owl(v) => v.hand(side),
            Guest::Firewood(_) | Guest::Pets(_) | Guest::Fish(_) => None,
        }
    }

    /// What the hand is going for.
    pub fn prize(&self) -> Vec3 {
        match self {
            Guest::Hiker(v) => v.stone().0,
            Guest::Firefly(v) => v.ember().truncate(),
            Guest::Firewood(_) | Guest::Pets(_) | Guest::Fish(_) => Vec3::ZERO,
            Guest::Toast(v) => v.right(),
            Guest::Owl(v) => v.perch,
            Guest::Thief(v) => v.rasher().map_or(Vec3::NEG_X, |s| s.at),
        }
    }

    /// Where a piece of food is, if this visitor has taken it from the pan.
    pub fn slice(&self, node: usize) -> Option<Slice> {
        match self {
            Guest::Thief(v) if v.node == node => v.rasher(),
            Guest::Fish(v) => v.slice(node),
            _ => None,
        }
    }

    pub fn fish(&self) -> Option<&Flop> {
        if let Guest::Fish(v) = self { Some(v) } else { None }
    }

    pub fn owl(&self) -> Option<&Shelter> {
        if let Guest::Owl(v) = self { Some(v) } else { None }
    }

    pub fn pets(&self) -> Option<&Nap> {
        if let Guest::Pets(v) = self { Some(v) } else { None }
    }

    pub fn toast(&self) -> Option<&Toast> {
        if let Guest::Toast(v) = self { Some(v) } else { None }
    }

    pub fn firewood(&self) -> Option<&Gift> {
        if let Guest::Firewood(v) = self { Some(v) } else { None }
    }

    pub fn firefly(&self) -> Option<&Reply> {
        if let Guest::Firefly(v) = self { Some(v) } else { None }
    }

    pub fn hiker(&self) -> Option<&Visit> {
        if let Guest::Hiker(v) = self { Some(v) } else { None }
    }

    pub fn thief(&self) -> Option<&Raid> {
        if let Guest::Thief(v) = self { Some(v) } else { None }
    }
}

#[cfg(test)]
#[test]
fn optional_visits_are_independent_and_never_come_three_times_in_a_row() {
    for mask in 0..16 {
        let [wood, toast, pets, owl] = [1, 2, 4, 8].map(|bit| mask & bit != 0);
        let mut offered = [false; KINDS];
        for i in 0..100 {
            let u = i as f32 / 100.;
            let k = choose(u, [None; 2], wood, toast, pets, owl);
            offered[k] = true;
            assert_ne!(choose(u, [Some(k); 2], wood, toast, pets, owl), k);
        }
        assert_eq!(offered, [true, true, true, wood, toast, pets, owl, true]);
    }
}
