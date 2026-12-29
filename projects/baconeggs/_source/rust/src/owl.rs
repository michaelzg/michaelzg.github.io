//! A Little Shelter. Pepper hops onto a real stone. The stone, the open
//! wing and the leak stay put when the viewer moves around the fire.
use glam::{vec3, Mat3, Mat4, Vec2, Vec3, Vec3Swizzles, Vec4};
use web_sys::WebGl2RenderingContext as GL;

use crate::face::Mood;
use crate::guest::{keys, Cue, Hand, Look, GROUND};
use crate::{assets, gfx, shaders, smooth, sound, Piece, Pose, PI, TAU};

pub const KIND: usize = 6;
pub const END: f32 = 40.;
const SHAKE: f32 = 7.2;
const FALL: f32 = 25.4;
const HIT: f32 = 26.;
const INK_HEAD: u32 = 0x301426;
pub const INK: [(f32, u32); 5] =
    [(1.55, INK_HEAD), (1.10, 0x551e20), (1.55, INK_HEAD), (1.13, 0x281121), (1.03, 0x532026)];

fn hold(t: f32, a: f32, b: f32, c: f32, d: f32) -> f32 {
    smooth(a, b, t) * (1. - smooth(c, d, t))
}

#[derive(Clone, Copy)]
pub struct Shelter {
    pub t: f32,
    pub perch: Vec3,
    stage: Mat3,
    camera: Vec2,
    contact: Vec3,
    reduced: bool,
    rain: bool,
}

impl Shelter {
    pub fn new(stones: &[Vec3], theta: f32, phi: f32, reduced: bool, rain: bool) -> Self {
        // Score both sides. Leave a clear path to the ring and room for
        // the tall ear tufts underneath the skillet handle.
        let mut stage = Mat3::from_rotation_y(theta);
        let score = |p: Vec3| {
            let q = stage.transpose() * p;
            let handle = smooth(0.68, 0.93, p.normalize().dot(crate::HANDLE));
            (q.x.abs() - 1.68).powi(2) + (q.z - 1.28).powi(2) + 4. * handle
        };
        let perch = stones.iter().copied().min_by(|a, b| score(*a).total_cmp(&score(*b))).expect("stone ring");
        // Keep the perch in three-quarter view. Side-on, the raised wing
        // would cross the hot iron or hide one of the two faces.
        let bearing = (stage.x_axis.dot(perch)).atan2(stage.z_axis.dot(perch));
        let yaw = bearing - bearing.signum() * bearing.abs().clamp(0.78, 0.87);
        stage = Mat3::from_rotation_y(theta + yaw);
        if stage.x_axis.dot(perch) < 0. {
            stage.x_axis = -stage.x_axis;
        }
        let mut visit =
            Self { t: HIT, perch, stage, camera: Vec2::new(yaw, 1.32 - phi), contact: Vec3::ZERO, reduced, rain };
        visit.contact = visit.catch();
        visit.t = 0.;
        visit
    }

    pub fn step(&mut self, dt: f32) -> Vec<Cue> {
        let before = self.t;
        self.t += dt;
        let mut cues = vec![];
        for (at, bit) in [
            (1.25, sound::HOOT),
            (2.42, sound::PATTER),
            (3.38, sound::PATTER),
            (4.55, sound::RUFFLE),
            (5.32, sound::PATTER),
            (SHAKE, sound::RUFFLE),
            (8.06, sound::RUFFLE),
            (11.45, sound::HOOT),
            (13.25, sound::SIGH),
            (17.45, sound::RUFFLE),
            (19.46, sound::HOOT),
            (24.50, sound::RUFFLE),
            (HIT, if self.rain { sound::DROP } else { sound::RUFFLE }),
            (29.8, sound::SIGH),
            (34.48, sound::HOOT),
            (35.45, sound::RUFFLE),
            (36.85, sound::PATTER),
            (37.64, sound::PATTER),
        ] {
            if before < at && self.t >= at {
                cues.push(Cue::Foley(bit));
            }
        }
        for at in [7.68, 8.42] {
            if before < at && self.t >= at {
                cues.push(if self.rain {
                    Cue::Foley(sound::DROP)
                } else {
                    Cue::Dust { at: self.perch + Vec3::Y * 0.68, along: -self.right() * 1.9 }
                });
            }
        }
        if !self.rain {
            // Two low eddies cross the stones before Pepper opens his wing.
            for (at, offset) in [(21.65, 1.85), (23.04, 0.42)] {
                if before < at && self.t >= at {
                    cues.push(Cue::Dust {
                        at: self.perch.with_y(GROUND + 0.40) + self.stage * vec3(offset, 0., 0.72),
                        along: -self.right() * 6.2,
                    });
                }
            }
        }
        cues
    }

    pub fn over(&self) -> bool {
        self.t >= END
    }

    pub fn right(&self) -> Vec3 {
        self.stage.x_axis
    }

    pub fn wide(&self) -> f32 {
        if self.reduced {
            1.
        } else {
            hold(self.t, 0., 3.6, 37., END)
        }
    }

    pub fn camera(&self) -> Vec2 {
        self.camera * self.wide()
    }

    pub fn framing(&self, aspect: f32, target: Vec3, radius: f32, view: Vec2) -> (Vec3, f32) {
        let k = self.wide();
        let leak = if !self.rain {
            0.
        } else if self.reduced {
            1.
        } else {
            hold(self.t, 20., 23., 26.6, 29.6)
        };
        let close = if self.reduced { 1. } else { hold(self.t, 2.5, 6.1, 34.5, 38.) };
        let center = self.perch.with_y(0.) * 0.4 + Vec3::Y * (0.46 + 0.44 * leak);
        let target = target.lerp(center + self.right() * (0.42 * (1. - close)), k);
        let frame = [
            self.perch + self.right() * (0.84 + 1.56 * (1. - close)),
            self.perch + Vec3::Y * 2.14,
            self.stage * vec3(-1.27, 1.16, 0.),
            self.stage * vec3(0., -0.39, 1.28),
            self.stage * vec3(0., 2.21 + 0.98 * leak, 1.2),
        ];
        let fit = crate::frame_radius(view, aspect, target, frame);
        let distance = (radius - 3.5 * close + 1.92 * leak).max(6.65).max(fit);
        (target, radius + k * (distance - radius))
    }

    pub fn turn(&self) -> f32 {
        keys(
            &[
                (0., 0.),
                (2., 1.),
                (6., 0.86),
                (8.75, 0.32),
                (11., 1.),
                (20., 0.78),
                (23., 0.05),
                (26., 0.),
                (28., 0.88),
                (35., 0.6),
                (37., 1.),
                (39.7, 0.),
            ],
            self.t,
        )
    }

    pub fn mind(&self) -> (Mood, Look) {
        let mood = match self.t {
            t if t < 4.8 => Mood::Wonder,
            t if t < 7.56 => Mood::Confused,
            t if t < 8.86 => Mood::Ouch,
            t if t < 10.18 => return (Mood::Deadpan, Look::You),
            t if t < 11.5 => Mood::Cross,
            t if t < 13. => Mood::Chilly,
            t if t < 17.6 => Mood::Tender,
            t if t < 19. => Mood::Wonder,
            t if t < 22.6 => Mood::Happy,
            t if t < HIT => Mood::Alert,
            t if t < 26.48 => Mood::Ouch,
            t if t < 27.62 => Mood::Wonder,
            t if t < 30. => Mood::Grateful,
            t if t < 34. => Mood::Nestled,
            t if t < 38.6 => Mood::Tender,
            _ => return (Mood::Content, Look::You),
        };
        let at = if (22.6..27.62).contains(&self.t) {
            if self.rain {
                self.leak().truncate()
            } else {
                self.perch + self.right() * 2. + Vec3::Y
            }
        } else {
            self.feet() + Vec3::Y
        };
        (mood, Look::At(at))
    }

    fn energy(&self) -> f32 {
        if self.reduced {
            0.2
        } else {
            1.
        }
    }

    pub fn sputter(&self) -> f32 {
        (hold(self.t, 7.55, 7.71, 7.85, 8.18) + hold(self.t, 8.2, 8.43, 8.54, 9.1)) * self.energy()
    }

    // The steam and the spirit bend together until the wing cuts the wind.
    pub fn wind(&self) -> f32 {
        if self.rain {
            return 0.;
        }
        hold(self.t, 21.65, 23.6, 24.55, 25.65) * self.energy()
    }

    pub fn lean(&self) -> Vec3 {
        -self.right() * (self.sputter() * 0.17 + self.wind() * 0.24)
            - Vec3::Y * (0.11 * self.sputter() + 0.08 * hold(self.t, 29., 30.6, 33.8, 34.65))
    }

    pub fn warmth(&self) -> f32 {
        hold(self.t, 12.62, 14.58, 18.25, 20.48)
    }

    pub fn rest(&self) -> f32 {
        hold(self.t, 30., 30.95, 33.68, 34.22)
    }

    pub fn hand(&self, rest: Vec3) -> Option<Hand> {
        let ext = self.warmth();
        if ext <= 0. {
            return None;
        }
        let sweep = (self.t * 2.47).sin() * 0.15 * self.energy();
        let at = self.perch + self.stage * vec3(-0.72, 0.49 + sweep, 0.11);
        let via = at * 0.72 + self.stage * vec3(0.02, -0.08, 0.25);
        Some(Hand { at: rest.lerp(at, ext), ext, grip: 0.08, via: Some(rest.lerp(via, ext)) })
    }

    // Walk on the ground, then clear the lip of the stone in a short hop.
    fn path(&self, t: f32) -> Vec3 {
        let hop = hold(t, 4.54, 5.32, 35.97, 36.85);
        let stride = 1. - hold(t, -0.15, 4.78, 36.46, 39.95);
        let d = 4.58 * stride + 0.92 * (1. - hop);
        let y = GROUND + (self.perch.y - GROUND) * hop + 0.30 * (PI * hop).sin() * self.energy();
        self.perch.with_y(y) + self.stage * vec3(d, 0., 0.4 * d)
    }

    pub fn feet(&self) -> Vec3 {
        self.path(self.t)
    }

    pub fn dusk(&self) -> f32 {
        1. - hold(self.t, 0.26, 2.94, 37.33, 39.76)
    }

    fn dry(&self) -> f32 {
        0.19 * smooth(7.24, 9., self.t) + 0.44 * smooth(13., 17.56, self.t) + 0.37 * smooth(17.58, 18.08, self.t)
    }

    pub fn shelter(&self) -> f32 {
        hold(self.t, 24.42, 25.56, 35.3, 36.26)
    }
}

struct Bird {
    body: Mat4,
    head: Mat4,
    feet: [Mat4; 2],
    wings: [(Mat4, f32); 2],
}

impl Shelter {
    fn at(&self, p: Vec3) -> Mat4 {
        Mat4::from_cols(self.stage.x_axis.extend(0.), Vec4::Y, self.stage.z_axis.extend(0.), p.extend(1.))
    }

    fn pose(&self) -> Bird {
        let t = self.t;
        let dry = self.dry();
        let energy = self.energy();
        let hood = self.shelter();
        let walk = 1. - hold(t, 3.82, 4.52, 36.85, 37.28);
        let phase = TAU * t / 0.64;
        let sway = phase.sin() * walk * energy;
        let jump = hold(t, 4.42, 4.84, 5.04, 5.42) + hold(t, 35.95, 36.28, 36.59, 36.98);
        let land = hold(t, 5.15, 5.36, 5.46, 5.87) + hold(t, 36.74, 36.9, 36.98, 37.25);
        let shiver = (1. - smooth(13.1, 14.91, t)) * (t * 29.).sin() * energy;
        let shake = hold(t, SHAKE, 7.43, 8.45, 8.92) * energy;
        let rattle = (t * 24.).sin() * shake;
        let puff = hold(t, 17.54, 17.94, 18.02, 18.72) * energy;
        let bow = hold(t, 9.2, 10.54, 11.46, 12.86) + hold(t, 34.48, 34.78, 34.99, 35.32);
        let breathe = (t * 2.42).sin() * 0.015 * energy;
        let dip = 0.1 * (land + bow + hold(t, 6.38, 7.14, 7.2, 7.49) + hold(t, 17., 17.5, 17.56, 17.98));
        let height = 0.73 + 0.27 * dry + breathe - dip + 0.052 * puff;
        let width = 0.56 + 0.44 * dry + 0.13 * puff + dip * 0.55;
        let yaw = keys(
            &[
                (0., -1.69),
                (4.06, -1.56),
                (5.48, -0.35),
                (7.25, -0.06),
                (10., -0.23),
                (13.5, -0.49),
                (19., -0.26),
                (24., -0.11),
                (35.52, -0.11),
                (36.69, 1.2),
            ],
            t,
        );
        let root = self.at(self.feet());
        let spine =
            root * Mat4::from_translation(vec3(
                0.054 * sway + 0.012 * shiver + 0.063 * hood,
                0.09 + 0.54 * height + 0.045 * sway.abs(),
                0.,
            )) * Mat4::from_rotation_y(yaw)
                * Mat4::from_rotation_z(-0.13 * sway + 0.11 * rattle + 0.03 * shiver);
        let body = spine * Mat4::from_scale(vec3(width, height, width));
        let alert = hold(t, 21.65, 22.4, 25.54, 26.33);
        let sky = if self.rain { alert } else { 0. };
        let peek = hold(t, 2.49, 3.24, 4.17, 5.28) + hold(t, 37.02, 37.41, 37.79, 38.58);
        let head_turn = keys(
            &[
                (4.96, 0.),
                (5.82, -0.37),
                (6.78, 0.),
                (8.84, 0.),
                (9.4, -0.46),
                (13., -0.21),
                (18., -0.23),
                (19.36, 0.22),
                (20.7, -0.26),
                (22.8, -0.57),
                (26.5, -0.27),
                (28., -0.55),
                (30.29, -0.07),
                (34., -0.09),
                (34.44, -0.52),
                (36.41, 0.),
            ],
            t,
        ) + if self.rain { 0. } else { 1.32 * alert };
        let tilt = 0.30 * hold(t, 5.64, 6.07, 6.49, 6.88) - 0.2 * hold(t, 9.32, 9.63, 10., 10.46)
            + 0.19 * hold(t, 19.12, 19.54, 20.07, 20.61)
            - 0.22 * sky
            - 0.12 * hood;
        let head = spine
            * Mat4::from_translation(vec3(0.073 * hood, 0.58 * height + 0.078 * jump - 0.052 * bow, 0.05))
            * Mat4::from_rotation_y(head_turn - 0.68 * rattle + peek * if t < 10. { 1.1 } else { -1.7 })
            * Mat4::from_rotation_x(0.035 - 0.72 * sky + 0.34 * bow + 0.07 * rattle - 0.27 * puff)
            * Mat4::from_rotation_z(tilt + 0.14 * (t * 24.).cos() * shake)
            * Mat4::from_scale(vec3(0.79 + 0.21 * dry, 0.85 + 0.15 * dry, 0.83 + 0.17 * dry));
        let feet = [-1., 1.].map(|s| {
            // Each foot holds the midpoint of its planted stride while the
            // breast sways over it. The next step swings through in the air.
            let u = (t / 0.64 + if s < 0. { 0.5 } else { 0. }).fract();
            let mid = t + (0.25 - u) * 0.64;
            let at = self.path(mid).lerp(self.path(mid + 0.64), smooth(0.5, 1., u));
            let lift = (-u * TAU).sin().max(0.) * 0.105 * walk;
            self.at(self.feet().lerp(at, walk) + Vec3::Y * lift)
                * Mat4::from_rotation_y(yaw)
                * Mat4::from_translation(vec3(s * (0.125 + 0.045 * dry), 0., 0.04))
                * Mat4::from_rotation_x(-0.3 * lift - 0.43 * jump)
                * Mat4::from_scale(vec3(s, 1., 1.) * (0.79 + 0.21 * dry))
        });
        let wings = [-1., 1.].map(|s| {
            let cover = if s < 0. { hood } else { 0. };
            let fan = (0.61 * jump + 0.29 * shake + 0.16 * puff + 0.15 * hood).min(1.);
            let hinge = spine.transform_point3(vec3(s * 0.41 * width, 0.19 * height, 0.));
            // As he reaches, brace the shoulder and take the weight on
            // the near foot. Aim the fan over the spirit's forehead.
            let base = hinge.lerp(self.perch + self.stage * vec3(-0.46, 0.96, 0.02), cover);
            let d = self.stage.transpose() * (self.stage * vec3(-0.54, 1.98, 1.02) - base);
            let dip = hold(t, HIT, HIT + 0.13, HIT + 0.18, HIT + 0.58) * energy;
            let aim = d.z.atan2(-d.x);
            let lift = d.y.atan2(d.xz().length()) - 0.145 * dip;
            let flap = -1.47 + 1.65 * fan + energy * (0.18 * jump * (t * 21.).sin() + 0.27 * s * rattle);
            // Swing the wrist forward while the primaries are folded.
            // Fan them out only once the wrist clears the iron rim.
            let sweep = smooth(0., 0.56, cover) * (1. - smooth(0.76, 1., cover));
            let spread = smooth(0.70, 1., cover);
            let length = (0.40 + 0.15 * dry + 0.55 * fan) * (1. - spread) + d.length() / 1.39 * spread;
            let wing = self.at(base)
                * Mat4::from_rotation_y(yaw + (aim - yaw) * cover + 0.28 * sweep)
                * Mat4::from_scale(vec3(s, 1., 1.))
                * Mat4::from_rotation_x(0.36 * (1. - fan) * (1. - cover))
                * Mat4::from_rotation_z(flap + (lift - flap) * smooth(0., 0.83, cover) + 0.12 * sweep)
                * Mat4::from_scale(vec3(length, 0.78 + 0.22 * dry, 0.63 + 0.17 * dry + 0.38 * spread - 0.24 * sweep));
            (wing, 0.38 * cover)
        });
        Bird { body, head, feet, wings }
    }

    // On the outermost flight feathers. Match bend 13 in the shared vertex shader.
    fn catch(&self) -> Vec3 {
        let (fan, arch) = self.pose().wings[0];
        let tip = vec3(1.15425, 0.03415, 0.14237);
        let u = tip.x / 1.45;
        fan.transform_point3(tip + Vec3::Y * (arch * 4. * u * (1. - u)))
    }

    pub fn leak(&self) -> Vec4 {
        let weight = hold(self.t, 18.6, 21.7, 26.5, 30.);
        if !self.rain || weight <= 0. {
            return Vec4::ZERO;
        }
        self.contact.with_y(2.93).extend(weight)
    }

    /// Shake, then the slow hanging bead, and finally the crown of spray.
    pub fn water(&self, mut drop: impl FnMut(Vec3, f32)) {
        if !self.rain {
            return;
        }
        let t = self.t;
        let count = if self.reduced { 10 } else { 42 };
        if (1.4..SHAKE + 0.37).contains(&t) {
            // Beads still clinging to his brow and the tips of his wings.
            let bird = self.pose();
            let size = 0.048 * (1. - self.dusk()) * (1. - smooth(SHAKE, SHAKE + 0.37, t));
            for p in [vec3(-0.39, 0.32, 0.24), vec3(0.44, 0.10, 0.36), vec3(0.13, 0.37, 0.31)] {
                drop(bird.head.transform_point3(p), size);
            }
            for (wing, _) in bird.wings {
                drop(wing.transform_point3(vec3(1.33, 0., 0.18)), size * 0.82);
            }
        }
        if (SHAKE..9.9).contains(&t) {
            for i in 0..count {
                let at = SHAKE + i as f32 / count as f32 * 1.18;
                let age = t - at;
                if age < 0. {
                    continue;
                }
                let a = i as f32 * 2.4;
                let d = vec3(a.sin(), 0., a.cos());
                let speed = 1.64 + 1.27 * (a * 3.1).sin().abs();
                let h = 0.9 + 0.29 * (a * 1.3).cos() + age * (2.3 + 1.2 * (a * 2.3).cos() - 5.6 * age);
                let p = self.perch + self.stage * (d * (0.36 + speed * age) + Vec3::Y * h);
                if p.y > GROUND {
                    drop(p, 0.021 + 0.021 * (a * 1.6).sin().abs());
                }
            }
        }
        if (21.65..HIT).contains(&t) {
            let at = self.contact;
            let size = 0.153 * smooth(21.65, FALL, t);
            let fall = ((t - FALL) / (HIT - FALL)).max(0.).powi(2);
            let y = 2.93 - size * 0.90;
            drop(at.with_y(y + (at.y + 0.07 - y) * fall), size);
        } else if (HIT..HIT + 0.95).contains(&t) {
            let age = t - HIT;
            let p = self.contact;
            for i in 0..count / 2 {
                let a = i as f32 * 2.4;
                let v = vec3(a.cos() * 1.7, 1.18 + (a * 1.33).cos() + 0.51, 1.82 * a.sin());
                drop(p + v * age - Vec3::Y * (4.4 * age * age), 0.051 * (1. - age / 0.95));
            }
        }
    }

    fn eyes(&self) -> (f32, Vec2) {
        let t = self.t;
        let shut = hold(t, 7.06, 7.23, 8.56, 8.97)
            + hold(t, 14., 14.88, 18.12, 18.49)
            + hold(t, 25.87, 26.04, 26.32, 26.64)
            + hold(t, 29., 30.14, 33.96, 34.39);
        let blink: f32 = [3.73, 6.43, 9.55, 11.68, 13.67, 20.54, 23.42, 27.94, 34.74, 37.55]
            .into_iter()
            .map(|a| hold(t, a, a + 0.1, a + 0.16, a + 0.28))
            .sum();
        let lids = (1. - shut) * (1. - blink) * (1. - 0.4 * hold(t, 9.3, 10.4, 11.51, 12.36));
        let look = Vec2::new(-0.74 * hold(t, 4.7, 5.42, 35.72, 36.45), -0.45);
        let alert = hold(t, 21.28, 21.92, 25.38, 26.08);
        (lids, look + if self.rain { Vec2::Y } else { Vec2::X } * (1.45 * alert))
    }
}

pub struct Pepper {
    parts: Vec<Piece>,
    paint: gfx::Prog,
}

impl Pepper {
    pub fn load(gl: &GL, bytes: &[u8]) -> Result<Self, String> {
        let file = assets::load(bytes)?;
        let mut parts = vec![];
        for (i, name) in ["OwlHead", "OwlBeak", "OwlBody", "OwlWing", "OwlFoot"].into_iter().enumerate() {
            let p =
                file.meshes.iter().flatten().find(|p| p.material == name).ok_or_else(|| format!("missing {name}"))?;
            let uv = p.uv.as_ref().ok_or("missing plumage coordinates")?;
            let mesh = gfx::mesh(
                gl,
                &[(0, 3, p.pos.as_flattened()), (1, 3, p.nrm.as_flattened()), (2, 2, uv.as_flattened())],
                Some(&p.idx),
            );
            parts.push(Piece { mesh, part: i as f32 });
        }
        let paint = gfx::program(gl, "owl", &shaders::cel_vs(), &shaders::owl_fs())?;
        Ok(Self { parts, paint })
    }

    pub fn cast<'a>(&'a self, visit: &Shelter, out: &mut Vec<(&'a Piece, Pose)>) {
        if visit.dusk() >= 1. {
            return;
        }
        let bird = visit.pose();
        let mut add = |i: usize, model, deform| {
            out.push((&self.parts[i], Pose { model, deform, wob: Vec2::ZERO, flop: Vec3::ZERO, limb: Mat3::IDENTITY }))
        };
        add(0, bird.head, Vec4::ZERO);
        add(1, bird.head, Vec4::ZERO);
        add(2, bird.body, Vec4::ZERO);
        for (wing, arch) in bird.wings {
            add(3, wing, Vec4::new(13., arch, 0., 0.));
        }
        for foot in bird.feet {
            add(4, foot, Vec4::ZERO);
        }
    }

    pub fn paint<'a>(&'a self, gl: &'a GL, visit: &Shelter) -> gfx::U<'a> {
        let u = self.paint.bind(gl);
        let (lids, look) = visit.eyes();
        let dry = if visit.rain { visit.dry() } else { 1. };
        u.f("uLids", lids).v2("uLook", look).f("uDry", dry).f("uDusk", visit.dusk());
        u
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{camera_fov, DEFAULT_PHI, DEFAULT_RADIUS, DEFAULT_TARGET, NEAR_FAR, SOCKETS};

    fn stones() -> Vec<Vec3> {
        let scene = assets::load(include_bytes!("../../../campfire.glb")).unwrap();
        scene
            .nodes
            .iter()
            .filter(|n| n.name.starts_with("Stone"))
            .map(|n| {
                let at = match n.name.as_str() {
                    "Stone8" => SOCKETS[0],
                    "Stone5" => SOCKETS[1],
                    _ => n.t,
                };
                let model = Mat4::from_scale_rotation_translation(n.s, n.r, at);
                scene.meshes[n.mesh.unwrap()]
                    .iter()
                    .flat_map(|p| &p.pos)
                    .map(|p| model.transform_point3((*p).into()))
                    .max_by(|a, b| a.y.total_cmp(&b.y))
                    .unwrap()
            })
            .collect()
    }

    #[test]
    fn unfolding_keeps_the_feathers_clear_of_the_skillet() {
        let stones = stones();
        let model = assets::load(include_bytes!("../../../owl.glb")).unwrap();
        let wing = model.meshes.iter().flatten().find(|p| p.material == "OwlWing").unwrap();
        let mut worst = 4.;
        let mut location = (0., 0., Vec3::ZERO);
        for i in 0..72 {
            let theta = i as f32 * TAU / 72.;
            let mut v = Shelter::new(&stones, theta, DEFAULT_PHI, false, true);
            for step in 0..76 {
                v.t = if step < 38 { 24.4 + step as f32 * 0.033 } else { 35.26 + (step - 38) as f32 * 0.033 };
                let (pose, bend) = v.pose().wings[0];
                for p in &wing.pos {
                    let u = p[0] / 1.45;
                    let pos = pose.transform_point3(Vec3::from(*p) + Vec3::Y * (bend * 4. * u * (1. - u)));
                    let space = (pos.xz().length() - 1.08).max((pos.y - 1.015).abs() - 0.14);
                    if space < worst {
                        worst = space;
                        location = (theta, v.t, pos);
                    }
                }
            }
        }
        assert!(worst > 0.015, "{worst} at {location:?}");
    }

    #[test]
    fn the_bead_reaches_the_feathers_before_they_dip() {
        let stones = stones();
        let model = assets::load(include_bytes!("../../../owl.glb")).unwrap();
        let wing = model.meshes.iter().flatten().find(|p| p.material == "OwlWing").unwrap();
        for i in 0..72 {
            let theta = i as f32 * TAU / 72.;
            let mut v = Shelter::new(&stones, theta, DEFAULT_PHI, false, true);
            v.t = HIT;
            let contact = v.catch();
            assert!(contact.y > 1.7 && contact.y < 2.35);
            let (pose, bend) = v.pose().wings[0];
            let distance = wing
                .pos
                .iter()
                .map(|p| {
                    let u = p[0] / 1.45;
                    pose.transform_point3(Vec3::from(*p) + Vec3::Y * (bend * 4. * u * (1. - u))).distance(contact)
                })
                .fold(f32::MAX, f32::min);
            assert!(distance < 0.001, "{distance}");
            v.t = HIT - 0.01;
            let mut bead = None;
            v.water(|p, _| bead = Some(p));
            let p = bead.unwrap();
            assert!(p.xz().distance(contact.xz()) < 0.001 && (0.06..0.16).contains(&(p.y - contact.y)));
            v.t = HIT + 0.14;
            assert!(v.catch().y < contact.y - 0.08);
        }
    }

    #[test]
    fn soaked_arrival_shake_warmth_and_shelter_have_distinct_poses() {
        for reduced in [false, true] {
            let mut v = Shelter::new(&stones(), 0., DEFAULT_PHI, reduced, true);
            let mut sounds = vec![];
            let mut particles = 0;
            while !v.over() {
                let t = v.t;
                if (6.0..7.0).contains(&t) {
                    assert!(v.pose().body.x_axis.length() < 0.64);
                    assert_eq!(v.dry(), 0.);
                }
                if (7.65..8.52).contains(&t) {
                    assert_eq!(v.eyes().0, 0.);
                    v.water(|_, _| particles += 1);
                }
                if (14.9..17.45).contains(&t) {
                    assert_eq!(v.hand(Vec3::ZERO).unwrap().ext, 1.);
                }
                if (31.2..33.5).contains(&t) {
                    assert_eq!((v.shelter(), v.eyes().0, v.rest(), v.dry()), (1., 0., 1., 1.));
                    assert!(v.pose().body.x_axis.length() > 0.99);
                }
                if reduced {
                    assert_eq!(v.wide(), 1.);
                }
                for cue in v.step(0.05) {
                    if let Cue::Foley(bit) = cue {
                        sounds.push(bit);
                    }
                }
            }
            assert!(particles > 90);
            assert_eq!(sounds.iter().filter(|&&bit| bit == sound::HOOT).count(), 4);
            assert_eq!(sounds.iter().filter(|&&bit| bit == sound::DROP).count(), 3);
            assert!(v.hand(Vec3::ZERO).is_none() && v.dusk() == 1.);
            if !reduced {
                assert_eq!(v.wide(), 0.);
            }
        }
    }

    #[test]
    fn dry_visit_shakes_off_dust_and_stills_the_wind_without_water() {
        for reduced in [false, true] {
            let mut v = Shelter::new(&stones(), 0., DEFAULT_PHI, reduced, false);
            let mut dust = [0, 0];
            while !v.over() {
                for cue in v.step(0.05) {
                    match cue {
                        Cue::Foley(sound::DROP) => panic!("dry visit played a drip"),
                        Cue::Dust { .. } => dust[usize::from(v.t > 20.)] += 1,
                        _ => {}
                    }
                }
                assert_eq!(v.leak(), Vec4::ZERO);
                v.water(|_, _| panic!("dry visit emitted a drop"));
                if (23.7..24.35).contains(&v.t) {
                    assert!(v.eyes().1.x > 0. && v.wind() > 0.);
                    assert!(v.lean().dot(v.right()) < 0.);
                }
                if (25.8..34.).contains(&v.t) {
                    assert_eq!((v.wind(), v.shelter()), (0., 1.));
                }
            }
            assert_eq!(dust, [2, 2]);
        }
    }

    #[test]
    fn framed_from_both_sides_on_desktop_and_phone() {
        let stones = stones();
        for (i, rain) in (0..24).flat_map(|i| [(i, false), (i, true)]) {
            let theta = i as f32 * TAU / 24.;
            let mut v = Shelter::new(&stones, theta, DEFAULT_PHI, false, rain);
            for t in [5.6, 8.4, 17.89, 21.3, 24.7, 25.7, 27., 31.] {
                v.t = t;
                let bird = v.pose();
                for aspect in [0.36, 0.47, 1., 1.78] {
                    let phi = DEFAULT_PHI + v.camera().y;
                    let (target, r) =
                        v.framing(aspect, DEFAULT_TARGET, DEFAULT_RADIUS, Vec2::new(theta + v.camera().x, phi));
                    let eye = target + v.stage * vec3(0., phi.cos(), phi.sin()) * r;
                    let vp = Mat4::perspective_rh_gl(camera_fov(aspect), aspect, NEAR_FAR.x, NEAR_FAR.y)
                        * Mat4::look_at_rh(eye, target, Vec3::Y);
                    let check = |p| {
                        let ndc = vp.project_point3(p).truncate();
                        assert!(ndc.abs().max_element() < 0.995, "{theta}, {t}s, {aspect}: {ndc:?}");
                    };
                    check(Vec3::ZERO);
                    check(v.feet());
                    for s in [-1., 1.] {
                        check(bird.head.transform_point3(vec3(s * 0.61, 0.26, 0.)));
                    }
                    if t >= 25.6 {
                        check(v.catch());
                    }
                    if rain && (22.8..26.).contains(&t) {
                        check(v.leak().truncate());
                    }
                }
            }
        }
    }
}
