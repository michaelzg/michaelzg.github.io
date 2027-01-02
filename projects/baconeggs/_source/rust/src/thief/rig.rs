//! How a raccoon is put together. A `Stance` says what one is doing (where it stands, how low it crouches, what it
//! looks at); `Bones` and `Figure` turn that into the matrices the renderer draws, for any size of raccoon.

use glam::{Mat3, Mat4, Quat, Vec2, Vec3, Vec4};

use crate::guest::GROUND;
use crate::{smooth, PI, TAU};

/// Model units to world units for a grown one, and for its hands.
pub const SIZE: f32 = 1.16;
pub const PAW: f32 = 1.04;
/// Where a rasher sits between finger and thumb, in the hand's own space.
pub const GRASP: Vec3 = Vec3::new(0.035, -0.105, 0.285);

/// What sets one member of the family apart from another.
#[derive(Clone, Copy)]
pub struct Build {
    /// Model units to world units: the body, the head, the hands.
    pub size: f32,
    pub head: f32,
    pub paw: f32,
    /// Multiplies the colours of its fur.
    pub coat: Vec3,
    /// How fluffy it is to begin with.
    pub down: f32,
}

impl Build {
    pub const fn new(scale: f32, head: f32, coat: Vec3, down: f32) -> Build {
        Build { size: SIZE * scale, head: SIZE * scale * head, paw: PAW * scale * (0.5 + 0.5 * head), coat, down }
    }

    /// Lengths worked out on the grown one, for this one.
    fn of(&self, x: f32) -> f32 {
        x * self.size / SIZE
    }
}

/// Something long bent along a curve: where it starts, what it bends toward, where it ends.
pub type Bend = Mat3;

/// The whole animal at one moment.
#[derive(Clone, Copy)]
pub struct Figure {
    pub body: Mat4,
    /// Its left and right, here and below.
    pub feet: [Mat4; 2],
    pub head: Mat4,
    pub ears: [Mat4; 2],
    pub arms: [Bend; 2],
    pub hands: [(Mat4, f32); 2],
    pub tail: Bend,
    /// What the limbs keep square to.
    pub square: Vec3,
    /// How far its fur stands on end.
    pub puff: f32,
    /// See `uEye` and `uMien` in `fur_fs`.
    pub eyes: Vec4,
    pub mien: Vec4,
    /// How far out of the light it is.
    pub dim: f32,
    pub coat: Vec3,
    /// How thick its limbs are.
    pub girth: f32,
}

/// Turn from one heading to another by the shorter way.
pub fn swing(a: f32, b: f32, k: f32) -> f32 {
    a + ((b - a + PI).rem_euclid(TAU) - PI) * k
}

/// A turn that points z along `way` and keeps y as near `up` as it can.
pub fn facing(way: Vec3, up: Vec3) -> Quat {
    let z = way.normalize_or(Vec3::Z);
    let x = up.cross(z).normalize_or(Vec3::X);
    Quat::from_mat3(&Mat3::from_cols(x, z.cross(x), z))
}

pub fn heading(way: Vec3) -> f32 {
    way.x.atan2(way.z)
}

#[derive(Clone, Copy)]
pub struct Paw {
    pub at: Vec3,
    pub rot: Quat,
    pub curl: f32,
}

impl Paw {
    pub fn mix(&mut self, to: Paw, k: f32) {
        self.at = self.at.lerp(to.at, k);
        self.rot = self.rot.slerp(to.rot, k);
        self.curl += (to.curl - self.curl) * k;
    }
}

/// What it is doing. Angles are in radians and headings are about the vertical, from z toward x.
#[derive(Clone, Copy)]
pub struct Stance {
    /// Between its feet.
    pub at: Vec3,
    pub yaw: f32,
    /// 0 hunched right down, 1 at full height.
    pub rise: f32,
    pub lean: f32,
    pub roll: f32,
    pub hop: f32,
    /// On tiptoe.
    pub stretch: f32,
    /// Where it is in its stride, and how much of a stride it is.
    pub phase: f32,
    pub pace: f32,
    /// Down on its bottom with its feet in the air.
    pub sit: f32,
    /// What it is looking at.
    pub watch: Vec3,
    /// How far the head goes along with the eyes, and how it's cocked.
    pub nosy: f32,
    pub nod: f32,
    pub cock: f32,
    /// A heading, pitch and tilt for the head given outright, and how much they count.
    pub neck: Vec4,
    /// Neck stretched up and back, out of the heat.
    pub crane: f32,
    /// Ears laid back.
    pub back: f32,
    pub lids: Vec2,
    pub wide: f32,
    pub cross: f32,
    pub mouth: f32,
    pub wag: f32,
    /// Tail flying out behind.
    pub stream: f32,
    pub puff: f32,
}

impl Stance {
    pub fn new(at: Vec3, yaw: f32, watch: Vec3) -> Stance {
        Stance {
            at, yaw, rise: 0.94, lean: 0.10, roll: 0., hop: 0., stretch: 0., phase: 0., pace: 0., sit: 0., watch, nosy: 0.8, nod: 0., cock: 0., neck: Vec4::ZERO,
            crane: 0., back: 0., lids: Vec2::ONE, wide: 0., cross: 0., mouth: 0., wag: 1., stream: 0., puff: 0.,
        }
    }

    /// The same raccoon part of the way to doing something else.
    pub fn mix(&self, b: &Stance, k: f32) -> Stance {
        let f = |x: f32, y: f32| x + (y - x) * k;
        Stance {
            at: self.at.lerp(b.at, k), yaw: swing(self.yaw, b.yaw, k), rise: f(self.rise, b.rise), lean: f(self.lean, b.lean), roll: f(self.roll, b.roll),
            hop: f(self.hop, b.hop), stretch: f(self.stretch, b.stretch), phase: self.phase, pace: f(self.pace, b.pace), sit: f(self.sit, b.sit),
            watch: self.watch.lerp(b.watch, k), nosy: f(self.nosy, b.nosy), nod: f(self.nod, b.nod), cock: f(self.cock, b.cock),
            // one that counts for nothing has no say in where the other points
            neck: if b.neck.w == 0. { self.neck.with_w(self.neck.w * (1. - k)) } else if self.neck.w == 0. { b.neck.with_w(b.neck.w * k) } else { self.neck.lerp(b.neck, k) },
            crane: f(self.crane, b.crane), back: f(self.back, b.back), lids: self.lids.lerp(b.lids, k), wide: f(self.wide, b.wide), cross: f(self.cross, b.cross),
            mouth: f(self.mouth, b.mouth), wag: f(self.wag, b.wag), stream: f(self.stream, b.stream), puff: f(self.puff, b.puff),
        }
    }
}

/// The body, posed, so hands can be put on it and things can be put in its hands.
#[derive(Clone, Copy)]
pub struct Bones {
    pub build: Build,
    pub body: Mat4,
    pub feet: [Mat4; 2],
    pub head: Mat4,
    pub face: Quat,
    pub left: Vec3,
    pub ahead: Vec3,
}

impl Bones {
    pub fn new(s: &Stance, b: &Build) -> Bones {
        let size = b.size;
        let step = s.phase.sin() * s.pace;
        let at = s.at + Vec3::Y * s.hop;
        let turn = Quat::from_rotation_y(s.yaw);
        let tilt = turn * Quat::from_rotation_z(s.roll + 0.075 * step) * Quat::from_rotation_x(s.lean);

        // Crouch and rise through the haunches. Roll about their forward or rear edge, keeping them over the paws.
        let height = 1. - 0.42 * (1. - s.rise) + 0.02 * step.abs() + 0.03 * s.stretch;
        let pivot = Vec3::Y * 0.40 * size;
        let shift = (pivot - tilt * pivot).with_y(s.lean.sin() * if s.lean > 0. { 0.36 } else { -0.18 } * size);
        let drop = Vec3::Y * (-0.10 * size * s.sit);
        let body = Mat4::from_scale_rotation_translation(Vec3::new(1., height, 1.) * size, tilt, at + shift + drop);

        // The toe pads in RacBodyFeet stand 0.022 above the model origin.
        let feet = [0., PI].map(|k| {
            let (up, fore) = ((s.phase + k).sin().max(0.) * s.pace, (s.phase + k).cos() * s.pace);
            // heels lift first, and it sits down with its toes in the air
            let (heel, toe) = (Vec3::new(0., 0.022, 0.085), Vec3::new(0., 0.022, 0.60));
            let (kick, lift) = (Mat4::from_rotation_x(-1.05 * s.sit), Mat4::from_rotation_x(0.35 * up));
            let place = Vec3::new(0., 0.13 * up - 0.022, -0.17 * fore + 0.16 * s.sit);
            Mat4::from_scale_rotation_translation(Vec3::splat(size), turn, at)
                * Mat4::from_translation(place + heel) * kick * Mat4::from_translation(toe - heel) * lift * Mat4::from_translation(-toe)
        });

        // The head turns to what it is watching, as far as a neck will go, and is cheated a little toward the lens.
        let neck = body.transform_point3(Vec3::new(0.0, 1.66, 0.17));
        let to = s.watch - (neck + Vec3::Y * 0.2 * b.head);
        let over = swing(0., heading(to) - s.yaw, 1.);
        // it gives up on what goes round behind it, rather than whipping from one shoulder to the other
        let aim = over.clamp(-1.15, 1.15) * (1. - smooth(2.1, PI, over.abs()));
        let hy = s.yaw + aim * s.nosy;
        let round = swing(0., hy, 1.);
        let hy = hy - round * 0.22 * (1. - smooth(1.9, 2.7, round.abs())) * s.nosy;
        let hp = (-to.y.atan2(to.with_y(0.).length()) * 0.62).clamp(-0.55, 0.36) * s.nosy.min(1.) + 0.06 + s.nod;
        let (hy, hp, cock) = (swing(hy, s.neck.x, s.neck.w), hp + (s.neck.y - hp) * s.neck.w, s.cock + (s.neck.z - s.cock) * s.neck.w);
        let face = Quat::from_rotation_y(hy) * Quat::from_rotation_x(hp) * Quat::from_rotation_z(cock);
        let (left, ahead) = (body.transform_vector3(Vec3::X).normalize(), body.transform_vector3(Vec3::Z).normalize());
        let crane = (Vec3::Y * 0.21 - (turn * Vec3::Z) * 0.14) * b.of(s.crane);
        let head = Mat4::from_scale_rotation_translation(Vec3::splat(b.head), face, neck + face * Vec3::new(0.0, 0.17, 0.10) * b.head + crane);
        Bones { build: *b, body, feet, head, face, left, ahead }
    }

    /// A place on its body, in model units.
    pub fn on(&self, x: f32, y: f32, z: f32) -> Vec3 {
        self.body.transform_point3(Vec3::new(x, y, z))
    }

    pub fn nose(&self) -> Vec3 {
        self.head.transform_point3(Vec3::new(0., -0.13, 0.66))
    }

    pub fn mouth(&self) -> Vec3 {
        self.head.transform_point3(Vec3::new(0., -0.19, 0.44))
    }

    /// A direction given by its left, up and the way it faces.
    pub fn way(&self, x: f32, y: f32, z: f32) -> Vec3 {
        self.left * x + Vec3::Y * y + self.ahead * z
    }

    /// The wrist, for fingers that close on `at`.
    pub fn grasp(&self, at: Vec3, rot: Quat) -> Vec3 {
        at - rot * (GRASP * self.build.paw)
    }

    /// Both hands kept to its chest, `s` 1 for the left.
    pub fn tuck(&self, s: f32, t: f32) -> Paw {
        let rot = facing(self.ahead * 0.45 - Vec3::Y * 0.9, self.ahead);
        Paw { at: self.on(s * 0.13, 1.04 + 0.01 * (t * 5.0).sin(), 0.50), rot, curl: 0.40 }
    }

    /// `hold`, if somebody has it by the tail, is where, how tight it's pulled, and how far that has got.
    pub fn figure(&self, s: &Stance, hands: [Paw; 2], hold: Option<(Vec3, f32, f32)>, t: f32) -> Figure {
        let b = &self.build;
        let on = |x, y, z| self.on(x, y, z);
        let twitch = 0.12 * (t * 23.0).sin() * (1.0 - smooth(0.0, 0.12, ((t * 0.37 + b.size).fract() * 2.7 - 1.2).abs() - 0.06));
        let back = s.back + twitch;
        let ears = [1.0f32, -1.0].map(|k| {
            let r = Quat::from_rotation_y(k * (0.31 + 0.5 * back)) * Quat::from_rotation_z(-k * (0.38 + 0.38 * back)) * Quat::from_rotation_x(-0.14 - 0.75 * back);
            self.head * Mat4::from_rotation_translation(r, Vec3::new(k * 0.232, 0.225, -0.075))
        });

        let d = (self.face.inverse() * (s.watch - self.head.w_axis.truncate())).normalize_or(Vec3::Z);
        let gaze = Vec2::new(d.x * 0.62, d.y * 0.62 + 0.10).clamp_length_max(0.34);

        let arms = [1.0f32, -1.0].map(|k| {
            let Paw { at, rot, .. } = hands[if k > 0.0 { 0 } else { 1 }];
            let from = on(k * 0.27, 1.34, 0.08);
            let to = at - rot * Vec3::Z * b.of(0.02);
            // spare length goes into a drooping elbow
            let slack = (1.32 * b.size - from.distance(to)).max(0.0);
            let elbow = (from + to) * 0.5 - Vec3::Y * (b.of(0.10) + 0.62 * slack) + self.left * k * (b.of(0.10) + 0.32 * slack)
                + Vec3::Y * b.of(0.14) * (1.0 - smooth(0.0, b.of(0.35), slack));
            Mat3::from_cols(from, elbow, to)
        });

        let beat = t + b.size * 7.;
        let wag = ((beat * 2.6).sin() * 0.16 + (beat * 11.0).sin() * 0.05 * s.stretch) * s.wag;
        let rump = on(0.0, 0.42, -0.42);
        let mut bow = on(0.10 * wag, 0.02, -1.30).lerp(on(-0.10, 0.50, -1.15), s.stream);
        let mut tip = on(0.12 + 0.55 * wag, 1.42, -1.45).lerp(on(-0.35 + 0.3 * wag, 0.95, -1.65), s.stream);
        if let Some((at, taut, k)) = hold {
            // pulled straight, or slung in between
            tip = tip.lerp(at, k);
            bow = bow.lerp((rump + at) * 0.5 - Vec3::Y * b.of(0.30 * (1. - taut)), k);
        }
        let floor = |v: Vec3| v.with_y(v.y.max(if s.at.y > GROUND + 0.3 { -9. } else { GROUND + 0.14 * b.size }));
        let blink = {
            let u = (beat * 0.31).fract() * 3.2;
            1. - (PI * (u / 0.15).clamp(0., 1.)).sin()
        };

        Figure {
            body: self.body,
            feet: self.feet,
            head: self.head,
            ears,
            arms,
            hands: hands.map(|p| (Mat4::from_scale_rotation_translation(Vec3::splat(b.paw), p.rot, p.at), p.curl)),
            tail: Mat3::from_cols(rump, floor(bow), floor(tip)),
            square: self.left,
            puff: s.puff + b.down,
            eyes: Vec4::new(s.lids.x * blink, s.lids.y * blink, gaze.x, gaze.y),
            mien: Vec4::new(s.wide, s.cross, s.mouth, 0.0),
            dim: smooth(5.9, 9.0, s.at.with_y(0.).length()),
            coat: b.coat,
            girth: b.size,
        }
    }
}
