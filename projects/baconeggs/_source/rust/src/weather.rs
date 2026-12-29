//! Under the Tarp. Weather has its own clock and dice. The rain keeps falling
//! during a visit, but the visitor always gets the spirit's full attention.

use glam::{Quat, Vec2, Vec3, Vec4};

use crate::{guest::Hand, smooth, sound, Expr, Rng};

const BUILD: f32 = 24.;
const EBB: f32 = 45.;
const DRY: f32 = 245.;

#[derive(Clone, Copy, PartialEq)]
enum Phase {
    Clear,
    Shower,
    Passing,
}

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Clear,
    Auto,
    Continuous,
}

pub struct Weather {
    mode: Mode,
    phase: Phase,
    reduced: bool,
    rng: Rng,
    // Count down, including during long periods of continuous rain. Only the
    // opening is choreographed, so its clock can stop at the last pose.
    left: f32,
    pub age: f32,
    passing: f32,
    pulling: bool,
    quick: bool,
    pub sleeve: bool,
    pub rain: f32,
    pub wet: f32,
    pub cover: f32,
    pub mist: f32,
    pub wind: Vec2,
    start: Vec3,
    gust: [f32; 3],
    pub stage: Quat,
    idle: f32,
    warm: bool,
    pub settle: f32,
    pub hands: f32,
    pub glance: Option<Vec3>,
    follow: f32,
}

impl Weather {
    pub fn new(reduced: bool) -> Self {
        Weather {
            mode: Mode::Clear,
            phase: Phase::Clear,
            reduced,
            rng: Rng(37),
            left: 0.,
            age: 0.,
            passing: 0.,
            pulling: false,
            quick: false,
            sleeve: false,
            rain: 0.,
            wet: 0.,
            cover: 0.,
            mist: 0.,
            wind: Vec2::ZERO,
            start: Vec3::ZERO,
            gust: [0.; 3],
            stage: Quat::IDENTITY,
            idle: 0.,
            warm: false,
            settle: 0.,
            hands: 0.,
            glance: None,
            follow: 0.,
        }
    }

    pub fn seed(&mut self, n: u32) {
        self.rng = Rng((n ^ 0x97ac_33d5) | 1);
    }

    pub fn select(&mut self, n: u32, yaw: f32) {
        let mode = match n {
            2 => Mode::Continuous,
            1 if !self.reduced => Mode::Auto,
            _ => Mode::Clear,
        };
        if mode == self.mode {
            return;
        }
        self.mode = mode;
        match mode {
            Mode::Clear => self.finish(),
            Mode::Auto if self.phase == Phase::Clear => self.left = self.rng.range(85., 150.),
            Mode::Auto => self.left = self.rng.range(180., 480.) - EBB,
            Mode::Continuous => self.begin(yaw),
        }
    }

    fn begin(&mut self, yaw: f32) {
        if self.phase == Phase::Shower {
            return;
        }
        if self.cover == 0. && !self.setup() {
            self.stage = Quat::from_rotation_y(yaw);
            self.sleeve = false;
            self.age = 0.;
        }
        self.start = Vec3::new(self.rain, self.mist, self.cover);
        self.phase = Phase::Shower;
        self.quick = false;
        self.pulling = false;
        self.left = self.rng.range(180., 480.) - EBB;
        self.idle = self.rng.range(35., 56.);
    }

    /// An invitation in dry weather brings one shower. Keep the saved mode
    /// intact and open the fly by the time Pepper reaches the stones.
    pub fn shelter(&mut self, yaw: f32) {
        if self.phase != Phase::Shower {
            self.begin(yaw);
            self.left = crate::owl::END;
        }
        self.left = self.left.max(crate::owl::END);
        if self.age < 13.8 {
            self.quick = true;
            self.age = self.age.max(8.8);
            self.sleeve = false;
        }
    }

    pub fn raining(&self) -> bool {
        self.phase == Phase::Shower && self.cover >= 0.98
    }

    fn finish(&mut self) {
        if self.phase != Phase::Shower {
            return;
        }
        self.pulling = self.setup() || self.cover > 0.;
        self.phase = Phase::Passing;
        self.passing = 0.;
        self.start = Vec3::new(self.rain, self.mist, self.cover);
        self.idle = 0.;
    }

    pub fn opening(&self) -> bool {
        (self.phase == Phase::Shower || self.pulling) && self.age < 20. && !self.reduced
    }

    pub fn setup(&self) -> bool {
        self.opening() && (5.2..16.5).contains(&self.age)
    }

    pub fn step(&mut self, dt: f32, yaw: f32, free: bool, camper_free: bool) -> u32 {
        let mut sounds = 0;
        let prev = self.age;
        self.age = (self.age + dt).min(90.);
        match self.phase {
            Phase::Clear => {
                if self.mode == Mode::Auto {
                    self.left -= dt;
                    if self.left <= 0. && free {
                        self.begin(yaw);
                    }
                }
            }
            Phase::Shower => {
                let t = self.age;
                if self.quick {
                    // The sky still changes from its current colour while
                    // the fly opens within the five seconds of the walk in.
                    self.rain = (self.rain + dt * 0.27).min(1.);
                    self.mist = (self.mist + dt * 0.22).min(1.);
                    self.cover = self.cover.max(smooth(8.8, 13.8, t));
                } else if self.start.z > 0. {
                    // A listener can change their mind while the canvas is coming down.
                    self.rain = (self.rain + dt * 0.1).min(1.);
                    self.mist = (self.mist + dt * 0.1).min(1.);
                    self.cover = (self.cover + dt * 0.24).min(1.);
                } else {
                    let early = if self.mode == Mode::Continuous { 0.082 } else { 0.082 * smooth(1.3, 5., t) };
                    self.rain = self.start.x.max(early) + (1. - self.start.x.max(early)) * smooth(5., BUILD, t);
                    self.mist = self.start.y + (1. - self.start.y) * smooth(0., 19., t);
                    self.cover = smooth(8.8, 13.8, t);
                }
                if self.mode != Mode::Continuous {
                    self.left -= dt;
                    if self.left <= 0. {
                        self.finish();
                    }
                }
            }
            Phase::Passing => {
                self.passing += dt;
                self.rain = self.start.x * (1. - smooth(0., EBB, self.passing));
                self.mist = self.start.y * (1. - smooth(5., 68., self.passing));
                // Finish a pull already underway. Never leave a half-open
                // fly suspended over the fire for the duration of the ebb.
                if self.pulling {
                    self.cover = smooth(8.8, 13.8, self.age) * (1. - smooth(55., 63., self.passing));
                }
                if self.passing >= 68. {
                    self.phase = Phase::Clear;
                    self.pulling = false;
                    self.left = self.rng.range(255., 480.);
                }
            }
        }
        if self.opening() {
            let crossed = |at| prev < at && self.age >= at;
            // Decide once. A guest leaving halfway through the pull mustn't
            // make a third arm materialize around the guy line.
            if crossed(5.2) {
                self.sleeve = camper_free;
            }
            if self.sleeve && (crossed(6.6) || crossed(11.8)) {
                sounds |= sound::SLEEVE;
            }
            if crossed(16.75) && free && self.phase == Phase::Shower {
                sounds |= sound::SIGH;
            }
        }
        // Fine rain darkens stones first. Small standing pools take longer
        // to fill. Keep the reservoir after the rain for a slow evaporation.
        self.wet = (self.wet + dt * (self.rain / 24. - (1. - self.rain) / DRY)).clamp(0., 1.);
        for (phase, rate) in self.gust.iter_mut().zip([0.47, 1.12, 0.115]) {
            *phase = (*phase + rate * dt) % crate::TAU;
        }
        let [a, b, c] = self.gust.map(f32::sin);
        let breeze = self.mist.max(if self.opening() { smooth(0., 2., self.age) } else { 0. });
        self.wind = Vec2::new(0.91 + 0.39 * a + 0.105 * b, 0.22 * c - 0.24) * breeze;

        self.settle = 0.;
        self.hands = 0.;
        self.follow = (self.follow - dt).max(0.);
        if !free || self.follow <= 0. {
            self.glance = None;
        }
        if self.phase == Phase::Shower && !self.reduced {
            if free && self.opening() {
                self.settle = smooth(15.4, 16.55, self.age) * (1. - smooth(18.35, 19.9, self.age));
                if (3.2..7.).contains(&self.age) {
                    let lift = smooth(3.55, 4.35, self.age);
                    self.glance = Some(self.stage * Vec3::new(1.6 - 2.25 * lift, -0.3 + 3.4 * lift, 1.));
                }
            }
            self.idle -= dt;
            if self.idle <= 0. {
                let s = -self.idle;
                if s < dt {
                    self.warm = self.rng.next() < 0.55;
                }
                if s > 6. || !free {
                    self.idle = if free { self.rng.range(40., 73.) } else { self.rng.range(12., 24.) };
                } else {
                    self.settle = smooth(0.7, 2.1, s) * (1. - smooth(3.55, 5.2, s));
                    if self.warm {
                        self.hands = smooth(0., 1.45, s) * (1. - smooth(4.2, 5.95, s));
                    }
                    if s >= 2. && s - dt < 2. && self.rng.next() < 0.5 {
                        sounds |= sound::SIGH;
                    }
                }
            }
        }
        sounds
    }

    pub fn notice(&mut self, free: bool) -> bool {
        free && !self.reduced
            && self.age > BUILD
            && self.phase == Phase::Shower
            && self.idle > 1.
            && self.rng.next() < 0.16
    }

    pub fn watch(&mut self, point: Vec3, free: bool) {
        if free && self.settle == 0. {
            self.glance = Some(point);
            self.follow = 0.69;
        }
    }

    pub fn expression(&self, e: &mut Expr, gaze: Vec2) {
        if self.glance.is_some() {
            *e = Expr {
                gaze,
                tilt: -gaze.x * 2.2,
                gape: 0.14,
                round: 0.84,
                smile: 0.20,
                wide: 0.44,
                shine: 0.35,
                brow: Vec4::new(-0.18, 0.04, -0.14, 0.025),
                ..Expr::REST
            };
        }
        let k = self.settle;
        if k > 0. {
            let doze =
                Expr { open: Vec2::ZERO, tilt: 0.065, blush: 0.86, smile: 0.96, wide: 0.89, wave: 0., ..Expr::REST };
            *e = e.lerp(&doze, smooth(0., 0.55, k));
        }
    }

    pub fn arm(&self, rest: Vec3, side: f32, turn: Quat) -> Option<Hand> {
        let ext = self.hands;
        if ext == 0. {
            return None;
        }
        let palm = turn * Vec3::new(0.57 * side, -0.025, 1.18);
        let elbow = turn * Vec3::new(1.02 * side, 0.06, 0.92);
        Some(Hand { at: rest.lerp(palm, ext), via: Some(rest.lerp(elbow, ext)), grip: 0.12, ext })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const DT: f32 = 0.05;

    fn run(w: &mut Weather, t: f32) -> u32 {
        let mut cues = 0;
        for _ in 0..(t / DT).round() as usize {
            cues |= w.step(DT, 0., true, true);
            for v in [w.rain, w.wet, w.cover, w.mist] {
                assert!((0.0..=1.).contains(&v));
            }
        }
        cues
    }

    #[test]
    fn an_owl_invitation_brings_rain_without_changing_the_preference() {
        for reduced in [true, false] {
            for mode in [0,1,2] {
                let mut w = Weather::new(reduced);
                w.select(mode, 0.5);
                let saved = w.mode;
                assert!(!w.raining());
                w.shelter(0.5);
                run(&mut w, DT);
                assert!(w.mist < 0.02);
                run(&mut w, 5.3);
                assert!(w.raining() && !w.sleeve);
                run(&mut w, 32.);
                assert_eq!((w.cover, w.rain), (1., 1.));
                run(&mut w, 74.);
                assert!(w.mode == saved);
                assert_eq!(w.raining(), mode == 2);
                if mode != 2 { assert_eq!((w.cover, w.rain), (0.,0.)); }
            }
        }
    }

    #[test]
    fn showers_begin_dry_and_pass_after_three_to_eight_minutes() {
        let mut w = Weather::new(false);
        w.select(1, 0.);
        run(&mut w, 80.);
        assert_eq!((w.rain, w.wet, w.cover), (0., 0., 0.));
        for _ in 0..5 {
            while w.phase == Phase::Clear {
                run(&mut w, 1.);
            }
            assert!(w.opening());
            run(&mut w, 170.);
            assert!(w.rain > 0. && w.cover == 1.);
            run(&mut w, 311.);
            assert_eq!(w.rain, 0.);
            run(&mut w, 23.);
            assert!(w.phase == Phase::Clear);
        }
    }

    #[test]
    fn steady_rain_is_indefinite_and_dries_in_stages() {
        let mut w = Weather::new(false);
        w.select(2, 0.);
        run(&mut w, 1.);
        assert!(w.rain > 0. && w.cover == 0.);
        let cues = run(&mut w, 20.);
        assert_ne!(cues & sound::SLEEVE, 0);
        assert_ne!(cues & sound::SIGH, 0);
        run(&mut w, 14_400.);
        assert_eq!((w.rain, w.wet, w.cover), (1., 1., 1.));
        w.select(0, 0.);
        run(&mut w, 30.);
        assert!(w.rain > 0. && w.rain < 0.4 && w.wet > 0.95);
        run(&mut w, 19.);
        assert_eq!((w.rain, w.cover), (0., 1.));
        run(&mut w, 20.);
        assert!(w.cover == 0. && w.wet > 0.8);
        run(&mut w, 245.);
        assert_eq!(w.wet, 0.);
    }

    #[test]
    fn camper_is_reserved_once_and_guests_keep_the_spirits_attention() {
        let mut w = Weather::new(false);
        w.select(2, 0.);
        let mut cues = 0;
        for _ in 0..140 {
            cues |= w.step(DT, 0., false, false);
            assert!(w.glance.is_none());
        }
        cues |= run(&mut w, 3.);
        assert!(w.setup() && !w.sleeve);
        for _ in 0..1500 {
            cues |= w.step(DT, 0., false, true);
            assert!(w.glance.is_none() && w.settle == 0. && w.hands == 0.);
        }
        assert_eq!(cues & (sound::SLEEVE | sound::SIGH), 0);
        assert_eq!(w.cover, 1.);
    }

    #[test]
    fn choosing_clear_mid_reach_does_not_cut_off_the_arm() {
        let mut w = Weather::new(false);
        w.select(2, 0.);
        run(&mut w, 7.);
        assert!(w.setup() && w.sleeve);
        w.select(0, 0.);
        run(&mut w, 3.);
        assert!(w.setup() && w.sleeve && w.cover > 0.);
        run(&mut w, 66.);
        assert_eq!((w.cover, w.rain), (0., 0.));
    }

    #[test]
    fn changing_preference_under_the_fly_keeps_accumulated_water() {
        let mut w = Weather::new(false);
        w.select(2, 0.);
        run(&mut w, 11.);
        let start = w.cover;
        assert!(start > 0. && start < 1.);
        w.select(0, 0.);
        run(&mut w, 1.);
        assert!(w.cover > start);
        run(&mut w, 5.);
        assert_eq!(w.cover, 1.);
        let before = w.wet;
        w.select(2, 0.);
        run(&mut w, 1.);
        assert!(w.wet >= before && w.cover == 1.);
        w.select(1, 0.);
        run(&mut w, 480.);
        assert_eq!(w.rain, 0.);
    }

    #[test]
    fn reduced_motion_prevents_automatic_rain_and_extra_acting() {
        let mut w = Weather::new(true);
        w.select(1, 0.);
        run(&mut w, 720.);
        assert_eq!(w.rain, 0.);
        w.select(2, 0.);
        for _ in 0..2000 {
            assert_eq!(w.step(DT, 0., true, true), 0);
            assert!(!w.setup() && w.glance.is_none() && w.settle == 0. && w.hands == 0.);
        }
        assert_eq!(w.rain, 1.);
    }
}
