//! Moves everything on by one frame: the spirit's body, face and arms, the toss, and every piece of food.

use glam::{Mat3, Mat4, Quat, Vec2, Vec3, Vec4};

use crate::face::Mood;
use crate::guest::{Guest, Look};
use crate::{bez, ease_io, ease_out, egg_landing, smooth, sound, APhase, App, FState};
use crate::{CARRY_T, CHEW_T, FEED_T, HANDLE, PAN_IMPACT, PI, REACH_T, RETRACT_T, TAU, WINDUP};

/// What his mouth is busy with.
struct Bite {
    /// Seconds since the chomp.
    age: f32,
    /// How far each chew opens it.
    jaw: f32,
    chomp: f32,
    gulp: f32,
}

impl App {
    pub(super) fn update(&mut self, dt: f32) {
        self.daylight.step(dt);
        let previous_toss_time = self.clock - self.saute_t;
        self.clock += dt;
        self.time += if self.reduced { dt * 0.35 } else { dt };
        self.step_visit(dt);
        let free = self.visit.is_none() && !self.snack_on && !self.refill_on && self.after_flip.is_none()
            && self.clock - self.saute_t > self.toss_dur + 2. && self.pointers.is_empty();
        let camper_free = !self.camper.is_empty() && self.visit.is_none();
        self.pending_sounds |= self.weather.step(dt, self.theta, free, camper_free);
        self.pending_sounds |= self.rain.step(dt, &mut self.weather, &self.nodes, free);
        self.step_beds(dt);
        self.turn_head(dt);
        let bite = self.step_flare();
        self.step_body(dt, &bite);
        self.step_eyes(dt);
        self.place_face();
        let mouth = self.mouth_world();
        self.step_snack();
        let look = self.step_mood();
        self.step_expression(dt, &bite, look, free);
        self.step_bite(&bite, mouth);
        self.step_fire();
        self.step_pan(dt, previous_toss_time);
        self.step_arms(mouth);
        self.step_particles(dt);
        self.shells.clear();
        for k in 0..self.food.len() {
            self.step_food(k, mouth);
        }
        self.step_refill();
        self.settle(dt);
    }

    /// The logs burning down, and whatever the camper adds to them.
    fn step_beds(&mut self, dt: f32) {
        let gift = self.visit.as_ref().and_then(Guest::firewood);
        for (i, bed) in self.beds.iter_mut().enumerate() {
            let visit = gift.filter(|v| v.slot == i);
            if visit.is_none() && bed.split.is_none() { continue; }
            if let Some(hit) = bed.update(dt, visit, &mut self.nodes, &self.timber) {
                if hit.audible { self.pending_sounds |= sound::CHARCOAL; }
                if !self.reduced {
                    // Only the outside pieces kick up ash. Send it along
                    // the ground, clear of the face from either side.
                    if hit.at.x.abs() > 0.68 {
                        let out = Vec3::X * hit.at.x.signum();
                        self.dust.fling(hit.at, out * 0.85, 2, 0.28);
                    }
                    self.fx.sparks(hit.at, 3, 0.88);
                }
            }
            let n = &self.nodes[bed.node];
            let axis = n.r * Vec3::X * (1.78 * n.s.x);
            let (a, b) = (n.t - axis, n.t + axis);
            self.logs[i] = Vec4::new(a.x, a.z, b.x, b.z);
            self.log_r[i] = 0.36 * n.s.z * (1. - bed.collapse) * (1. - smooth(-0.20, 0.30, n.t.y));
        }
    }

    fn turn_head(&mut self, dt: f32) {
        let theta = self.angles().x;

        // he follows you round the fire, a beat late, and turns toward whatever is going on
        let reply = self.visit.as_ref().and_then(Guest::firefly);
        let toast = self.visit.as_ref().and_then(Guest::toast);
        let aside = self.visit.as_ref().map_or(0.0, |v| {
            let side = reply.map_or(theta.cos(), |r| r.focus().normalize().dot(self.face.r));
            let side = v.owl().map_or(side, |v| v.right().dot(self.face.r));
            let side = v.pets().map_or(side, |v| v.right().dot(self.face.r));
            let side = v.fish().map_or(side, |v| (v.draw().with_y(0.0) * 0.8).clamp_length_max(1.0).dot(self.face.r));
            0.30 * v.turn() * toast.map_or(side, |v| v.right().dot(self.face.r))
        });
        let away = theta + aside - self.head;
        self.head += away * (1.0 - (-3.2 * dt).exp());
        self.head = self.head.clamp(theta - 0.55, theta + 0.55);
    }

    /// How hard he is roaring at a thief.
    fn blast(&self) -> f32 {
        self.visit.as_ref().and_then(Guest::thief).map_or(0.0, |v| v.blast())
    }

    fn step_flare(&mut self) -> Bite {
        let t = self.clock;
        // The tap starts the flare and the toss together.
        let tf = t - self.saute_t;
        self.flare = if (0.0..1.6).contains(&tf) { (tf / 1.6 * PI).sin() * (1.0 - tf / 1.6 * 0.4) } else { 0.0 };

        // snack choreography that drives the body: CHOMP, big chews, a gulp
        let ct = t - self.chomp_t;
        let fish = self.visit.as_ref().and_then(Guest::fish).map_or(0.0, |v| v.flare());
        let snack_active = self.snack_on && self.chomp_t > self.saute_t;
        let jaw = if snack_active && ct > 0.14 && ct < CHEW_T - 0.5 { ((ct - 0.14) * TAU * 1.9).sin().max(0.0).powf(0.7) } else { 0.0 };
        let chomp_imp = if snack_active && ct < 0.25 { 1.0 - ct / 0.25 } else { 0.0 };
        let gulp = if snack_active && ct > CHEW_T - 0.5 && ct < CHEW_T { ((ct - (CHEW_T - 0.5)) / 0.5 * PI).sin() } else { 0.0 };
        let blast = self.blast();
        self.flare = self.flare.max(blast).max(0.62 * fish).max(0.22 * jaw).max(0.7 * chomp_imp).max(gulp).max(0.75 * self.expr.heat);
        Bite { age: ct, jaw, chomp: chomp_imp, gulp }
    }

    fn step_body(&mut self, dt: f32, bite: &Bite) {
        let (t, tt) = (self.clock, self.time);
        let gift = self.visit.as_ref().and_then(Guest::firewood);
        let reply = self.visit.as_ref().and_then(Guest::firefly);
        let toast = self.visit.as_ref().and_then(Guest::toast);
        let owl = self.visit.as_ref().and_then(Guest::owl);
        // breathing (+ dizzy wobble, chewing, and a lean toward whichever hand is busy)
        let br = (tt * 2.1).sin();
        let root = self.i_root;
        let wob = (tt * 4.4).sin() * self.dizzy_amt;
        let lean_goal = self
            .arms
            .iter()
            .filter(|a| matches!(a.phase, APhase::Reach | APhase::Wait | APhase::Carry))
            .map(|a| Vec3::new(a.side * 0.05, 0.03, 0.05))
            .fold(Vec3::ZERO, |a, b| a + b)
            + reply.map_or(Vec3::ZERO, |v| v.lean())
            + toast.map_or(Vec3::ZERO, |v| v.lean())
            + owl.map_or(Vec3::ZERO, |v| v.lean())
            + self.visit.as_ref().and_then(Guest::fish).map_or(Vec3::ZERO, |v| v.lean())
            + self.mender.map_or(Vec3::ZERO, |a| self.face.r * self.arms[a].side * 0.16 * self.arms[a].ext);
        let lean_goal = lean_goal - Vec3::Y * 0.084 * self.weather.settle;
        self.lean = self.lean.lerp(lean_goal, 1.0 - 0.02f32.powf(dt));
        self.nodes[root].t = self.nodes[root].bt
            + Vec3::Y * (0.018 * br + self.flare * 0.04)
            + Vec3::X * (0.03 * (t * 2.3).sin() * self.dizzy_amt)
            + self.lean + gift.map_or(Vec3::ZERO, |v| v.lean() + v.peek(self.angles()));
        // squash and stretch on a spring, kicked by every change of expression
        {
            let (x, v) = self.pop;
            let v = (v - x * 210.0 * dt) * (-9.0 * dt).exp();
            self.pop = ((x + v * dt).clamp(-0.20, 0.20), v);
        }
        // he crouches with the pan as it dips, then shoves it up
        let shove = {
            let su = (t - self.saute_t) / self.toss_dur;
            if (0.0..WINDUP).contains(&su) { -0.13 * (PI * su / WINDUP).sin() } else if (WINDUP..0.42).contains(&su) { 0.13 * (PI * (su - WINDUP) / (0.42 - WINDUP)).sin() } else { 0.0 }
        };
        let y = self.pop.0 + shove;
        let bb = self.i_body;
        let bs = self.nodes[bb].bs;
        self.nodes[bb].s = bs
            * Vec3::new(
                1.0 - 0.012 * br + 0.02 * self.flare + 0.030 * wob + 0.05 * bite.jaw + 0.07 * bite.chomp - 0.03 * bite.gulp - 0.55 * y,
                1.0 + 0.030 * br + 0.04 * self.flare - 0.030 * wob - 0.07 * bite.jaw - 0.11 * bite.chomp + 0.08 * bite.gulp + y,
                1.0 - 0.010 * br - 0.30 * y,
            );
        if let Some(v) = gift {
            self.nodes[bb].s *= v.scale();
        }
        self.burn = (self.burn + dt / 70.0).min(1.0);
    }

    /// Blinks, glances and mumbling.
    fn step_eyes(&mut self, dt: f32) {
        let t = self.clock;
        let gift = self.visit.as_ref().and_then(Guest::firewood);
        let reply = self.visit.as_ref().and_then(Guest::firefly);
        let toast = self.visit.as_ref().and_then(Guest::toast);
        let owl = self.visit.as_ref().and_then(Guest::owl);
        // blinks (sometimes twice)
        if t > self.next_blink && self.blink_t < 0.0 {
            self.blink_t = 0.0;
            self.double_blink = self.rng.next() < 0.3;
        }
        self.lid = 1.0;
        if self.blink_t >= 0.0 {
            self.blink_t += dt;
            let dur = 0.17;
            let total = if self.double_blink { 0.48 } else { dur };
            let local = if self.double_blink && self.blink_t > 0.31 { self.blink_t - 0.31 } else { self.blink_t };
            if local < dur {
                self.lid = ((local / dur) * PI).cos().abs();
            }
            if self.blink_t > total {
                self.blink_t = -1.0;
                self.next_blink = t + self.rng.range(2.2, 5.5);
            }
        }

        // gaze: follows the pointer when it moves, otherwise glances about (the default look is off to the left)
        if t - self.pointer_seen < 2.5 {
            self.gaze_target = Vec2::new(self.pointer_ndc.x * 0.044, self.pointer_ndc.y * 0.046);
        } else if t > self.next_glance {
            // mostly at you, often up at the pan
            let opts = [(0.0, 0.0), (0.0, 0.0), (-0.022, 0.046), (0.024, 0.046), (0.036, 0.004), (-0.036, 0.006), (0.018, -0.024)];
            let o = opts[(self.rng.next() * opts.len() as f32) as usize % opts.len()];
            self.gaze_target = Vec2::new(o.0, o.1);
            self.next_glance = t + self.rng.range(1.1, 2.8);
        }
        let g = 1.0 - 0.0015f32.powf(dt);
        self.gaze = self.gaze.lerp(self.gaze_target, g);

        // mumbling (the mouth wobbles as if grumbling to itself)
        if t > self.next_mumble && t - self.mumble_t > 1.4 {
            self.mumble_t = t;
            self.next_mumble = t + self.rng.range(4.0, 9.0);
        }
        let mk = t - self.mumble_t;
        self.mumble = if (0.0..1.3).contains(&mk) { (mk / 1.3 * PI).sin() } else { 0.0 };
        if let Some(reply) = reply {
            self.lid = reply.lid();
            self.mumble = 0.0;
        }
        if let Some(v) = gift {
            self.lid = v.lid();
            self.mumble = 0.;
        }
        if let Some(v) = toast {
            self.lid = self.lid.min(v.lid());
            self.mumble = 0.;
        }
        if let Some(v) = self.visit.as_ref().and_then(Guest::fish) {
            self.lid = v.lid();
            self.mumble = 0.;
        }
        if let Some(v) = owl {
            self.lid *= 1. - v.rest();
            self.mumble = 0.;
        }
        self.mumble_phase += dt * (1.2 + 9.0 * self.mumble + 4.0 * self.expr.wave);
    }

    /// Faces for a snack.
    fn step_snack(&mut self) {
        let t = self.clock;
        if !self.snack_on { return; }
        let busy = self.arms.iter().any(|a| matches!(a.phase, APhase::Reach | APhase::Wait | APhase::Carry | APhase::Feed));
        if self.chomp_t > self.saute_t {
            if t >= self.chew_until {
                self.snack_on = false;
                self.set_mood(Mood::Happy);
                self.next_expr = t + 1.8;
            } else if self.mood != Mood::Chew {
                self.set_mood(Mood::Chew);
            }
        } else if busy && self.mood != Mood::Gobble {
            self.set_mood(Mood::Gobble);
        }
    }

    /// Faces for a visitor or a toss, and idle moods in between. Returns what the visitor has him looking at.
    fn step_mood(&mut self) -> Option<Look> {
        let t = self.clock;
        let mut look = None;
        if let Some(v) = &self.visit {
            if t - self.saute_t > self.toss_dur {
                let (mood, at) = v.mind();
                look = Some(at);
                self.after_flip = None;
                self.next_expr = t + 0.6;
                if mood != self.mood {
                    self.set_mood(mood);
                }
            }
        }
        if t > self.next_expr && !self.snack_on && !self.refill_on {
            let (kind, dur) = match self.after_flip.take() {
                Some(next) => next,
                None => {
                    let r = self.rng.next();
                    let next = [(0.40, Mood::Content), (0.60, Mood::Hungry), (0.76, Mood::Smug), (0.88, Mood::Happy), (1.01, Mood::Sleepy)]
                        .into_iter()
                        .find(|&(p, _)| r < p)
                        .map_or(Mood::Content, |(_, m)| m);
                    let next = if next == self.mood { Mood::Content } else { next };
                    (next, if next == Mood::Sleepy { self.rng.range(4.5, 6.5) } else { self.rng.range(2.4, 4.4) })
                }
            };
            self.set_mood(kind);
            self.next_expr = t + dur;
        }
        if self.mood == Mood::Effort && self.tossing && t - self.saute_t > WINDUP * self.toss_dur + 0.05 {
            self.set_mood(Mood::Surprised);
        }
        look
    }

    /// Ease the drawn face toward the mood's, with the gaze on whatever matters.
    fn step_expression(&mut self, dt: f32, bite: &Bite, look: Option<Look>, free: bool) {
        let t = self.clock;
        let mut goal = self.expr_goal;
        match self.mood {
            Mood::Confused => {
                // pupils dart from side to side
                if t > self.dart_t {
                    self.dart_side = -self.dart_side;
                    self.dart_t = t + self.rng.range(0.55, 1.2);
                }
                goal.gaze = Vec2::new(0.034 * self.dart_side, 0.024);
            }
            Mood::Dizzy => goal.tilt = 0.20 * (t * 2.3).sin(),
            Mood::Sleepy => goal.tilt += 0.05 * (t * 1.1).sin(),
            Mood::Gobble => {
                // locked on the food as the hand brings it in
                if let Some(p) = self.tracked_food() {
                    goal.gaze = self.gaze_at(p);
                }
            }
            Mood::Surprised => {
                // his head follows whatever is highest in the air
                let top = self.food.iter().map(|f| self.nodes[f.node].world.w_axis.truncate()).max_by(|a, b| a.y.total_cmp(&b.y));
                if let Some(p) = top {
                    goal.gaze = self.gaze_at(p);
                }
            }
            Mood::Content => goal.gaze = self.gaze,
            _ => {}
        }
        if look.is_some() {
            goal.heat *= 0.45 + 0.55 * self.blast();               // a stone is heavy, but it isn't a flip
        }
        match look {
            Some(Look::At(p)) => goal.gaze = self.gaze_at(p),
            Some(Look::You) if self.mood == Mood::Deadpan => goal.gaze = Vec2::ZERO,
            _ => {}
        }
        if let Some(v) = self.visit.as_ref().and_then(Guest::firewood).filter(|_| look.is_some()) {
            v.expression(&mut goal);
        }
        if let Some(v) = self.visit.as_ref().and_then(Guest::toast).filter(|_| look.is_some()) {
            v.expression(&mut goal);
        }
        if let Some(v) = self.visit.as_ref().and_then(Guest::fish).filter(|_| look.is_some()) {
            v.expression(&mut goal);
        }
        if free && (self.weather.glance.is_some() || self.weather.settle > 0.) {
            let gaze = self.weather.glance.map_or(Vec2::ZERO, |p| self.gaze_at(p));
            self.weather.expression(&mut goal, gaze);
            self.mumble = 0.;
        }
        // two drawings from one expression to the next, no more
        let k = 1.0 - 0.0002f32.powf(dt);
        self.expr = self.expr.lerp(&goal, k);
        // the comic eyes don't melt: they're either on the cel or not
        for (now, want) in [(&mut self.expr.arc, goal.arc), (&mut self.expr.spiral, goal.spiral), (&mut self.expr.shock, goal.shock), (&mut self.expr.squeeze, goal.squeeze)] {
            *now = want;
        }
        if self.mood == Mood::Chew {
            // big, readable chews: the mouthful rolls from cheek to cheek
            let roll = (bite.age * TAU * 0.95).sin();
            self.expr.gape = 0.03 + 0.55 * bite.jaw;
            self.expr.wide = 0.62 + 0.24 * bite.jaw;
            self.expr.skew = 0.8 * roll;
            self.expr.puff = Vec2::new(0.55 - 0.45 * roll, 0.55 + 0.45 * roll) * (1.0 - 0.35 * bite.jaw);
        }
        self.dizzy_amt += (self.expr.spiral - self.dizzy_amt) * k;
        self.spin += dt * 7.0 * (0.3 + self.dizzy_amt);
        // the features slide a little the way he looks, as if the head turned
        self.face_off = Vec2::new(0.025 * (t * 2.3 + 1.2).sin(), 0.012 * (t * 4.6).sin()) * self.dizzy_amt + self.expr.gaze * Vec2::new(0.75, 0.55) + Vec2::new(0.0, -0.016 * bite.jaw);
    }

    /// Crumbs as he chews, sparks as he swallows.
    fn step_bite(&mut self, bite: &Bite, mouth: Vec3) {
        if bite.jaw >= 0.85 && self.last_jaw < 0.85 {
            self.fx.crumbs(mouth + self.face.f * 0.06, self.face.f, 6);
        }
        self.last_jaw = bite.jaw;
        if bite.gulp > 0.0 && !self.gulp_fired {
            self.gulp_fired = true;
            self.pending_sounds |= sound::GULP;
            let top = self.nodes[self.i_body].world.transform_point3(Vec3::ZERO) + self.face.f * 0.7 + Vec3::Y * 0.30;
            self.fx.sparks(top, 18, 1.6);
        }
    }

    fn step_fire(&mut self) {
        let tt = self.time;
        // fire never keeps time: slow gusts, a flutter a few times a second, and a shiver on top
        let wander = |f: f32, g: f32| (tt * f + 1.9 * (tt * g + f).sin()).sin();
        self.gust = 1.0 + 0.13 * wander(1.7, 0.61) + 0.09 * wander(5.3, 1.9);
        self.flicker = 1.0 + 0.55 * (self.gust - 1.0) + 0.055 * wander(14.9, 4.1) + 0.035 * wander(31.0, 9.7) + 0.5 * self.flare;

        if let Some(v) = self.visit.as_ref().and_then(Guest::firewood) {
            self.gust *= v.gust();
            self.flicker *= v.brightness();
        }

        if let Some(v) = self.visit.as_ref().and_then(Guest::owl) {
            self.gust *= 1. + 0.52 * v.wind() - 0.38 * v.sputter() - 0.36 * v.shelter();
            self.flicker *= 1. - 0.30 * v.sputter();
        }

        // fat on the fire, and then a faceful of pond
        if let Some(v) = self.visit.as_ref().and_then(Guest::fish) {
            self.gust *= 1. + 0.34 * v.flare() - 0.50 * v.sputter();
            self.flicker *= 1. - 0.34 * v.sputter();
        }
    }

    /// The toss. Every flip rolls its own strength, timing and flights.
    fn step_pan(&mut self, dt: f32, previous_toss_time: f32) {
        let (t, tt) = (self.clock, self.time);
        let tf = t - self.saute_t;
        self.pending_sounds |= sound::pan(previous_toss_time, tf, self.toss_dur);
        let su = tf / self.toss_dur;
        self.tossing = (0.0..1.0).contains(&su);
        let hit = tf - self.toss_dur * PAN_IMPACT;
        self.bang = if (0.0..1.3).contains(&hit) { (1.0 - hit / 1.3).powi(2) } else { 0.0 };
        self.boost = if (0.8..2.6).contains(&su) { 1.0 - (su - 0.8) / 1.8 } else { 0.0 };
        let pan = self.i_pan;
        let handle = HANDLE;
        let axis = Vec3::new(0.34, 0.0, 0.94);
        {
            let (lift, tilt, push) = (self.toss_lift, self.toss_tilt, self.toss_push);
            let n = &mut self.nodes[pan];
            if self.tossing {
                // a dip to wind up, then the snap
                let dip = if su < WINDUP { (PI * su / WINDUP).sin() * 0.075 } else { 0.0 };
                let su = ((su - WINDUP) / (1.0 - WINDUP)).max(0.0);
                let damp = 1.0 - su;
                n.t = n.bt - Vec3::Y * dip - handle * push * (TAU * su).sin() * damp + Vec3::Y * lift * (PI * su).sin() * (1.0 - 0.3 * su);
                n.r = Quat::from_axis_angle(axis, tilt * (TAU * su).sin() * damp) * n.br;
            } else {
                n.t = n.bt;
                n.r = n.br;
            }
            // each footfall rattles it on its perch
            let (q, a) = (t - self.quake.0, self.quake.1);
            if (0.0..0.9).contains(&q) {
                let k = a * (-6.5 * q).exp();
                n.t.y += 0.050 * k * (q * 34.0).sin().abs();
                n.r *= Quat::from_axis_angle(axis, 0.034 * k * (q * 29.0).sin()) * Quat::from_axis_angle(handle, 0.026 * k * (q * 37.0).sin());
            }
            if let Some(Guest::Fish(v)) = &mut self.visit {
                let tip = v.rock();
                let n = &mut self.nodes[pan];
                if tip != Vec3::ZERO {
                    n.r = Quat::from_axis_angle(Vec3::Y.cross(tip).normalize(), tip.length()) * n.r;
                }
                v.pan = Mat4::from_rotation_translation(n.r, n.t) * Mat4::from_rotation_translation(n.br, n.bt).inverse();
            }
        }
        {
            // yolks lag behind the iron, then wobble to rest
            let was = self.nodes[pan].world.w_axis.truncate();
            let v = (self.nodes[pan].t - was) / dt;
            let push = (v - self.pan_v).clamp_length_max(6.0);
            self.pan_v = v;
            let on = self.nodes[self.i_pan].r * Vec3::X;
            for (k, spring) in self.wob.iter_mut().enumerate() {
                let (x, vel) = *spring;
                let idle = Vec2::new((tt * 5.1 + k as f32 * 2.0).sin(), (tt * 4.3 + k as f32).cos()) * 0.10;
                let kick = Vec2::new(push.x + on.y * 1.2, push.z + push.y * 0.35 * if k == 1 { -1.0 } else { 1.0 }) * -0.16;
                let vel = (vel + kick + (idle - x * 260.0) * dt) * (-5.5 * dt).exp();
                *spring = ((x + vel * dt).clamp_length_max(0.055), vel);
            }
        }
    }

    /// Advance both flame arms through reach -> grab -> carry -> feed -> retract.
    fn step_arms(&mut self, mouth: Vec3) {
        let t = self.clock;
        let body_c = self.nodes[self.i_body].world.transform_point3(Vec3::ZERO);
        let squash = self.nodes[self.i_body].s / self.nodes[self.i_body].bs;
        let front = self.face.f;
        let turn = Quat::from_rotation_y(self.head);
        for a in 0..2 {
            let other = self.arms[1 - a].phase;
            let other_has_item = self.arms[1 - a].item.is_some();
            let side = self.arms[a].side;
            // rooted well inside him, so there is no seam where the arm leaves his side
            let shoulder = body_c + turn * (Vec3::new(side * 0.84, -0.12, 0.20) * squash);
            let rest = body_c + turn * (Vec3::new(side * 0.92, -0.05, 0.34) * squash);
            // he is fed from the side: the hand stops short of the corner of his mouth
            let beside = mouth + front * 0.10 + turn * Vec3::new(side * 0.52, -0.08, 0.0);
            let gift = self.visit.as_ref().and_then(Guest::firewood);
            let mend = if let Some(v) = gift {
                v.arm(side, rest, turn)
            } else if self.visit.is_none() && self.weather.hands > 0. {
                self.weather.arm(rest, side, turn)
            } else if self.mender == Some(a) {
                self.visit.as_ref().and_then(|v| v.hand(rest))
            } else { None };
            let item = self.arms[a].item;
            let held = item.map(|k| self.food[k].state == FState::Held).unwrap_or(false);
            let catch = item.map(|k| turn * self.food[k].catch_pt).unwrap_or(rest);
            let arm = &mut self.arms[a];
            let u = ((t - arm.t0) / arm.dur).clamp(0.0, 1.0);
            match arm.phase {
                APhase::Rest if mend.is_some() => {
                    if let Some(m) = &mend {
                        (arm.hand, arm.ext, arm.grip) = (m.at, m.ext, m.grip);
                    }
                }
                APhase::Rest => {
                    arm.hand = rest;
                    arm.ext = 0.0;
                    arm.grip = 0.0;
                    if item.is_some() && t >= arm.reach_at {
                        arm.go(APhase::Reach, t, REACH_T, catch);
                    }
                }
                APhase::Reach => {
                    arm.hand = arm.from.lerp(catch, ease_out(u));
                    arm.ext = smooth(0.0, 0.35, u);
                    arm.grip = 0.0;
                    if u >= 1.0 && held {
                        let to = arm.to;
                        arm.go(APhase::Wait, t, 1.0, to);
                    }
                }
                APhase::Wait => {
                    arm.hand = catch + Vec3::Y * 0.015 * ((t - arm.t0) * 9.0).sin();
                    arm.ext = 1.0;
                    arm.grip = ((t - arm.t0) / 0.14).min(1.0);
                    let mouth_busy = matches!(other, APhase::Carry | APhase::Feed) || (a == 1 && other == APhase::Wait);
                    if t - arm.t0 > 0.18 && !mouth_busy {
                        arm.go(APhase::Carry, t, CARRY_T, beside);
                    }
                }
                APhase::Carry => {
                    arm.hand = arm.from.lerp(arm.to, ease_io(u)) + turn * Vec3::new(side * 0.14, -0.20, 0.06) * (PI * u).sin();   // down and round, clear of his eyes
                    arm.ext = 1.0;
                    arm.grip = 1.0;
                    if u >= 1.0 {
                        arm.go(APhase::Feed, t, FEED_T, beside.lerp(mouth, 0.22));
                    }
                }
                APhase::Feed => {
                    arm.hand = arm.from.lerp(arm.to, ease_io(u));
                    arm.ext = 1.0;
                    arm.grip = 1.0;
                    if u >= 1.0 {
                        if let Some(k) = item {
                            self.food[k].state = FState::Eaten;
                            self.pending_sounds |= sound::CRUNCH;
                        }
                        self.last_eat = t;
                        arm.item = None;
                        arm.go(APhase::Retract, t, RETRACT_T, rest);
                        if !other_has_item {
                            // CHOMP
                            self.chomp_t = t;
                            self.chew_until = t + CHEW_T;
                            self.pop.1 -= 2.6;
                            self.fx.crumbs(mouth + front * 0.06, front, 10);
                            self.fx.sparks(mouth + front * 0.05, 10, 1.1);
                        }
                    }
                }
                APhase::Retract => {
                    arm.hand = arm.from.lerp(rest, ease_io(u));
                    arm.ext = 1.0 - smooth(0.45, 1.0, u);
                    arm.grip = 0.0;
                    if u >= 1.0 {
                        arm.phase = APhase::Rest;
                    }
                }
            }
            // Pose for the shader: shoulder, elbow, hand, plus a frame for the fingers. As the hand comes in to feed
            // him the elbow swings out and down, so the arm hooks round his cheek and never crosses his face.
            arm.s = shoulder;
            let out = (turn.inverse() * (arm.hand - body_c)).x * side;
            let hook = 1.0 - smooth(0.70, 1.30, out);
            let reach = arm.hand.distance(shoulder);
            arm.c = (shoulder + arm.hand) * 0.5 + turn * Vec3::new(side * (0.30 + 0.62 * hook), 0.16 - 0.34 * hook, 0.08 + 0.16 * hook)
                + Vec3::Y * 0.42 * smooth(1.0, 2.3, reach);   // a long reach arches over what's in the way
            if let Some(via) = mend.and_then(|m| m.via) {
                arm.c = via * 2.0 - (shoulder + arm.hand) * 0.5;
            }
            let fore = (arm.hand - bez(arm.s, arm.c, arm.hand, 0.8)).normalize_or(turn * Vec3::new(side, 0.0, 0.0));
            arm.d = fore;
            arm.p = fore.cross(Vec3::Y).normalize_or(Vec3::Z);
            arm.q = arm.p.cross(fore).normalize_or(Vec3::Y);
            if let Some(v) = gift {
                (arm.d, arm.p) = v.fingers(side);
                arm.q = arm.p.cross(arm.d).normalize_or(Vec3::Z);
            } else if self.mender == Some(a) {
                if let Some(Guest::Firefly(v)) = &self.visit {
                    (arm.d, arm.p) = v.fingers();
                } else if let Some(Guest::Owl(v)) = &self.visit {
                    arm.d = Vec3::Y + 0.34 * v.right();
                    arm.p = v.right();
                    arm.q = arm.p.cross(arm.d);
                } else if let Some(Guest::Toast(v)) = &self.visit {
                    arm.d = v.fingers();
                    arm.p = v.right();
                    arm.q = arm.p.cross(arm.d);
                }
            }
        }
    }

    /// World position + rotation (+ scale factor) of a piece held by a flame hand.
    fn held_pose(&self, k: usize, mouth: Vec3) -> (Vec3, Quat, f32) {
        let f = &self.food[k];
        let arm = &self.arms[f.arm];
        // turned end-on to the mouth, so it goes in from the side where the hand is
        let x = (mouth - self.face.f * 0.10 - arm.hand).normalize_or(-self.face.f);
        let y = (Vec3::Y - x * Vec3::Y.dot(x)).normalize_or(self.face.u);
        // either end will do, so it takes whichever is the shorter turn and never swings up past his eye
        let end = if (f.hold_rot * Vec3::X).dot(self.face.r) * arm.side > 0.0 { -x } else { x };
        let feed_rot = Quat::from_mat3(&Mat3::from_cols(end, y, end.cross(y)));
        let u = ((self.clock - arm.t0) / arm.dur).clamp(0.0, 1.0);
        let open = arm.hand + arm.d * 0.17 + Vec3::Y * 0.02;
        let offered = arm.hand + x * 0.20 + Vec3::Y * 0.02;
        match arm.phase {
            APhase::Carry => (open.lerp(offered, ease_io(u)), f.hold_rot.slerp(feed_rot, ease_io(u)), 1.0 - 0.18 * u),
            APhase::Feed => (offered.lerp(mouth + x * 0.12, ease_io(u)), feed_rot, 0.82 * (1.0 - 0.85 * u * u * u)),
            _ => (open, f.hold_rot, 1.0),
        }
    }

    /// Sparks and dust, and the light in his hands.
    fn step_particles(&mut self, dt: f32) {
        self.fx.update(dt);
        self.dust.update(dt);
        let strength = if matches!(self.visit, Some(Guest::Firefly(_))) { 0.23 } else { 0.85 };
        self.hand_light = if let Some(v) = self.visit.as_ref().and_then(Guest::firewood) {
            self.arms[0].hand.lerp(self.arms[1].hand, 0.5).extend(v.warmth() * 0.53)
        } else {
            self.mender.map_or(Vec4::ZERO, |a| self.arms[a].hand.extend(strength * self.arms[a].ext * self.flicker.clamp(0.8, 1.3)))
        };
    }

    /// One piece of food: in the pan, flying to a hand, held, eaten, or falling from the sky.
    fn step_food(&mut self, k: usize, mouth: Vec3) {
        let t = self.clock;
        let pan = &self.nodes[self.i_pan];
        let pan_w = Mat4::from_scale_rotation_translation(pan.s, pan.r, pan.t);
        let pan_r = pan.r;
        let f = self.food[k];
        let ni = f.node;
        let (bt, br, bs) = (self.nodes[ni].bt, self.nodes[ni].br, self.nodes[ni].bs);
        let kk = f.toss_progress(t, self.saute_t);
        let mut world: Option<(Vec3, Quat, Vec3)> = None;
        match f.state {
            FState::Eaten => {
                let n = &mut self.nodes[ni];
                n.t = bt;
                n.r = br;
                n.s = Vec3::ZERO;
            }
            FState::Held => {
                let (p, r, sc) = self.held_pose(k, mouth);
                world = Some((p, r, bs * sc));
            }
            FState::Taken => {
                if let Some(s) = self.visit.as_ref().and_then(|v| v.slice(ni)) {
                    world = Some((s.at, s.rot, bs * s.size));
                } else {
                    self.nodes[ni].s = Vec3::ZERO;
                }
            }
            FState::Falling => {
                let tau = t - f.fall_t0;
                let g = if f.is_egg { 9.0 } else { 4.0 };
                let t_fall = (2.0 * f.fall_h / g).sqrt();
                let n = &mut self.nodes[ni];
                n.t = bt;
                n.r = br;
                if tau < 0.0 {
                    n.s = Vec3::ZERO;
                } else if tau < t_fall {
                    let y = f.fall_h - 0.5 * g * tau * tau;
                    let w = 1.0 - tau / t_fall;
                    let off = f.fall_off * w * w;
                    if f.is_egg {
                        // a raw egg in its shell, tumbling down
                        n.s = Vec3::ZERO;
                        let rot = Quat::from_axis_angle(Vec3::new(1.0, 0.0, 0.5).normalize(), tau * 5.0 + f.fall_ph);
                        self.shells.push(pan_w * Mat4::from_rotation_translation(rot, bt + Vec3::Y * (y + 0.09) + off));
                    } else {
                        // bacon flutters as it drops
                        n.t = bt + Vec3::Y * y + off;
                        n.r = br * Quat::from_rotation_y(0.7 * w * (tau * 2.3 + f.fall_ph).sin()) * Quat::from_rotation_x(0.9 * w * (tau * 7.0 + f.fall_ph).sin());
                        n.s = bs;
                    }
                } else {
                    n.s = bs;
                    let at = pan_w.transform_point3(bt + Vec3::Y * 0.06);
                    let food = &mut self.food[k];
                    food.state = FState::Pan;
                    food.land_t = t;
                    if food.is_egg {
                        self.pending_sounds |= sound::EGG;
                        self.wob[k - 3].1 += Vec2::new(0.9, -0.6);
                        self.fx.shell_bits(at);
                        self.fx.splash(at, 10);
                    } else {
                        self.pending_sounds |= sound::BACON;
                        self.fx.splash(at, 14);
                    }
                }
            }
            FState::Pan => {
                if f.drop && kk > 0.0 {
                    // flung off the pan toward a waiting flame hand
                    let v = kk.min(1.0);
                    let p0 = pan_w.transform_point3(bt);
                    let ctrl = (p0 + (self.turned() * f.catch_pt)) * 0.5 + Vec3::Y * (f.height + 0.35);
                    let wr = pan_r * br * Quat::from_axis_angle(f.axis, f.turns * ease_io(v));
                    world = Some((bez(p0, ctrl, self.turned() * f.catch_pt, v), wr, bs));
                    if v >= 1.0 {
                        let food = &mut self.food[k];
                        food.state = FState::Held;
                        self.pending_sounds |= sound::CATCH;
                        food.hold_rot = wr;
                        food.drop = false;
                    }
                } else {
                    let n = &mut self.nodes[ni];
                    if !f.drop && kk > 0.0 && kk < 1.0 {
                        let ee = ease_io(kk);
                        let arc = (PI * kk).sin();
                        n.t = bt + Vec3::Y * f.height * 4.0 * kk * (1.0 - kk) + f.drift * arc;
                        n.r = br * Quat::from_rotation_y(f.yaw * ee + f.wobble * arc) * Quat::from_axis_angle(f.axis, f.turns * ee);
                        n.s = bs;
                    } else {
                        n.t = bt;
                        n.r = br;
                        let mut sc = bs;
                        let land = if kk >= 1.0 { (kk - 1.0) * f.dur / 0.18 } else { 2.0 };
                        if land < 1.0 {
                            // The first piece back in the pan accents the whole toss.
                            if self.landing_due {
                                self.pending_sounds |= sound::LAND;
                                self.landing_due = false;
                            }
                            let q = (PI * land).sin();
                            sc = bs * Vec3::new(1.0 + 0.07 * q, 1.0 - 0.14 * q, 1.0 + 0.07 * q);
                        }
                        let lt = t - f.land_t;
                        if !f.is_egg && lt < 0.3 {
                            let q = (PI * lt / 0.3).sin();
                            sc = bs * Vec3::new(1.0 + 0.1 * q, 1.0 - 0.25 * q, 1.0 + 0.1 * q);
                        }
                        // breakfast hops when the ground shakes, each piece a moment after the last
                        let hop = (t - self.quake.0 - 0.012 * k as f32) / 0.17;
                        if (0.0..1.0).contains(&hop) {
                            n.t.y += 0.075 * self.quake.1 * 4.0 * hop * (1.0 - hop);
                        }
                        n.s = sc;
                    }
                }
            }
        }
        // Include the frame that changed Falling to Pan.
        if f.is_egg {
            let age = t - self.food[k].land_t;
            let yolk = self.yolk_nodes[k - 3];
            self.nodes[yolk].s = self.nodes[yolk].bs;
            if self.food[k].state == FState::Pan && age < 0.65 {
                let (spread, settle) = egg_landing(age);
                self.nodes[ni].s = bs * spread;
                self.nodes[yolk].s *= settle;
            }
        }
        if let Some((p, r, sc)) = world {
            let (ls, lr, lt) = (pan_w.inverse() * Mat4::from_scale_rotation_translation(sc, r, p)).to_scale_rotation_translation();
            let n = &mut self.nodes[ni];
            n.t = lt;
            n.r = lr;
            n.s = ls;
        }
    }

    /// Once he has eaten everything, or a visitor he has sent for finds too little left to steal or to spoil, breakfast rains down from above.
    fn step_refill(&mut self) {
        let t = self.clock;
        let no_bacon = self.sent_for == Some(1) && self.visit.is_none() && self.food.iter().all(|f| f.is_egg || f.state == FState::Eaten);
        let no_mess = self.sent_for == Some(crate::fish::KIND) && self.visit.is_none() && !self.worth_spoiling();
        if !self.refill_on
            && !self.snack_on
            && (no_bacon || no_mess || self.food.iter().all(|f| f.state == FState::Eaten))
            && self.arms.iter().all(|a| a.phase == APhase::Rest)
            && t > self.last_eat + 1.4
        {
            self.refill_on = true;
            let mut order: Vec<usize> = (0..self.food.len()).filter(|&k| self.food[k].state == FState::Eaten).collect();
            for i in (1..order.len()).rev() {
                let j = (self.rng.next() * (i + 1) as f32) as usize % (i + 1);
                order.swap(i, j);
            }
            for (i, &k) in order.iter().enumerate() {
                let rng = &mut self.rng;
                let f = &mut self.food[k];
                f.state = FState::Falling;
                f.fall_t0 = t + 0.5 + i as f32 * 0.34 + rng.range(0.0, 0.1);
                f.fall_h = rng.range(2.8, 3.4);
                let (a, l) = (rng.range(0.0, TAU), rng.range(0.1, 0.35));
                f.fall_off = Vec3::new(a.cos() * l, 0.0, a.sin() * l);
                f.fall_ph = rng.range(0.0, TAU);
                f.drop = false;
            }
            self.set_mood(Mood::Surprised);
            self.next_expr = t + 99.0;
            self.after_flip = None;
        }
        if self.refill_on
            && self.food.iter().all(|f| f.state == FState::Pan)
            && t > self.food.iter().map(|f| f.land_t).fold(0.0f32, f32::max) + 0.7
        {
            self.refill_on = false;
            self.set_mood(Mood::Happy);
            self.next_expr = t + 1.8;
        }
    }

    /// Place everything in the world, and smear whatever flew.
    fn settle(&mut self, dt: f32) {
        let t = self.clock;
        let before = self.food.each_ref().map(|f| self.nodes[f.node].world.w_axis.truncate());
        self.update_world();
        for (f, p0) in self.food.iter().zip(before) {
            let flying = match f.state {
                FState::Falling => true,
                FState::Pan => {
                    let progress = f.toss_progress(t, self.saute_t);
                    f.drop || (progress > 0.0 && progress < 1.0)
                }
                _ => false,
            };
            let node = &mut self.nodes[f.node];
            node.smear = Vec3::ZERO;
            if flying && node.s != Vec3::ZERO {
                let trail = (node.world.w_axis.truncate() - p0) * (0.8 / 24.0 / dt);
                if (0.03..0.6).contains(&trail.length()) {
                    node.smear = trail.clamp_length_max(if f.is_egg { 0.055 } else { 0.13 });
                }
            }
        }
        self.place_face();
    }

    /// The food the eyes should follow (whatever a hand is going for or holding).
    fn tracked_food(&self) -> Option<Vec3> {
        self.arms.iter().filter_map(|a| a.item).map(|k| self.nodes[self.food[k].node].world.w_axis.truncate()).next()
    }

    /// Where the irises go to look at a point in the world.
    fn gaze_at(&self, p: Vec3) -> Vec2 {
        let d = p - self.face.o;
        Vec2::new(d.dot(self.face.r), d.dot(self.face.u)).normalize_or_zero() * Vec2::new(0.044, 0.056)
    }
}
