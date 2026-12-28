//! Golden Brown. Work in the slice's frame, x along the fork toward the wrist.
//! The board, both hands and all the tracks in the butter use that same frame.

use glam::{Mat4, Vec2, Vec3, Vec4};

use crate::face::{Expr, Mood};
use crate::guest::{keys, Cue, Hand, Look};
use crate::{gfx, smooth, sound, Piece, Pose, DEFAULT_RADIUS, HANDLE};

pub const KIND: usize = 4;
pub const PARTS: [&str; 5] = ["M_Bread", "M_Board", "M_Fork", "M_Knife", "M_Butter"];
pub const INK: [(f32, u32); 5] = [
    (1.6, 0x532016),
    (1.4, 0x321626),
    (0.91, 0x271425),
    (1.04, 0x351b27),
    (0.7, 0xc36927),
];

const DOWN: f32 = 24.85;
const LIFT: f32 = 33.20;
const END: f32 = 40.;
const CRUMB: f32 = 10.31;
const THICK: f32 = 0.132;
// Limit extension as the fork rolls so the fingertip stays outside its handle.
const UNFURL: f32 = 0.19;
const RIGHT: Mat4 = Mat4::from_cols(Vec4::X, Vec4::Y, Vec4::NEG_Z, Vec4::W);
// The knife covers a little more of the slice on each pass. Local xz,
// duration and contact times are shared with the paint and scrape cues.
const STROKES: [(f32, f32, Vec2, Vec2); 3] = [
    (27.45, 28.56, Vec2::new(-0.18, -0.235), Vec2::new(0.346, -0.058)),
    (28.80, 29.84, Vec2::new(0.29, -0.007), Vec2::new(-0.415, 0.048)),
    (30.10, 30.98, Vec2::new(-0.28, 0.177), Vec2::new(0.157, 0.238)),
];

fn hold(t: f32, a: f32, b: f32, c: f32, d: f32) -> f32 {
    smooth(a, b, t) * (1. - smooth(c, d, t))
}

fn shift(x: f32, y: f32, z: f32) -> Mat4 {
    Mat4::from_translation(Vec3::new(x, y, z))
}

pub struct Toast {
    pub t: f32,
    seed: f32,
    compact: f32,
    stage: Mat4,
    pause: f32,
    start_radius: f32,
    pitch: f32,
    reduced: bool,
}

impl Toast {
    pub fn new(theta: f32, phi: f32, start_radius: f32, aspect: f32, seed: f32, pause: f32, reduced: bool) -> Self {
        // Put the fork on the open side of the iron, even when the camper
        // approaches from behind. The stage stays in the world during orbit.
        let view = Mat4::from_rotation_y(theta);
        let side = if HANDLE.dot(view.x_axis.truncate()) > 0. {
            -1.
        } else {
            1.
        };
        Self {
            t: 0.,
            seed,
            stage: view * Mat4::from_scale(Vec3::new(side, 1., 1.)),
            pause,
            // With a still camera in portrait, keep the board closer to the ring.
            compact: if reduced { 1. - smooth(1.0, 1.37, aspect) } else { 0. },
            start_radius,
            pitch: phi.clamp(0.94, 1.10) - phi,
            reduced,
        }
    }

    fn beat(&self) -> f32 {
        let t = self.t;
        t + self.pause * (hold(t, 0., 3., 6., 9.) - hold(t, 14., 15.8, 17.1, 19.))
    }

    pub fn step(&mut self, dt: f32) -> Vec<Cue> {
        let before = self.beat();
        self.t += dt;
        let t = self.beat();
        let due = |at| before < at && at <= t;
        let mut cues = Vec::new();
        for (at, bit) in [
            (1.1, sound::SLEEVE),
            (6.3, sound::CRACKLE),
            (8.7, sound::CRACKLE),
            (CRUMB, sound::CRUMBS),
            (12.5, sound::CRACKLE),
            (15.1, sound::SLEEVE),
            (18.4, sound::CRACKLE),
            (21.8, sound::CRACKLE),
            (23.1, sound::SLEEVE),
            (DOWN, sound::BOARD),
            (31.75, sound::SET_DOWN),
            (LIFT, sound::LIFT),
            (33.67, sound::CRUMBS),
        ] {
            if due(at) {
                cues.push(Cue::Foley(bit));
            }
        }
        for (start, ..) in STROKES {
            if due(start) {
                cues.push(Cue::Foley(sound::SCRAPE));
            }
        }
        if !self.reduced {
            if due(CRUMB + 0.33) {
                cues.push(Cue::Cinders {
                    at: self.crumb(CRUMB + 0.33),
                    landing: false,
                });
            }
            if due(33.67) {
                cues.push(Cue::Crumbs(
                    self.slice().transform_point3(Vec3::new(-0.54, -0.095, 0.42)),
                ));
            }
        }
        cues
    }

    pub fn over(&self) -> bool {
        self.t >= END
    }

    fn motion(&self) -> f32 {
        if self.reduced {
            0.
        } else {
            1.
        }
    }

    pub fn wide(&self) -> f32 {
        self.motion() * hold(self.t, 0., 3.9, 35., 39.85)
    }

    pub fn pitch(&self) -> f32 {
        self.pitch * self.wide()
    }

    pub fn framing(&self, aspect: f32, target: Vec3, radius: f32) -> (Vec3, f32) {
        let narrow = 1. - smooth(1.0, 1.55, aspect);
        let right = self.stage.x_axis.truncate();
        let k = self.wide();
        let room = (DEFAULT_RADIUS + 1.32 * narrow - self.start_radius).max(0.);
        (
            target + right * (0.24 + 0.36 * narrow) * k,
            (radius + room * k).min(crate::ZOOM.1),
        )
    }

    fn focus(&self) -> f32 {
        hold(self.beat(), 1.45, 3.4, 35.8, 38.66)
    }

    pub fn turn(&self) -> f32 {
        0.59 * self.focus()
    }

    pub fn right(&self) -> Vec3 {
        self.stage.x_axis.truncate()
    }

    pub fn lean(&self) -> Vec3 {
        let t = self.beat();
        let perk = hold(t, 1.6, 2.46, 3.26, 4.55);
        let cook = hold(t, 4.01, 6.12, 14.78, 16.21) + hold(t, 18., 19.78, 22.48, 23.80);
        let nod = hold(t, 35.96, 36.76, 37.19, 38.2);
        self.stage.transform_vector3(Vec3::new(
            0.016 * self.focus() + 0.065 * cook + 0.043 * self.corner(),
            (0.048 * perk - 0.066 * nod + 0.023 * self.corner()) * self.motion(),
            0.048 * cook,
        ))
    }

    pub fn mind(&self) -> (Mood, Look) {
        let t = self.beat();
        let mood = match t {
            ..1.55 => Mood::Content,
            ..3.24 => Mood::Wonder,
            ..4.71 => Mood::Grateful,
            ..15.51 => Mood::Careful,
            ..17.94 => Mood::Tender,
            ..22.5 => Mood::Careful,
            ..26.36 => Mood::Grateful,
            ..27.94 => Mood::Wonder,
            ..35.91 => Mood::Tender,
            ..37.7 => Mood::Nestled,
            _ => Mood::Content,
        };
        let target = if t < 1.55 || t > 37.43 {
            Vec3::new(0.1, 1.17, 0.)
        } else if (26.37..31.42).contains(&t) {
            self.knife().w_axis.truncate()
        } else if t > 34.75 {
            self.stage.transform_point3(Vec3::new(3.43, 3., 1.49))
        } else if (CRUMB..CRUMB + 0.34).contains(&t) {
            self.crumb(t)
        } else {
            self.slice().w_axis.truncate()
        };
        (mood, Look::At(target))
    }

    pub fn expression(&self, e: &mut Expr) {
        let t = self.beat();
        let pleased = hold(t, 35.65, 36.25, 37.32, 38.58);
        e.tilt += self.stage.determinant()
            * ((0.115 + 0.044 * self.seed) * hold(t, 15.3, 16.32, 17.4, 18.9)
                + 0.06 * hold(t, 26.45, 27.7, 29.6, 31.18)
                - 0.10 * self.corner());
        e.smile += 0.16 * pleased;
        e.wide -= 0.14 * pleased;
        e.shine += 0.17 * hold(t, 2., 2.61, 3.21, 4.43);
        e.blush += 0.12 * hold(t, 31.86, 32.74, 34., 35.71);
        if (36.39..37.42).contains(&t) {
            e.arc = 1.;
        }
    }

    pub fn lid(&self) -> f32 {
        1. - hold(self.beat(), 35.97, 36.41, 37.42, 37.97)
    }

    fn corner(&self) -> f32 {
        hold(self.beat(), 20.2, 21.32, 21.95, 22.79)
    }

    // A little fan of three flames. The last lick reaches a cooler corner.
    fn hotspot(&self) -> Vec3 {
        Vec3::new(0.03 + 0.37 * self.corner(), 0., 0.22 * self.corner())
    }

    pub fn hand(&self, rest: Vec3) -> Option<Hand> {
        let t = self.beat();
        let ext = hold(t, 4.26, 5.64, 14.72, 15.49) + hold(t, 17.38, 18.53, 22.65, 23.45);
        if ext <= 0. {
            return None;
        }
        let at = self.slice().transform_point3(self.hotspot())
            + self
                .stage
                .transform_vector3(Vec3::new(0.12, -0.671 + 0.044 * (t * 4.8).sin(), 0.334));
        let via = self.stage.transform_point3(Vec3::new(1.51, -0.001, 1.09));
        Some(Hand {
            at: rest.lerp(at, ext),
            ext,
            grip: 0.17,
            via: Some(rest.lerp(via, ext)),
        })
    }

    pub fn gentle(&self) -> f32 {
        hold(self.beat(), 3.35, 4.1, 23.56, 24.63)
    }

    pub fn fingers(&self) -> Vec3 {
        let t = self.beat();
        let lick = 0.10 * self.motion() * (t * 10.3).sin();
        Vec3::Y * (1.29 + 0.38 * self.corner() + lick) - self.right() * (0.19 + 0.22 * self.corner())
    }

    // Heating instructions in bread space. The exposed face picks up a
    // little colour by conduction before it ever sees the flame directly.
    fn heat(&self) -> Vec3 {
        let t = self.beat();
        let a = smooth(4.9, 15.17, t);
        let b = smooth(17.51, 23.28, t);
        Vec3::new(a, 0.48 * a + 0.52 * b, smooth(20.39, 22.80, t))
    }

    // One rigid transform from the fork to the board, then to the pinching
    // hand. At rest it is the underside, not the slice centre, on the wood.
    fn slice(&self) -> Mat4 {
        let t = self.beat();
        let enter = 1. - smooth(0., 4.96, t);
        let inspect = hold(t, 14.55, 16.47, 17.57, 18.95);
        let withdraw = smooth(22.92, 24.67, t);
        let settle = smooth(24.27, DOWN, t);
        let lift = smooth(LIFT, 34.45, t);
        let leave = smooth(33.94, 36.3, t);
        let wave = 0.032 * (t * 2.53).sin() * hold(t, 1., 4.7, 22.86, DOWN) * self.motion();
        let x = 1.934 + 5.37 * enter + 0.20 * inspect - 0.026 * withdraw + wave + 0.21 * lift + 6.88 * leave
            - self.compact * (0.26 + 0.11 * inspect + 0.235 * withdraw);
        // Seat the toast, then let the supporting wrist take the weight of
        // the knife. Slice, butter, fork, board and both hands move together.
        let impact = hold(t, DOWN, 25.01, 25.02, 25.38);
        let load = STROKES.iter()
            .map(|&(a, b, _, _)| hold(t, a, a + 0.23, b - 0.18, b))
            .sum::<f32>();
        let yield_to_weight = (0.032 * impact + 0.014 * load) * self.motion();
        let y = 1.014 - yield_to_weight + 1.12 * enter + 0.311 * inspect + 0.21 * withdraw
            - (0.376 + 0.32 * self.compact) * settle
            + 0.65 * lift
            + 1.68 * leave
            + 0.56 * wave;
        let z =
            0.77 + 0.83 * enter + 0.29 * inspect + (1.61 - self.compact * 0.48) * withdraw + self.compact * 0.22 * (1. - withdraw) + 0.21 * lift - 0.4 * leave;
        let roll = keys(
            &[
                (0., -2.47),
                (4.69, -2.94),
                (14.62, -2.975),
                (16.7, 0.59),
                (17.44, 0.54),
                (19.22, 0.15),
                (22.86, 0.078),
                (DOWN, 0.16),
                (LIFT, 0.16),
                (34.57, 0.39),
                (36., 0.14),
            ],
            t,
        );
        let yaw = 0.356 + 0.15 * enter - 0.232 * withdraw + 0.23 * lift + self.compact * (0.67 - 0.53 * withdraw);
        let pitch = 0.113 + 0.09 * inspect - 0.113 * settle + 0.071 * lift + 0.47 * yield_to_weight;
        self.stage
            * shift(x, y, z)
            * Mat4::from_rotation_y(yaw)
            * Mat4::from_rotation_z(pitch)
            * Mat4::from_rotation_x(roll + wave)
            * Mat4::from_scale(Vec3::splat(1. - 0.22 * self.compact))
    }

    fn bread(&self) -> Mat4 {
        self.slice() * Mat4::from_scale(Vec3::new(1. + 0.032 * self.seed, 1., 1. - 0.066 * self.seed))
    }

    fn board(&self) -> Mat4 {
        // Once the top of the board meets the bread, hold it there until
        // the lift. Enter underneath, leading with the rounded end.
        let t = self.beat();
        if (DOWN..=LIFT).contains(&t) {
            return self.slice() * shift(0., -THICK, 0.);
        }
        let enter = 1. - smooth(22.74, 24.77, t);
        let leave = smooth(33.65, 35.47, t);
        let away = enter + leave;
        let at = Toast { t: DOWN, ..*self }.slice();
        at * shift(6.65 * away, -THICK - 0.54 * away * (2. - away), 0.41 * away)
            * Mat4::from_rotation_y((0.31 * enter - 0.24 * leave) * self.motion())
            * Mat4::from_rotation_z(-0.16 * away * self.motion())
    }

    // The left palm bears the near corner. Turn it up, then bring
    // the wrist in diagonally so the thumb can reach around the rim.
    fn support(board: Mat4) -> Mat4 {
        board * shift(1.032, -0.183, 0.416)
            * Mat4::from_rotation_y(-0.524)
            * Mat4::from_rotation_x(std::f32::consts::PI)
    }

    fn pickup(&self) -> (Mat4, Vec4) {
        let t = self.beat();
        let enter = 1. - smooth(31.95, 33.1, t);
        let close = smooth(LIFT, 33.84, t);
        let grip = 1.031 + 0.021 * self.seed;
        let hand = self.slice() * shift(grip + 6.16 * enter, 0.34 * enter, -0.058) * RIGHT;
        (hand, Vec4::new(9., 0., close, 1. - close))
    }

    fn fork(&self) -> Mat4 {
        let t = self.beat();
        let out = smooth(24.99, 26.14, t);
        self.slice() * shift(6.35 * out, smooth(25.31, 26.1, t) * 0.58, -0.21 * out)
    }

    fn contact(&self) -> Vec2 {
        let t = self.beat();
        let mut p = STROKES[0].2;
        let mut last = STROKES[0].0 - 0.29;
        for (start, end, a, b) in STROKES {
            p = p.lerp(a, smooth(last, start, t)).lerp(b, smooth(start, end, t));
            last = end;
        }
        p
    }

    fn cream(&self) -> f32 {
        1. - smooth(27.1, 28.51, self.beat())
    }

    fn approach(&self) -> f32 {
        (1. - smooth(26., 27.19, self.beat())).powi(2)
    }

    fn knife(&self) -> Mat4 {
        let t = self.beat();
        let p = self.contact();
        let reach = self.approach();
        let away = smooth(31., 31.87, t);
        let pressure = hold(t, 28.53, 28.66, 28.67, 28.87) + hold(t, 29.78, 29.94, 29.99, 30.17);
        let slide = smooth(27.14, 27.52, t);
        let lift = 0.43 * reach + 0.069 * pressure + 0.49 * smooth(30.94, 31.52, t);
        let roll = -0.08 + 0.21 * slide - 0.31 * hold(t, 28.46, 28.81, 29.83, 30.17);
        let high = 0.186 + self.cream() * 0.25 + lift;
        self.slice()
            * shift(p.x + 6.31 * (reach + away), high, p.y - 0.45 * (reach + away))
            * Mat4::from_rotation_y(0.258 + 0.095 * pressure)
            * Mat4::from_rotation_z(0.194 + 0.055 * pressure)
            * Mat4::from_rotation_x(roll)
    }

    fn butter(&self) -> Mat4 {
        let p = self.contact();
        let r = self.cream();
        let carry = self.approach();
        self.slice()
            * shift(
                p.x + carry * 6.31 - 0.121,
                THICK + 0.43 * carry,
                p.y - 0.45 * carry + 0.069,
            )
            * Mat4::from_rotation_y(-0.181)
            * Mat4::from_scale(Vec3::new(0.38 + 0.65 * r, r, 0.82 + 0.18 * r))
    }

    fn crumb(&self, t: f32) -> Vec3 {
        let d = t - CRUMB;
        let start = Toast { t: CRUMB, ..*self }
            .slice()
            .transform_point3(Vec3::new(-0.43, 0.064, -0.46));
        start + Vec3::new(-0.24 * d, -4.18 * d * d, 0.19 * d)
    }

    pub fn plumes(&self) -> Option<([Vec3; 2], f32)> {
        let t = self.beat();
        let alpha = 0.24 * hold(t, 24.2, 27.31, 33.74, 34.96);
        if alpha <= 0. {
            return None;
        }
        Some((
            [-0.29, 0.23].map(|x| self.slice().transform_point3(Vec3::new(x, THICK, -0.18))),
            alpha,
        ))
    }

    pub fn paint(&self, u: &gfx::U) {
        let t = self.beat();
        u.f("uSeed", self.seed)
            .v3("uToast", self.heat())
            .f("uBoard", hold(t, 24.38, DOWN, LIFT, 33.82))
            .v4(
                "uBlade",
                self.knife()
                    .w_axis
                    .truncate()
                    .extend(hold(t, 26.45, 27.33, 30.98, 31.39)),
            );
        let scale = Vec2::new(1. + 0.032 * self.seed, 1. - 0.066 * self.seed);
        for (name, (start, end, a, b)) in ["uFirst", "uSecond", "uThird"].into_iter().zip(STROKES) {
            let p = a.lerp(b, smooth(start, end, t)) / scale;
            let a = a / scale;
            u.v4(name, Vec4::new(a.x, a.y, p.x, p.y));
        }
        u.v3(
            "uSpread",
            Vec3::new(smooth(27.12, 27.67, t), smooth(28.69, 29.12, t), smooth(30., 30.56, t)),
        )
        .f("uMelt", smooth(27.52, 33.82, t));
    }

    pub fn cast<'a>(&self, kit: &'a [Piece], out: &mut Vec<(&'a Piece, Pose)>) {
        let t = self.beat();
        if !(0.01..36.35).contains(&t) {
            return;
        }
        // Slot zero draws the six parts of a hand, then the props in PARTS order.
        let mut draw = |model, deform, part: usize| {
            for p in kit.iter().filter(|p| (p.part as usize).saturating_sub(5) == part) {
                out.push((
                    p,
                    Pose {
                        model,
                        deform,
                        wob: Vec2::ZERO,
                        flop: Vec3::ZERO,
                        limb: glam::Mat3::IDENTITY,
                    },
                ));
            }
        };
        draw(self.bread(), Vec4::ZERO, 1);
        if !self.reduced && (CRUMB..CRUMB + 0.33).contains(&t) {
            let r = self.crumb(t);
            draw(
                Mat4::from_translation(r)
                    * Mat4::from_rotation_x(t * 17.)
                    * Mat4::from_scale(Vec3::new(0.038, 0.09, 0.032)),
                Vec4::ZERO,
                1,
            );
        }
        if t < 26.14 {
            let fork = self.fork();
            let turn = smooth(14.62, 16.7, t);
            // Relax the index to roll the cylindrical handle across
            // the pads, then close the grip again to check the colour.
            let roll = UNFURL * hold(t, 14.55, 15.44, 15.85, 16.65);
            draw(fork, Vec4::ZERO, 3);
            draw(
                fork * shift(2.02, 0., 0.) * Mat4::from_rotation_x(2.22 - 2.37 * turn) * RIGHT,
                Vec4::new(9., -roll, 0., 0.),
                0,
            );
        }
        if (22.74..35.47).contains(&t) {
            let board = self.board();
            draw(board, Vec4::ZERO, 2);
            draw(Self::support(board), Vec4::new(9., 1., 0., 0.), 0);
        }
        if (26.06..31.87).contains(&t) {
            let knife = self.knife();
            draw(knife, Vec4::ZERO, 4);
            draw(
                knife * shift(1.16, 0., 0.) * Mat4::from_rotation_x(-0.32) * RIGHT,
                Vec4::new(9., -1., 0., 0.),
                0,
            );
            if self.cream() > 0.01 {
                draw(self.butter(), Vec4::ZERO, 5);
            }
        }
        if t > 31.95 {
            let (hand, grip) = self.pickup();
            draw(hand, grip, 0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{assets, guest, guest::Guest, DEFAULT_TARGET, TAU};

    #[test]
    fn optional_visits_are_independent_and_never_come_three_times_in_a_row() {
        for wood in [false, true] {
            for toast in [false, true] {
                let mut offered = [false; guest::KINDS];
                for i in 0..100 {
                    let u = i as f32 / 100.;
                    let k = guest::choose(u, [None; 2], wood, toast);
                    offered[k] = true;
                    assert_ne!(guest::choose(u, [Some(k); 2], wood, toast), k);
                }
                assert_eq!(offered, [true, true, true, wood, toast]);
            }
        }
    }

    #[test]
    fn golden_brown_lasts_forty_seconds_and_each_pass_has_one_scrape() {
        for (dt, reduced) in [(0.05, false), (1. / 60., true)] {
            let mut guest = Guest::Toast(Toast::new(0.9, 0.53, 8.7, 0.49, -0.6, 0.28, reduced));
            let mut cues = Vec::new();
            let mut sparks = 0;
            let mut crumbs = 0;
            while !guest.over() && guest.time() < 41. {
                assert_eq!(guest.kind(), KIND);
                let v = guest.toast().unwrap();
                if reduced {
                    assert_eq!(v.pitch(), 0.);
                    assert_eq!(v.framing(0.49, DEFAULT_TARGET, 8.7), (DEFAULT_TARGET, 8.7));
                }
                for cue in guest.step(dt) {
                    match cue {
                        Cue::Foley(bit) => cues.push(bit.trailing_zeros()),
                        Cue::Crumbs(_) => crumbs += 1,
                        Cue::Cinders { .. } => sparks += 1,
                        _ => panic!("unexpected cue"),
                    }
                }
            }
            assert!((END..END + dt + 0.001).contains(&guest.time()));
            assert_eq!(cues, [16, 22, 22, 23, 22, 16, 22, 22, 16, 24, 25, 25, 25, 26, 27, 23]);
            assert_eq!(sparks, usize::from(!reduced));
            assert_eq!(crumbs, sparks);
            assert_eq!(guest.wide(), 0.);
            assert_eq!(guest.mind().0, Mood::Content);
            assert!(guest.hand(Vec3::ZERO).is_none());
            assert!(guest.toast().unwrap().plumes().is_none());
        }
    }

    #[test]
    fn each_face_heats_once_and_the_fork_waits_until_the_board_takes_the_weight() {
        let kit = assets::load(include_bytes!("../../../toast.glb")).unwrap();
        let part = |name| kit.meshes.iter().flatten().find(|p| p.material == name).unwrap();
        for name in PARTS {
            assert!(part(name).uv.is_some());
        }
        let bread = &part("M_Bread").pos;
        let low = bread.iter().map(|p| p[1]).fold(f32::MAX, f32::min);
        assert!((low + THICK).abs() < 0.009);
        for reduced in [false, true] {
            let mut v = Toast::new(0., 1.03, 10.5, 0.46, 0.62, -0.2, reduced);
            let mut previous = Vec3::ZERO;
            for i in 1..400 {
                v.t = i as f32 / 10.;
                assert!(v.heat().cmpge(previous).all());
                previous = v.heat();
                if v.t < DOWN {
                    assert_eq!(v.fork(), v.slice());
                } else if v.t <= LIFT {
                    let rest = v.board().inverse() * v.bread();
                    assert!((rest.transform_point3(Vec3::Y * low).y).abs() < 0.009);
                }
            }
            v.t = 10.;
            assert!(v.hand(Vec3::ZERO).is_some() && v.slice().y_axis.y < 0.);
            v.t = 16.9;
            assert!(v.hand(Vec3::ZERO).is_none() && v.slice().y_axis.y > 0.);
            assert_eq!(v.heat().x, 1.);
            assert!(v.heat().y < 0.5);
            v.t = 24.;
            assert_eq!(v.heat(), Vec3::ONE);
            for (start, end, a, b) in STROKES {
                for (t, at) in [(start, a), (end, b)] {
                    v.t = t;
                    let p = (v.slice().inverse() * v.knife()).w_axis;
                    assert!(Vec2::new(p.x, p.z).distance(at) < 0.001);
                }
            }
            v.t = 36.7;
            assert_eq!(v.lid(), 0.);
        }
    }

    #[test]
    fn the_whole_crust_rests_on_the_flat_board() {
        let kit = assets::load(include_bytes!("../../../toast.glb")).unwrap();
        let part = |name| kit.meshes.iter().flatten().find(|p| p.material == name).unwrap();
        let board = part("M_Board");
        // Test against the exported top faces. A bounding box would also
        // accept a board with a missing corner underneath the bread.
        let top: Vec<_> = board.idx.as_chunks::<3>().0.iter().filter_map(|tri| {
            let face = tri.map(|i| board.pos[i as usize]);
            face.iter().all(|p| p[1].abs() < 0.001)
                .then(|| face.map(|[x, _, z]| Vec2::new(x, z)))
        }).collect();
        for seed in [-1., 1.] {
            let mut v = Toast::new(0., 1.03, 10.5, 1.6, seed, 0., false);
            v.t = DOWN;
            let rest = v.board().inverse() * v.bread();
            for &point in &part("M_Bread").pos {
                let p = rest.transform_point3(point.into());
                let q = Vec2::new(p.x, p.z);
                assert!(top.iter().any(|&[a, b, c]| {
                    let side = [(a, b), (b, c), (c, a)].map(|(u, v)| (v - u).perp_dot(q - u));
                    side.iter().all(|&s| s >= 0.) || side.iter().all(|&s| s <= 0.)
                }), "unsupported bread at {q:?}");
            }
        }
    }

    #[test]
    fn fingers_wrap_the_handle_and_clear_the_board_through_pickup() {
        let file = gltf::Gltf::from_slice(include_bytes!("../../../toast.glb")).unwrap();
        let skin = file.meshes().flat_map(|m| m.primitives())
            .find(|p| p.material().name() == Some("M_Skin")).unwrap();
        let read = skin.reader(|_| file.blob.as_deref());
        let grip: Vec<_> = read.read_positions().unwrap().map(Vec3::from).collect();
        let poses: Vec<Vec<_>> = read.read_morph_targets().map(|(delta, _, _)| {
            delta.unwrap().zip(&grip).map(|(d, p)| *p + Vec3::from(d)).collect()
        }).collect();
        let [support, lift, guide, touch] = poses.as_slice() else { panic!("missing hand shapes") };
        for weight in [0., UNFURL, 1.] {
            // The wooden handle has a radius of about 0.10. Allow soft
            // contact with the pads but keep them out of the core.
            let radius = grip.iter().zip(guide).map(|(a, b)| a.lerp(*b, weight))
                .filter(|p| (-0.48..0.34).contains(&p.x))
                .map(|p| p.y.hypot(p.z)).fold(f32::MAX, f32::min);
            assert!((0.065..0.11).contains(&radius), "grip radius {radius}");
        }
        let palm = Toast::support(Mat4::IDENTITY);
        let pads: Vec<_> = support.iter().map(|&p| palm.transform_point3(p)).collect();
        assert!(pads.iter().any(|p| p.x < 0.7 && (p.y + 0.17).abs() < 0.01));
        assert!(pads.iter().any(|p| p.z < 0.74 && p.x < 0.9 && p.y.abs() < 0.01));
        let mut v = Toast::new(0., 1.03, 10.5, 1.6, 0., 0., false);
        for frame in 0..=45 {
            v.t = LIFT + frame as f32 / 60.;
            let (hand, pose) = v.pickup();
            let local = v.board().inverse() * hand;
            for (a, b) in touch.iter().zip(lift) {
                let p = local.transform_point3(*a * pose.w + *b * pose.z);
                assert!(p.y >= -0.005, "finger below the board surface at {}s: {p:?}", v.t);
            }
        }
    }

    #[test]
    fn bread_clears_pan_and_handle_on_both_sides_of_the_ring() {
        let kit = assets::load(include_bytes!("../../../toast.glb")).unwrap();
        let bread = &kit
            .meshes
            .iter()
            .flatten()
            .find(|p| p.material == "M_Bread")
            .unwrap()
            .pos;
        for i in 0..12 {
            let theta = TAU * i as f32 / 12.;
            for seed in [-1., 1.] {
                let mut v = Toast::new(theta, 1.03, 10.5, 0.43, seed, 0.21, i % 2 == 1);
                assert!(v.right().dot(HANDLE) <= 0.);
                for t in [4.8, 8.3, 11.7, 14.6, 15.6, 16.8, 18.6, 21.5, 23.48, 24.5, 29.] {
                    v.t = t;
                    let m = v.bread();
                    for pt in bread.iter().step_by(8) {
                        let q = m.transform_point3((*pt).into());
                        assert!(Vec2::new(q.x, q.z).length() > 1.14, "pan t={t} {q:?}");
                        assert!(q.distance(HANDLE * q.dot(HANDLE).max(0.) + Vec3::Y * 1.1) > 0.31);
                    }
                }
            }
        }
    }
}
