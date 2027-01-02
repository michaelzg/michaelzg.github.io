//! Every plan, every ending, every way of turning up: nobody jumps, floats, walks through the fire or leaves anything hanging.

use super::*;
use glam::{Mat3, Vec4};
use std::collections::BTreeMap;

const REST: Mat4 = Mat4::from_cols(Vec4::new(0.92, 0.0, -0.39, 0.), Vec4::Y, Vec4::new(0.39, 0., 0.92, 0.), Vec4::new(-0.3, 0.95, -0.1, 1.));
const HALF: f32 = 0.62;

/// What went wrong, said once for each kind of thing with the time of the worst of it.
#[derive(Default)]
struct Faults(BTreeMap<String, (f32, String)>);

impl Faults {
    fn check(&mut self, what: impl Into<String>, value: f32, limit: f32, place: impl FnOnce() -> String) {
        if value > limit || value.is_nan() {
            let worst = self.0.entry(what.into()).or_insert((f32::NEG_INFINITY, String::new()));
            if value > worst.0 || value.is_nan() { *worst = (value, place()); }
        }
    }

    fn none(self) {
        let n = self.0.len();
        for (what, (v, place)) in self.0.iter().take(60) { println!("{what}: {v:.3} at {place}"); }
        assert_eq!(n, 0, "see above");
    }
}

fn rolls() -> Vec<Roll> {
    let mut out = vec![];
    for plan in PLANS {
        for fate in FATES {
            if plan == Plan::Trade && fate != Fate::Win { continue; }
            for k in 0..12usize {
                let luck = Vec2::new((k as f32 * 0.37 + 0.05).fract(), (k as f32 * 0.61 + 0.02).fract());
                out.push(Roll { plan, fate, gift: GIFTS[(k * 2 + k / 5) % GIFTS.len()], shelf: k % SHELF.len(), arrival: k % 3, party: (k / 3) % 2, luck });
            }
        }
    }
    out
}

fn raid(roll: Roll) -> Raid {
    Raid::from(0, &REST, HALF, roll)
}

fn told(r: &Roll) -> String {
    format!("{:?} {:?} {:?} arrival {} party {} luck {:.2}", r.plan, r.fate, r.gift, r.arrival, r.party, r.luck)
}

fn all(raid: &Raid) -> Vec<Figure> {
    raid.figures().collect()
}

/// The worst that any part of someone moved.
fn moved(a: &Figure, b: &Figure) -> [(&'static str, f32); 6] {
    let d = |a: &Mat4, b: &Mat4| a.w_axis.distance(b.w_axis);
    let two = |a: &[Mat4; 2], b: &[Mat4; 2]| d(&a[0], &b[0]).max(d(&a[1], &b[1]));
    [("body", d(&a.body, &b.body)), ("head", d(&a.head, &b.head)), ("nose", a.head.transform_point3(Vec3::Z * 0.5).distance(b.head.transform_point3(Vec3::Z * 0.5))),
        ("feet", two(&a.feet, &b.feet)), ("hands", d(&a.hands[0].0, &b.hands[0].0).max(d(&a.hands[1].0, &b.hands[1].0))), ("tail", a.tail.z_axis.distance(b.tail.z_axis))]
}

#[test]
fn nobody_jumps_and_everybody_goes_home() {
    let mut faults = Faults::default();
    const DT: f32 = 1. / 60.;
    for roll in rolls() {
        let mut raid = raid(roll);
        let mut last = all(&raid);
        assert!(last.iter().all(|f| f.dim == 1.), "someone's there already: {}", told(&roll));
        while !raid.over() {
            raid.t += DT;
            let now = all(&raid);
            for (who, (a, b)) in last.iter().zip(&now).enumerate() {
                assert!(b.body.is_finite() && b.head.is_finite() && b.tail.is_finite() && b.square.is_finite() && b.eyes.is_finite() && b.mien.is_finite(), "{} at {}", told(&roll), raid.t);
                if a.dim >= 1. && b.dim >= 1. { continue; }
                for (part, d) in moved(a, b) {
                    faults.check(format!("{:?} {who} {part} jumps", roll.plan), d / DT, if part == "hands" || part == "tail" { 38. } else if part == "body" { 19. } else { 32. }, || format!("{:.2} {}", raid.t, told(&roll)));
                }
                faults.check(format!("{:?} {who} square turns over", roll.plan), a.square.angle_between(b.square) / DT, 30., || format!("{:.2} {}", raid.t, told(&roll)));
            }
            last = now;
        }
        for (who, f) in last.iter().enumerate() { faults.check(format!("{who} is still here"), 1. - f.dim, 0., || told(&roll)); }
    }
    faults.none();
}

#[test]
fn they_keep_out_of_the_fire_and_out_of_each_other() {
    let mut faults = Faults::default();
    for roll in rolls() {
        let mut raid = raid(roll);
        while !raid.over() {
            raid.t += 1. / 20.;
            let at: [Vec3; FAMILY] = std::array::from_fn(|i| raid.play.stance(i, raid.t).at);
            for who in 0..FAMILY {
                faults.check(format!("{:?} {who} is in the fire", roll.plan), 2.30 - at[who].with_y(0.).length(), 0., || format!("{:.2} {} {}", raid.t, at[who], told(&roll)));
                for other in 0..who {
                    if (at[who].y - at[other].y).abs() > 0.4 || swag::dusk(at[who]) > 0.8 || swag::dusk(at[other]) > 0.8 { continue; }
                    let girth = (rig_size(who) + rig_size(other)) * 0.27;
                    faults.check(format!("{:?} {other} and {who} overlap", roll.plan), girth - at[who].distance(at[other]), 0.05, || format!("{:.2} {}", raid.t, told(&roll)));
                }
            }
        }
    }
    faults.none();
}

#[test]
fn hind_paws_stay_on_the_ground() {
    let model = crate::assets::load(include_bytes!("../../../../models/visitors.bin")).unwrap();
    let feet = model.nodes.iter().find(|n| n.name == "RacBodyFeet").unwrap();
    let pads = &model.meshes[feet.mesh.unwrap()][0].pos;
    let mut faults = Faults::default();
    for roll in rolls().into_iter().step_by(5) {
        let mut raid = raid(roll);
        while !raid.over() {
            raid.t += 1. / 15.;
            for (who, f) in raid.figures().enumerate().filter(|f| f.1.dim < 1.) {
                let low = [0, 1].map(|k| pads.iter().filter(|p| (p[0] > 0.) == (k == 0)).map(|&p| f.feet[k].transform_point3(p.into()).y).fold(f32::MAX, f32::min));
                faults.check(format!("{:?} {who} sinks", roll.plan), GROUND - low[0].min(low[1]), 0.03, || format!("{:.2} {}", raid.t, told(&roll)));
                // unless it's hopping, thrown over, riding, or being swung by the tail
                let s = raid.play.stance(who, raid.t);
                if s.hop < 0.01 && s.at.y < GROUND + 0.01 && s.roll.abs() < 0.3 && s.lean.abs() < 0.6 {
                    faults.check(format!("{:?} {who} floats", roll.plan), low[0].min(low[1]) - GROUND, 0.05, || format!("{:.2} {}", raid.t, told(&roll)));
                }
            }
        }
    }
    faults.none();
}

#[test]
fn the_bacon_goes_where_the_story_says_and_never_hangs_or_vanishes() {
    let mut faults = Faults::default();
    const DT: f32 = 1. / 60.;
    for roll in rolls() {
        let mut raid = raid(roll);
        let mut last: Option<Vec3> = None;
        let (mut stolen, mut was_home) = (false, true);
        let won = roll.fate != Fate::Lose;
        while !raid.over() {
            raid.step(DT);
            let now = raid.rasher();
            assert!(raid.home() || raid.eaten() || now.is_some() || raid.dusk() >= 1., "no rasher at {} {}", raid.t, told(&roll));
            if let (Some(a), Some(b)) = (last, now.as_ref()) {
                faults.check(format!("{:?} bacon jumps", roll.plan), a.distance(b.at) / DT, 18., || format!("{:.2} {}", raid.t, told(&roll)));
            }
            if let (None, Some(b), true) = (last, now.as_ref(), was_home) {
                faults.check(format!("{:?} bacon leaves the pan with a jump", roll.plan), b.at.distance(REST.w_axis.truncate()), 0.12, || format!("{:.2} {}", raid.t, told(&roll)));
            }
            if let (Some(a), None, true) = (last, now.as_ref(), raid.home()) {
                faults.check(format!("{:?} bacon gets back with a jump", roll.plan), a.distance(REST.w_axis.truncate()), 0.25, || format!("{:.2} {}", raid.t, told(&roll)));
            }
            if raid.eaten() && last.is_some() && raid.play.script.meat.iter().any(|h| matches!(h.to, play::Meat::Heads(..))) { panic!("it was still in sight: {}", told(&roll)); }
            stolen |= now.is_some();
            was_home = raid.home();
            last = now.map(|s| s.at);
        }
        assert!(stolen, "nobody touched it: {}", told(&roll));
        assert_eq!((raid.eaten(), raid.home()), (won, !won), "{}", told(&roll));
    }
    faults.none();
}

#[test]
fn what_they_bring_is_carried_in_and_never_appears_or_vanishes() {
    let mut faults = Faults::default();
    const DT: f32 = 1. / 60.;
    for roll in rolls() {
        let mut raid = raid(roll);
        let here = |raid: &Raid| -> Vec<(Kind, Vec3, f32)> {
            raid.props().iter().map(|p| (p.kind, p.bend.map_or(p.model.w_axis.truncate(), |b| b.x_axis), p.dim)).filter(|p| p.2 < 1.).collect()
        };
        let mut last = here(&raid);
        assert!(last.is_empty(), "{last:?} {}", told(&roll));
        let lips = raid.play.lips;
        while !raid.over() {
            raid.step(DT);
            let now = here(&raid);
            for (kind, at, dim) in &now {
                match last.iter().find(|p| p.0 == *kind) {
                    Some((_, was, _)) => faults.check(format!("{:?} {kind:?} jumps", roll.plan), was.distance(*at) / DT, if *kind == Kind::Line { 36. } else { 26. }, || format!("{:.2} {was} to {at} {}", raid.t, told(&roll))),
                    None => faults.check(format!("{:?} {kind:?} appears", roll.plan), 1. - dim, 0.05, || format!("{:.2} {at} {}", raid.t, told(&roll))),
                }
                if *kind != Kind::Line { faults.check(format!("{:?} {kind:?} is under the ground", roll.plan), GROUND - at.y, 0.01, || format!("{:.2} {}", raid.t, told(&roll))); }
            }
            for (kind, at, dim) in last.iter().filter(|p| now.iter().all(|n| n.0 != p.0)) {
                // eaten, burned, or out of sight
                let used = at.distance(lips) < 0.3 || at.with_y(0.).length() < 1.35 || *kind == Kind::Line;
                if !used { faults.check(format!("{:?} {kind:?} vanishes", roll.plan), 1. - dim, 0.05, || format!("{:.2} {at} {}", raid.t, told(&roll))); }
            }
            last = now;
        }
        // the only things left behind are presents
        for (kind, at, _) in last { assert!(kind == roll.gift && SHELF.iter().any(|s| s.with_y(0.).distance(at.with_y(0.)) < 0.01), "left {kind:?} at {at}: {}", told(&roll)); }
    }
    faults.none();
}

#[test]
fn the_camera_keeps_them_all_in_from_every_side() {
    let mut faults = Faults::default();
    for roll in rolls().into_iter().step_by(3) {
        let mut raid = raid(roll);
        while raid.t < raid.length() - 3. {
            raid.t += 0.25;
            if raid.t < 2.4 { continue; }
            let figures: Vec<_> = raid.figures().enumerate().filter(|f| f.1.dim < 0.08).collect();
            for (aspect, yaws) in [(1.6, 4), (1., 4), (0.5, 2)] {
                for k in 0..yaws {
                    let yaw = TAU_4 * k as f32 - 0.2;
                    let view = Vec2::new(yaw, crate::DEFAULT_PHI);
                    let (center, radius) = raid.framing(aspect, crate::DEFAULT_TARGET, crate::DEFAULT_RADIUS, view);
                    let eye = center + Mat3::from_rotation_y(yaw) * Vec3::new(0., view.y.cos(), view.y.sin()) * radius;
                    let vp = Mat4::perspective_rh_gl(crate::camera_fov(aspect), aspect, crate::NEAR_FAR.x, crate::NEAR_FAR.y) * Mat4::look_at_rh(eye, center, Vec3::Y);
                    for (who, f) in &figures {
                        for (part, point) in [("ears", f.head.transform_point3(Vec3::Y * 0.42)), ("feet", f.feet[0].w_axis.truncate()), ("tail", f.tail.z_axis)] {
                            let xy = vp.project_point3(point).truncate();
                            faults.check(format!("{:?} {who} {part} out of frame, aspect {aspect}", roll.plan), xy.abs().max_element(), 1.0, || format!("{:.2} yaw {yaw:.1} {xy:.2} {}", raid.t, told(&roll)));
                        }
                    }
                }
            }
        }
    }
    faults.none();
}
const TAU_4: f32 = crate::PI * 0.5;

#[test]
fn a_tap_sends_them_running_from_wherever_they_are() {
    let mut faults = Faults::default();
    const DT: f32 = 1. / 60.;
    for roll in rolls().into_iter().step_by(2) {
        let safe = raid(roll).play.script.safe;
        let mut tap = 0.85;
        while tap < safe - 0.06 {
            let mut raid = raid(roll);
            raid.t = tap;
            let before = all(&raid);
            let (wide, hush, turn) = (raid.wide(), raid.hush(), raid.turn());
            let view = Vec2::new(0., crate::DEFAULT_PHI);
            let shot = raid.framing(1.5, crate::DEFAULT_TARGET, crate::DEFAULT_RADIUS, view);
            let carried = raid.props().len();
            assert!(raid.startle() && !raid.startle());
            let place = |raid: &Raid| format!("tap {tap:.2} then {:.2} {}", raid.t, told(&roll));
            let after = raid.framing(1.5, crate::DEFAULT_TARGET, crate::DEFAULT_RADIUS, view);
            faults.check("the camera jumps", shot.0.distance(after.0).max((shot.1 - after.1).abs()), 0.05, || place(&raid));
            faults.check("the flames jump", (raid.hush() - hush).abs().max((raid.wide() - wide).abs()).max((raid.turn() - turn).abs()), 1e-3, || place(&raid));
            assert_eq!(raid.props().len(), carried, "{}", place(&raid));
            let mut last = before;
            let here = all(&raid);
            for (a, b) in last.iter().zip(&here) { for (part, d) in moved(a, b) { faults.check(format!("{part} moves at the tap"), d, 1e-3, || place(&raid)); } }
            while !raid.over() {
                raid.step(DT);
                assert!(raid.home() && raid.rasher().is_none() && raid.hand(Vec3::X).is_none(), "{}", place(&raid));
                let now = all(&raid);
                for (who, (a, b)) in last.iter().zip(&now).enumerate() {
                    if a.dim >= 1. && b.dim >= 1. { continue; }
                    for (part, d) in moved(a, b) { faults.check(format!("{who} {part} jumps"), d / DT, 36., || place(&raid)); }
                }
                last = now;
            }
            assert!(raid.t - tap < 7.5, "{} seconds to leave", raid.t - tap);
            for f in &last { assert_eq!(f.dim, 1., "{}", place(&raid)); }
            for p in raid.props() { assert!(p.dim >= 1., "left {:?}: {}", p.kind, place(&raid)); }
            tap += 0.83;
        }
    }
    faults.none();
}

#[test]
fn he_scorches_them_once_and_only_when_he_holds_on() {
    for roll in rolls() {
        for dt in [1. / 60., 0.05] {
            let mut raid = raid(roll);
            let mut lit = 0;
            while !raid.over() {
                for cue in raid.step(dt) {
                    if let Cue::Scorch { ignited: true, .. } = cue { lit += 1; }
                }
            }
            assert!(lit <= 1, "{lit} {}", told(&roll));
            if roll.plan == Plan::Tug { assert_eq!(lit, u32::from(roll.fate != Fate::Win), "{}", told(&roll)); }
        }
    }
}

#[test]
fn the_raids_keep_changing_and_he_runs_out_of_shelf_gracefully() {
    let (mut wins, mut plans, mut gifts) = (0, BTreeMap::new(), BTreeMap::new());
    for seed in 1..200u32 {
        let mut rng = Rng(seed * 7919);
        let mut memory = Memory::default();
        let (mut last, mut streak) = (None, 0i32);
        for _ in 0..12 {
            let mut raid = Raid::new(0, &REST, HALF, &mut rng, &mut memory);
            let r = raid.roll;
            assert!(last != Some(r.plan));
            last = Some(r.plan);
            streak = if r.fate == Fate::Lose { streak.min(0) - 1 } else { streak.max(0) + 1 };
            assert!((-2..=3).contains(&streak), "{streak} in a row");
            wins += u32::from(r.fate != Fate::Lose);
            *plans.entry(format!("{:?}", r.plan)).or_insert(0) += 1;
            *gifts.entry(format!("{:?}", r.gift)).or_insert(0) += 1;
            raid.t = raid.length() + 0.1;
            raid.leave(&mut memory);
            let mut places: Vec<_> = memory.kept.iter().map(|k| k.0).collect();
            places.sort();
            places.dedup();
            assert_eq!(places.len(), memory.kept.len(), "two things in one place");
        }
    }
    let share = wins as f32 / (199. * 12.);
    assert!((0.48..0.64).contains(&share), "they get it {share} of the time");
    assert!(plans.len() == PLANS.len() && plans.values().all(|n| *n > 300), "{plans:?}");
    assert!(gifts.len() == GIFTS.len(), "{gifts:?}");
}
