//! Golden Brown. Work in the slice's frame, x along the fork toward the wrist.
//! The board, both hands and all the tracks in the butter use that same frame.

use glam::{Mat4, Vec2, Vec3, Vec4};

use crate::camper::{self, Arm};
use crate::face::{Expr, Mood};
use crate::guest::{keys, Cue, Hand, Look, GROUND};
use crate::{frame_radius, gfx, smooth, sound, Piece, Pose, HANDLE};

pub const KIND: usize = 4;
pub const FIRST_PROP: usize = 6 + crate::firewood::PARTS.len();
pub const PARTS: [&str; 5] = ["M_Bread", "M_Board", "M_Fork", "M_Knife", "M_Butter"];
pub const INK: [(f32, u32); 5] = [
    (1.6, 0x532016),
    (1.4, 0x321626),
    (0.91, 0x271425),
    (1.04, 0x351b27),
    (0.7, 0xc36927),
];

// The grip is centred on the tool. All five shapes in toast.py share this wrist seam.
const WRIST: Vec3 = Vec3::new(0.535, 0.206, -0.116);
const FORK_GRIP: f32 = 2.02;
const KNIFE_GRIP: f32 = 1.16;
const HIP: Vec3 = Vec3::new(5.96, 0.51, 1.49);
const TRAY: f32 = GROUND + 0.34;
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

// Match the diameter of each wooden handle to the closed fingers.
// Taper into the unchanged tines and blade below the brass collar.
pub fn fit_handle(name: &str, p: &mut [f32; 3]) {
    let at = if name == "M_Fork" { FORK_GRIP } else { KNIFE_GRIP };
    let scale = 1. - (1. - camper::GRIP_SCALE) * smooth(at - 0.67, at - 0.53, p[0]);
    p[1] *= scale;
    p[2] *= scale;
}

fn hold(t: f32, a: f32, b: f32, c: f32, d: f32) -> f32 {
    smooth(a, b, t) * (1. - smooth(c, d, t))
}

fn shift(x: f32, y: f32, z: f32) -> Mat4 {
    Mat4::from_translation(Vec3::new(x, y, z))
}

pub struct Toast {
    pub t: f32,
    seed: f32,
    stage: Mat4,
    pause: f32,
    start_radius: f32,
    pitch: f32,
    reduced: bool,
}

impl Toast {
    pub fn new(theta: f32, phi: f32, start_radius: f32, _aspect: f32, seed: f32, pause: f32, reduced: bool) -> Self {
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
        self.motion() * hold(self.t, 0., 1.89, 38.3, 39.97)
    }

    pub fn pitch(&self) -> f32 {
        self.pitch * self.wide()
    }

    pub fn opacity(&self) -> f32 {
        hold(self.t, 1.89, 2.56, 37.56, 38.3)
    }

    pub fn shadow_center(&self) -> Vec3 {
        self.stage.transform_point3(Vec3::new(4., 1.3, 1.35))
    }

    pub fn framing(&self, aspect: f32, target: Vec3, radius: f32, angles: Vec2) -> (Vec3, f32) {
        let k = if self.reduced { 1. } else { self.wide() };
        if k == 0. { return (target, radius); }
        let focus = self.stage.transform_point3(Vec3::new(2.22, 1.14, 0.71));
        // Keep both the hearth and the kneeling visitor in the shot, even
        // after orbiting away from the direction the visit started from.
        let points = [
            Vec3::new(-2.5, GROUND, 0.), Vec3::new(0., GROUND, 2.1),
            Vec3::new(0., GROUND, -2.1), Vec3::new(0., 2., 0.),
            HIP + Vec3::new(0.89, -1.18, -1.), HIP + Vec3::new(0.89, -1.18, 1.),
            HIP + Vec3::new(0.2, 4.05, -0.82), HIP + Vec3::new(0.2, 4.05, 0.82),
            HIP + Vec3::new(-2.1, 3.83, -0.82), HIP + Vec3::new(-2.1, 3.83, 0.82),
            HIP + Vec3::new(1.35, 2.76, -1.2), HIP + Vec3::new(1.35, 2.76, 1.2),
            Vec3::new(4.3, GROUND, 3.95), Vec3::new(5.6, GROUND, -1.3),
        ];
        let room = frame_radius(angles, aspect, focus, points.map(|p| self.stage.transform_point3(p)));
        (target.lerp(focus, k), radius + (room - self.start_radius.min(radius)).max(0.) * k)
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
            self.head().w_axis.truncate()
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
        let x = 1.934 + 0.66 * enter + 0.20 * inspect + 0.22 * withdraw + wave + 0.21 * lift + 0.58 * leave;
        // Seat the toast, then let the supporting wrist take the weight of
        // the knife. Slice, butter, fork, board and both hands move together.
        let impact = hold(t, DOWN, 25.01, 25.02, 25.38);
        let load = STROKES.iter()
            .map(|&(a, b, _, _)| hold(t, a, a + 0.23, b - 0.18, b))
            .sum::<f32>();
        let yield_to_weight = (0.032 * impact + 0.014 * load) * self.motion();
        let y = 1.014 - yield_to_weight + 0.35 * enter + 0.311 * inspect + 0.32 * withdraw
            - 0.25 * settle
            + 0.65 * lift
            + 0.27 * leave
            + 0.56 * wave;
        let z = 0.77 + 0.39 * enter + 0.29 * inspect + 1.52 * withdraw + 0.21 * lift - 0.66 * leave;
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
        let yaw = 0.356 + 0.15 * enter + 0.30 * withdraw - 0.06 * lift;
        let pitch = 0.113 + 0.09 * inspect - 0.113 * settle + 0.071 * lift + 0.47 * yield_to_weight;
        self.stage
            * shift(x, y, z)
            * Mat4::from_rotation_y(yaw)
            * Mat4::from_rotation_z(pitch)
            * Mat4::from_rotation_x(roll + wave)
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
        let at = Toast { t: DOWN, ..*self }.slice() * shift(0., -THICK, 0.);
        let rest = self.stage * shift(2.76, 0.89, 3.18) * Mat4::from_rotation_y(0.24);
        travel(at, rest, enter + leave, -0.24)
    }

    // The left palm bears the near corner. Turn it up, then bring
    // the wrist in diagonally so the thumb can reach around the rim.
    fn support(board: Mat4) -> Mat4 {
        board * shift(0.99, -0.183, 0.486)
            * Mat4::from_rotation_y(-0.524)
            * Mat4::from_rotation_x(std::f32::consts::PI)
            * Mat4::from_scale(Vec3::new(camper::GRIP_SCALE, 1., camper::GRIP_SCALE))
    }

    fn pickup(&self) -> (Mat4, Vec4) {
        let t = self.beat();
        let close = smooth(LIFT, 33.84, t);
        let grip = 0.945 + 0.021 * self.seed;
        let hand = self.slice() * shift(grip, 0., -0.058) * RIGHT;
        (hand, Vec4::new(9., 0., close, 1. - close))
    }

    fn tray(&self) -> Mat4 {
        self.stage * shift(3.67, TRAY, -0.82) * Mat4::from_scale(Vec3::new(0.86, 2., 0.82))
    }

    fn fork(&self) -> Mat4 {
        let t = self.beat();
        // Slide the tines completely out of the crust before lowering the
        // fork to the wooden tray. Its handle hangs over the edge.
        let out = smooth(24.99, 25.54, t);
        let fork = self.slice() * shift(1.20 * out, 0., 0.);
        let rest = self.stage * shift(2.95, TRAY + 0.023, -1.11) * Mat4::from_rotation_z(0.032);
        travel(fork, rest, smooth(25.54, 26.03, t), 0.18)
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

    fn knife(&self) -> Mat4 {
        let t = self.beat();
        let p = self.contact();
        let carry = hold(t, 26.33, 27.19, 31.1, 31.75);
        let pressure = hold(t, 28.53, 28.66, 28.67, 28.87) + hold(t, 29.78, 29.94, 29.99, 30.17);
        let slide = smooth(27.14, 27.52, t);
        let lift = 0.069 * pressure + 0.21 * smooth(30.94, 31.36, t);
        let roll = -0.08 + 0.21 * slide - 0.31 * hold(t, 28.46, 28.81, 29.83, 30.17);
        let high = 0.186 + self.cream() * 0.25 + lift;
        let blade = self.slice()
            * shift(p.x, high, p.y)
            * Mat4::from_rotation_y(0.258 + 0.095 * pressure)
            * Mat4::from_rotation_z(0.194 + 0.055 * pressure)
            * Mat4::from_rotation_x(roll);
        let rest = self.stage * shift(3.83, TRAY + 0.037, -0.48) * Mat4::from_rotation_z(0.11);
        // Sweep around the outside of the knees when picking up the knife.
        let arc = 4. * carry * (1. - carry);
        Mat4::from_translation(self.stage.transform_vector3(Vec3::new(-0.71, 0., -0.24)) * arc)
            * travel(rest, blade, carry, 0.41)
    }

    fn butter(&self) -> Mat4 {
        let p = self.contact();
        let r = self.cream();
        let curl = self.slice()
            * shift(p.x - 0.121, THICK, p.y + 0.069)
            * Mat4::from_rotation_y(-0.181);
        let carried = self.knife() * shift(-0.08, 0.02, 0.);
        travel(carried, curl, smooth(26.92, 27.19, self.beat()), 0.)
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
            .f("uOpacity", self.opacity())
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

    fn coat(&self) -> Mat4 {
        let t = self.beat();
        let reach = hold(t, 22.73, 25.47, 32.4, 34.9) - 0.56 * hold(t, 30.65, 31.25, 31.38, 31.94);
        let lean = 0.19 + 0.21 * reach + self.motion() * 0.012 * (t * 3.).sin();
        self.stage * Mat4::from_translation(HIP) * Mat4::from_rotation_z(lean)
    }

    fn head(&self) -> Mat4 {
        let t = self.beat();
        let bow = hold(t, 35.47, 36.44, 36.66, 37.6) * self.motion();
        self.coat() * shift(-0.18, 3.19, 0.)
            * Mat4::from_rotation_y(0.29 + 0.18 * hold(t, 22.83, 24.76, 34., 36.))
            * Mat4::from_rotation_z(0.14 + 0.12 * bow)
    }

    // One working hand changes its grip while the other bears the load.
    // The utensils stay on the tray when released, including on reverse views.
    fn working_hand(&self) -> (Mat4, Vec4) {
        let t = self.beat();
        let turn = smooth(14.62, 16.7, t);
        let roll = UNFURL * hold(t, 14.55, 15.44, 15.85, 16.65);
        let fork = self.fork() * shift(FORK_GRIP, 0., 0.) * Mat4::from_rotation_x(2.22 - 2.37 * turn) * RIGHT;
        let knife = self.knife() * shift(KNIFE_GRIP, 0., 0.) * Mat4::from_rotation_x(-0.32) * RIGHT;
        let (crust, pinch) = self.pickup();
        let change = smooth(26.03, 26.33, t);
        let release = smooth(31.75, 33.1, t);
        let tool = travel(fork, knife, change, 0.25);
        // Open the fingers between handles and again on setting the knife down.
        let open = hold(t, 26.03, 26.16, 26.19, 26.33) + smooth(31.75, 31.98, t);
        let grip = Vec4::new(9., -(roll + change) * (1. - open), 0., open);
        // Keep the pinch wide enough for the thickness of the crust.
        let scale = camper::GRIP_SCALE;
        let size = Vec3::new(scale, scale + (1. - scale) * release, scale);
        (travel(tool, crust, release, 0.46) * Mat4::from_scale(size), grip.lerp(pinch, release))
    }

    fn grips(&self) -> [(Mat4, Vec4); 2] {
        [(Self::support(self.board()), Vec4::new(9., 1., 0., 0.)), self.working_hand()]
    }

    pub fn cast<'a>(&self, kit: &'a [Piece], camper_kit: &'a [Piece], out: &mut Vec<(&'a Piece, Pose)>) {
        let t = self.beat();
        if self.opacity() == 0. { return; }
        let coat = self.coat();
        let legs = self.stage * Mat4::from_translation(HIP);
        let blink = hold(t, 16.1, 16.19, 16.25, 16.34) + hold(t, 36.1, 36.35, 36.71, 37.);
        let smile = 0.24 + 0.76 * smooth(31.4, 34.6, t);
        let sway = -0.08 + 0.04 * (2. * t).sin() * self.motion();
        camper::cast_body(camper_kit, out, coat, self.head(), Some(legs),
            camper::Expression { sway, smile, blink });
        for (side, (hand, grip)) in [1., -1.].into_iter().zip(self.grips()) {
            let arm = Arm::reach(coat, side, hand.transform_point3(WRIST));
            arm.cast_grip(hand, grip, kit, camper_kit, out);
        }

        let mut draw = |model, part: usize| {
            for p in kit.iter().filter(|p| p.part as usize == FIRST_PROP + part) {
                out.push((p, Pose { model, deform: Vec4::ZERO, wob: Vec2::ZERO, flop: Vec3::ZERO, limb: glam::Mat3::IDENTITY }));
            }
        };
        draw(self.bread(), 0);
        if !self.reduced && (CRUMB..CRUMB + 0.33).contains(&t) {
            draw(Mat4::from_translation(self.crumb(t))
                * Mat4::from_rotation_x(t * 17.)
                * Mat4::from_scale(Vec3::new(0.038, 0.09, 0.032)), 0);
        }
        draw(self.board(), 1);
        draw(self.tray(), 1);
        draw(self.fork(), 2);
        draw(self.knife(), 3);
        if self.cream() > 0.01 { draw(self.butter(), 4); }
    }
}

// Both endpoints have the same handedness. Keep each tool rigid during the
// transfer, with enough clearance above the tray and bread for the fingers.
fn travel(a: Mat4, b: Mat4, t: f32, lift: f32) -> Mat4 {
    if t == 0. { return a; }
    if t == 1. { return b; }
    let (scale, from, start) = a.to_scale_rotation_translation();
    let (_, to, end) = b.to_scale_rotation_translation();
    Mat4::from_scale_rotation_translation(
        scale, from.slerp(to, t), start.lerp(end, t) + Vec3::Y * (4. * t * (1. - t) * lift),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{assets, guest::Guest, DEFAULT_TARGET, TAU};

    #[test]
    fn both_sleeves_follow_the_grips_through_each_change_of_tool() {
        for (theta, reduced) in [(0., false), (TAU * 0.47, true)] {
            let mut v = Toast::new(theta, 1.03, 10.5, 1.6, if reduced { -1. } else { 1. }, 0.21, reduced);
            let mut last = [None; 2];
            for frame in 0..=2400 {
                v.t = frame as f32 / 60.;
                if v.opacity() == 0. { continue; }
                let coat = v.coat();
                for (j, (hand, _)) in v.grips().into_iter().enumerate() {
                    let side = if j == 0 { 1. } else { -1. };
                    let wrist = hand.transform_point3(WRIST);
                    let shoulder = coat.transform_point3(Vec3::new(-0.06, 2.11, 0.94 * side));
                    let arm = Arm::reach(coat, side, wrist);
                    let elbow = arm.upper.w_axis.truncate();
                    assert!(wrist.distance(arm.forearm.w_axis.truncate()) < 1e-5);
                    assert!(elbow.distance(arm.forearm.transform_point3(Vec3::X * camper::FOREARM)) < 1e-5);
                    assert!(shoulder.distance(arm.upper.transform_point3(Vec3::X * camper::UPPER)) < 1e-5);
                    assert!((elbow.distance(wrist) - camper::FOREARM).abs() < 1e-4);
                    assert!((elbow.distance(shoulder) - camper::UPPER).abs() < 1e-4);
                    assert!(hand.x_axis.normalize().dot(arm.forearm.x_axis) > 0.25, "folded wrist at {}", v.t);
                    if let Some((w, e)) = last[j] {
                        assert!(wrist.distance(w) < 0.16 && elbow.distance(e) < 0.16, "arm jumped at {}", v.t);
                    }
                    last[j] = Some((wrist, elbow));
                }
            }
        }
    }

    #[test]
    fn utensils_rest_on_the_tray_until_the_hand_takes_their_weight() {
        let kit = assets::load(include_bytes!("../../../models/toast.bin")).unwrap();
        let mut v = Toast::new(2.4, 1.03, 10.5, 0.48, 0., 0., false);
        let tray = v.tray();
        let local = tray.inverse();
        let knife = v.knife();
        v.t = 32.;
        for (name, pose, y) in [("M_Board", tray, GROUND), ("M_Knife", knife, TRAY), ("M_Fork", v.fork(), TRAY)] {
            let prim = kit.meshes.iter().flatten().find(|p| p.material == name).unwrap();
            let low = prim.pos.iter().copied().map(|mut p| {
                if name != "M_Board" { fit_handle(name, &mut p); }
                pose.transform_point3(p.into())
            })
                .filter(|p| name == "M_Board" || {
                    let q = local.transform_point3(*p);
                    (-0.93..1.037).contains(&q.x) && (-0.824..0.768).contains(&q.z)
                }).map(|p| p.y).fold(f32::MAX, f32::min);
            assert!((low - y).abs() < 0.005, "{name} clearance {}", low - y);
        }
    }

    #[test]
    fn orbit_keeps_the_kneeling_camper_in_frame_on_both_sides() {
        let kit = assets::load(include_bytes!("../../../models/camper.bin")).unwrap();
        for (theta, aspect, reduced) in [(0., 1.6, false), (TAU * 0.45, 0.46, true)] {
            let mut v = Toast::new(theta, 1.03, 10.5, aspect, 0., 0., reduced);
            for t in [2.2, 16.8, 26.1, 29., 33.4, 37.8] {
                v.t = t;
                for i in 0..12 {
                    let yaw = TAU * i as f32 / 12.;
                    let phi: f32 = [0.4, 1.03, 1.36][i % 3];
                    let view = Vec2::new(yaw, phi);
                    let (target, r) = v.framing(aspect, DEFAULT_TARGET, 10.5, view);
                    let eye = target + r * Vec3::new(yaw.sin() * phi.sin(), phi.cos(), yaw.cos() * phi.sin());
                    let vp = Mat4::perspective_rh_gl(crate::camera_fov(aspect), aspect, crate::NEAR_FAR.x, crate::NEAR_FAR.y)
                        * Mat4::look_at_rh(eye, target, Vec3::Y);
                    for prim in kit.meshes.iter().flatten() {
                        let model = match prim.material.as_str() {
                            "M_Face" | "M_Hair" => v.head(),
                            "M_Trousers" | "M_Boot" => v.stage * Mat4::from_translation(HIP),
                            "M_Coat" => v.coat(),
                            _ => continue,
                        };
                        let clip = vp * model;
                        for p in prim.pos.iter().step_by(16) {
                            let q = clip.project_point3((*p).into());
                            assert!(q.abs().max_element() < 1., "cropped {} at {t}s, view {view}: {q}", prim.material);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn golden_brown_lasts_forty_seconds_and_each_pass_has_one_scrape() {
        for (dt, reduced) in [(0.05, false), (1. / 60., true)] {
            let mut guest = Guest::Toast(Toast::new(0.9, 0.53, 8.7, 0.49, -0.6, 0.28, reduced));
            let view = Vec2::new(0.9, 0.53);
            let still = guest.toast().unwrap().framing(0.49, DEFAULT_TARGET, 8.7, view);
            let mut cues = Vec::new();
            let mut sparks = 0;
            let mut crumbs = 0;
            while !guest.over() && guest.time() < 41. {
                assert_eq!(guest.kind(), KIND);
                let v = guest.toast().unwrap();
                if reduced {
                    assert_eq!(v.pitch(), 0.);
                    assert_eq!(v.framing(0.49, DEFAULT_TARGET, 8.7, view), still);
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
        let kit = assets::load(include_bytes!("../../../models/toast.bin")).unwrap();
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
        let kit = assets::load(include_bytes!("../../../models/toast.bin")).unwrap();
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
    fn all_five_hand_poses_fit_the_forearm_and_face() {
        let kit = assets::load(include_bytes!("../../../models/camper.bin")).unwrap();
        let face = kit.meshes.iter().flatten().find(|p| p.material == "M_Face").unwrap();
        let height = face.pos.iter().map(|p| p[1]).fold(f32::MIN, f32::max)
            - face.pos.iter().map(|p| p[1]).fold(f32::MAX, f32::min);
        let [fork, support, lift, knife, touch] = camper::hand_shapes(include_bytes!("../../../models/toast.bin"));
        let mut v = Toast::new(0., 1.03, 10.5, 1.6, 0., 0., false);
        for (t, side, pose) in [(8., 1, fork), (28., 0, support), (28., 1, knife), (LIFT, 1, touch), (35., 1, lift)] {
            v.t = t;
            let hand = v.grips()[side].0;
            let reach = pose.iter().map(|p| hand.transform_vector3(*p - WRIST).length()).fold(0., f32::max);
            assert!((0.40..0.68).contains(&(reach / camper::FOREARM)), "hand at {t}s reaches {reach}");
            assert!(reach < 0.64 * height, "hand at {t}s reaches {reach}, face height {height}");
        }
    }

    #[test]
    fn fingers_wrap_the_handle_and_clear_the_board_through_pickup() {
        let [grip, support, lift, guide, touch] = camper::hand_shapes(include_bytes!("../../../models/toast.bin"));
        let mut v = Toast::new(0., 1.03, 10.5, 1.6, 0., 0., false);
        for (t, name, x) in [(8., "M_Fork", 2.02), (15.65, "M_Fork", 2.02), (28., "M_Knife", 1.16)] {
            v.t = t;
            let tool = if name == "M_Fork" { v.fork() } else { v.knife() };
            let (hand, pose) = v.working_hand();
            let local = tool.inverse() * hand;
            let mut rim = [x, 0.10, 0.];
            fit_handle(name, &mut rim);
            let radius = grip.iter().zip(&guide).map(|(a, b)| local.transform_point3(a.lerp(*b, -pose.y)))
                .filter(|p| (-0.48..0.34).contains(&(p.x - x)))
                .map(|p| p.y.hypot(p.z)).fold(f32::MAX, f32::min);
            assert!((0.65..1.1).contains(&(radius / rim[1])), "grip radius {radius} at {t}s");
        }
        let palm = Toast::support(Mat4::IDENTITY);
        let pads: Vec<_> = support.iter().map(|&p| palm.transform_point3(p)).collect();
        assert!(pads.iter().any(|p| p.x < 0.7 && (p.y + 0.17).abs() < 0.01));
        assert!(pads.iter().any(|p| p.z < 0.74 && p.x < 0.9 && p.y.abs() < 0.01));
        for frame in 0..=45 {
            v.t = LIFT + frame as f32 / 60.;
            let (hand, pose) = v.working_hand();
            let local = v.board().inverse() * hand;
            for (a, b) in touch.iter().zip(&lift) {
                let p = local.transform_point3(*a * pose.w + *b * pose.z);
                assert!(p.y >= -0.005, "finger below the board surface at {}s: {p:?}", v.t);
            }
        }
    }

    #[test]
    fn bread_clears_pan_and_handle_on_both_sides_of_the_ring() {
        let kit = assets::load(include_bytes!("../../../models/toast.bin")).unwrap();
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
