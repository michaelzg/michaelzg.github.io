//! Draws one frame: the shadow maps, the opaque camp and its guests, their ink, the weather, the fire, and the film
//! finish. Each pass is a method, in the order `render` calls them.

use glam::{Mat3, Mat4, Vec2, Vec3, Vec4};
use web_sys::{WebGl2RenderingContext as GL, WebGlFramebuffer};

use crate::firefly::Reply;
use crate::firewood::{self, Gift};
use crate::ants;
use crate::fish::{self, Flop};
use crate::gfx::{self, Prog, Target};
use crate::guest::Guest;
use crate::hiker::{self, Visit};
use crate::light::{self, key_dir};
use crate::owl::{self, Shelter};
use crate::pets::{self, Nap};
use crate::thief::{self, swag::Prop, Raid};
use crate::toast::{self, Toast};
use crate::{charcoal, flame, smooth, srgb, tarp, App, Kind, Piece, Pose, Targets};
use crate::{BODY_RAD, FACE_SIZE, NEAR_FAR, PRINTS, PRINT_LIFE};

/// What every pass of one frame shares.
struct Frame {
    view: Mat4,
    proj: Mat4,
    vp: Mat4,
    cam: Vec3,
    target: Vec3,
    right: Vec3,
    /// Canvas pixels to one CSS pixel.
    dpr: f32,
    sky: light::Sky,
    /// How firmly each rasher and each egg sits on the iron, and the mean of all six.
    bacon: Vec3,
    eggs: Vec3,
    heat: f32,
    /// Lights that visitors bring: the kindling, the firefly, the spirit's answer, and the breath he answers with.
    kindling: Vec4,
    green: Vec4,
    gold: Vec4,
    tail: Vec4,
    puff: Vec4,
}

/// Whoever is here, posed once. The shadows, paint and ink all use the same pose.
struct Guests<'a> {
    walker: Option<hiker::Walker>,
    /// The raccoons, and where the pieces of each of them stop in `cast`. What they've brought comes after.
    figures: Vec<thief::Figure>,
    spans: Vec<usize>,
    /// What he has been given and kept.
    kept: Vec<(&'a Piece, Pose)>,
    gift: Option<&'a Gift>,
    toast: Option<&'a Toast>,
    nap: Option<&'a Nap>,
    shelter: Option<&'a Shelter>,
    fish: Option<&'a Flop>,
    /// Every piece to draw. The first `boots` of them use the boot shader.
    cast: Vec<(&'a Piece, Pose)>,
    boots: usize,
    /// Whether the camper is among them, in any of her visits.
    camper: bool,
    /// Their own shadow map, which follows them about.
    walk: Option<Mat4>,
    /// From 0 to 1 while the camper fades in and out, or below 0 for anyone else.
    opacity: f32,
    cutaway: f32,
}

impl Guests<'_> {
    fn fading(&self) -> bool {
        self.opacity > 0. && self.opacity < 1.
    }

    /// The raccoon that a piece belongs to.
    fn whose(&self, i: usize) -> Option<&thief::Figure> {
        self.figures.get(self.spans.partition_point(|&end| end <= i))
    }

    /// Where the things they've brought begin.
    fn swag(&self) -> usize {
        if self.figures.is_empty() && self.spans.is_empty() { self.cast.len() } else { self.spans.last().copied().unwrap_or(0) }
    }
}

impl App {
    pub(super) fn render(&mut self) {
        if self.gl.is_context_lost() { return; }
        let Some(rt) = self.rt.take() else { return };
        let f = self.begin_frame();
        self.sizzle = f.heat;
        let mut pitch = tarp::Pitch::new(&self.weather);

        let guests = self.pose_guests(&pitch, f.cam);
        self.cast_shadows(&guests);
        self.clear_scene(&rt, &f);
        self.draw_camp(&f, &guests);
        self.draw_grove(&f);
        self.draw_guests(&f, &guests);
        self.draw_shells(&f, &guests);
        self.draw_scraps(&f, &guests);
        self.draw_ink(&f, &guests);
        self.draw_firefly(&f);
        pitch.cutaway(guests.opacity);
        self.ants.draw(&self.gl, &self.colony, &f.vp, f.cam, &f.sky, self.flicker);

        self.draw_weather(&f, pitch);
        self.resolve(&rt);
        self.draw_fire(&rt, &f);
        self.draw_steam_and_sparks(&f);
        self.finish(&rt, &f);
        self.rt = Some(rt);
    }

    fn begin_frame(&self) -> Frame {
        let (view, proj, cam, target) = self.camera();
        let right = Vec3::new(view.x_axis.x, view.y_axis.x, view.z_axis.x);
        // Use the same six contacts for the sizzle, oil, bacon beads and hot-fat sparks.
        let [b0, b1, b2, e0, e1, e2] = self.food.each_ref().map(|f| {
            let n = &self.nodes[f.node];
            f.contact(self.clock, n.t.y - n.bt.y)
        });
        let bacon = Vec3::new(b0, b1, b2);
        let eggs = Vec3::new(e0, e1, e2);
        // a wet fish fries louder than all six
        let fish = self.visit.as_ref().and_then(Guest::fish).map_or(0.0, Flop::sizzle);
        let heat = ((bacon + eggs).element_sum() / 6.0).max(fish);
        let gift = self.visit.as_ref().and_then(Guest::firewood);
        let reply = self.reply();
        let (tail, puff) = reply.map_or((Vec4::ZERO, Vec4::ZERO), |v| v.breath(self.mouth_world()));
        Frame {
            view,
            proj,
            vp: proj * view,
            cam,
            target,
            right,
            dpr: self.size.w as f32 / self.css_w,
            sky: self.daylight.sky(&self.weather),
            bacon,
            eggs,
            heat,
            kindling: gift.map_or(Vec4::ZERO, |v| v.light()),
            green: reply.map_or(Vec4::ZERO, |v| v.lantern()),
            gold: reply.map_or(Vec4::ZERO, |v| v.ember()),
            tail,
            puff,
        }
    }

    fn reply(&self) -> Option<&Reply> {
        self.visit.as_ref().and_then(Guest::firefly)
    }

    /// The smear on a node: its own, or the one of the egg white its yolk rides on.
    fn smear(&self, ni: usize) -> Vec3 {
        let n = &self.nodes[ni];
        if n.smear != Vec3::ZERO { n.smear } else { n.parent.map_or(Vec3::ZERO, |p| self.nodes[p].smear) }
    }

    fn camera(&self) -> (Mat4, Mat4, Vec3, Vec3) {
        let (target, radius) = self.framing();
        let Vec2 { x: theta, y: phi } = self.angles();
        let eye = target + radius * Vec3::new(phi.sin() * theta.sin(), phi.cos(), phi.sin() * theta.cos());
        let view = Mat4::look_at_rh(eye, target, Vec3::Y);
        let proj = Mat4::perspective_rh_gl(self.fov, self.size.w as f32 / self.size.h as f32, NEAR_FAR.x, NEAR_FAR.y);
        (view, proj, eye, target)
    }

    fn fire_level(&self) -> f32 {
        let min = if matches!(self.visit, Some(Guest::Firewood(_))) { 0.58 } else { 0.8 };
        self.flicker.clamp(min, 1.35)
    }

    /// Light and weather, for everything painted like a cel.
    fn lights(&self, u: &gfx::U, f: &Frame, walk: Option<&Mat4>) {
        u.m4("uViewProj", &f.vp)
            .f("uDay", f.sky.day)
            .v3("uHorizon", f.sky.horizon)
            .v2("uWeather", Vec2::new(f.sky.wet, f.sky.mist))
            .i("uShadow", 4)
            .i("uPaint", 5)
            .m4("uShadowM", &light::shadow_matrix())
            .v3("uKeyDir", key_dir())
            .v3("uFirePos", Vec3::new(0.0, 0.22, 0.12))
            .f("uFire", self.fire_level())
            .f("uTime", self.time)
            .v4("uHand", self.hand_light)
            .i("uShadow2", 6)
            .f("uWalk", if walk.is_some() { 1.0 } else { 0.0 })
            .v3("uCam", f.cam);
        if let Some(matrix) = walk {
            u.m4("uShadowM2", matrix);
        }
    }

    /// Every piece of whoever is here, with its place and its bend.
    fn cast(&self, walker: Option<&hiker::Walker>, figures: &[thief::Figure], spans: &mut Vec<usize>) -> Vec<(&Piece, Pose)> {
        let mut out = Vec::new();
        let Some(who) = &self.visitors else { return out };
        let rigid = |model: Mat4, deform: Vec4| Pose { model, deform, wob: Vec2::ZERO, flop: Vec3::ZERO, limb: Mat3::IDENTITY };
        if let Some(walker) = walker {
            for (k, f) in walker.feet.iter().enumerate() {
                for p in &who.boots[f.mirrored as usize] {
                    let lace = if p.part == 2.0 { 1.0 } else { 0.0 };
                    out.push((p, Pose { wob: f.bend, flop: self.flop[k].0, ..rigid(f.boot, Vec4::new(3.0, 0.0, 0.0, lace)) }));
                }
                out.extend(who.leg.iter().map(|p| (p, walker.legs[k])));
            }
        } else if let Some(raid) = self.visit.as_ref().and_then(Guest::thief) {
            let r = &who.raccoon;
            for f in figures {
                let fur = Vec4::new(6.0, 0.030 * f.puff, 0.0, 0.0);
                let of = |p: &Piece| if p.part < 1.5 { fur } else { Vec4::ZERO };
                let limb = |bend: Mat3, fluff: f32| Pose { limb: bend, ..rigid(Mat4::IDENTITY, Vec4::new(4.0, f.girth * (1.0 + fluff * f.puff), 0.0, 0.0)) };
                out.extend(r.body.iter().map(|p| (p, rigid(f.body, of(p)))));
                out.extend(r.head.iter().map(|p| (p, rigid(f.head, of(p)))));
                for k in 0..2 {
                    out.extend(r.feet[k].iter().map(|p| (p, rigid(f.feet[k], Vec4::ZERO))));
                    out.extend(r.ears[k].iter().map(|p| (p, rigid(f.ears[k], Vec4::ZERO))));
                    out.extend(r.hands[k].iter().map(|p| (p, rigid(f.hands[k].0, Vec4::new(5.0, f.hands[k].1, 0.0, 0.0)))));
                    out.extend(r.arm.iter().map(|p| (p, limb(f.arms[k], 0.25))));
                }
                out.extend(r.tail.iter().map(|p| (p, limb(f.tail, 0.75))));
                spans.push(out.len());
            }
            if spans.is_empty() { spans.push(0); }
            for p in raid.props() { self.swag.cast(&p, &mut out); }
        } else if let (Some(v), Some(owl)) = (self.visit.as_ref().and_then(Guest::owl), &self.owl) {
            owl.cast(v, &mut out);
        } else if let Some(v) = self.visit.as_ref().and_then(Guest::fish) {
            // it comes from under the tarp, if that's up, and not through it
            if self.weather.cover < 0.2 || !v.falling() || v.mid().y < 2.6 { self.shoal.cast(v, &mut out); }
        } else if let (Some(v), Some(pets)) = (self.visit.as_ref().and_then(Guest::pets), &self.pets) {
            pets.cast(&self.gl, v, &mut out);
        } else if let (Some(v), Some((kit, _))) = (self.visit.as_ref().and_then(Guest::toast), &self.toast) {
            v.cast(kit, &self.camper, &mut out);
        } else if let Some(v) = self.visit.as_ref().and_then(Guest::firewood) {
            v.cast(&self.camper, &mut out);
        }
        out
    }

    fn fragments(&self, ni: usize) -> &charcoal::Batch {
        self.beds.iter().flat_map(|b| &b.coals).find(|b| b.node == ni).expect("fractured log")
    }

    /// Which way each mesh flexes: rashers sizzle, yolks and whites slosh.
    fn deform(&self, u: &gfx::U, ni: usize, kind: Kind, half: Vec3) -> (Vec4, Vec2) {
        match kind {
            Kind::Wood(5.) => {
                let batch = self.fragments(ni);
                u.matrices("uShard[0]", &batch.transforms);
                (Vec4::new(8., batch.time, batch.age, batch.ground), Vec2::ZERO)
            }
            Kind::Bacon(_) => {
                let ph = self.bacon_phase.get(&ni).copied().unwrap_or(0.0);
                let curl = 0.5 + 0.5 * (self.time * 1.6 + ph).sin();
                let hold = self.visit.as_ref().and_then(|v| v.slice(ni));
                (Vec4::new(1.0, half.x, curl * (1.0 + self.boost), ph), hold.map_or(Vec2::ZERO, |s| s.sag))
            }
            Kind::Yolk | Kind::Egg(_) => {
                let k = if let Kind::Egg(k) = kind {
                    Some(k)
                } else {
                    self.nodes[ni].parent.and_then(|parent| self.food[3..].iter().position(|f| f.node == parent))
                };
                // the spring runs in world space; the mesh is turned with its egg
                let w = k.map_or(Vec2::ZERO, |k| self.wob[k].0);
                let l = self.nodes[ni].world.inverse().transform_vector3(Vec3::new(w.x, 0.0, w.y));
                let share = if kind == Kind::Yolk { 1.0 } else { 0.22 };
                (Vec4::new(2.0, half.y, 0.0, 0.0), Vec2::new(l.x, l.z) * share)
            }
            _ => (Vec4::ZERO, Vec2::ZERO),
        }
    }

    fn pose_guests(&self, pitch: &tarp::Pitch, cam: Vec3) -> Guests<'_> {
        let pulling = pitch.camper(&self.weather).filter(|_| self.visit.is_none());
        let walker = self.visit.as_ref().and_then(Guest::hiker).and_then(Visit::walker);
        let figures: Vec<_> = self.visit.as_ref().and_then(Guest::thief).into_iter().flat_map(Raid::figures).filter(|f| f.dim < 1.).collect();
        let mut spans = vec![];
        let mut cast = self.cast(walker.as_ref(), &figures, &mut spans);
        let mut kept = vec![];
        for (_, kind, model) in &self.memory.kept { self.swag.cast(&Prop { kind: *kind, model: *model, toast: 0., bend: None, dim: 0. }, &mut kept); }
        // Only the first group uses the boot shader. The jacket, arms and
        // portrait use the camper materials, sharing depth, ink and shadow.
        let boots = if let Some(w) = &walker {
            let count = cast.len();
            w.cast(&self.camper, &mut cast);
            count
        } else { 0 };
        if let Some(pull) = &pulling {
            pull.cast(&self.camper, &mut cast);
        }
        let gift = self.visit.as_ref().and_then(Guest::firewood);
        let toast = self.visit.as_ref().and_then(Guest::toast);
        let camper = gift.is_some() || toast.is_some() || walker.is_some() || pulling.is_some();
        let seated = gift.filter(|v| v.seated() > 0.);
        let nap = self.visit.as_ref().and_then(Guest::pets);
        let shelter = self.visit.as_ref().and_then(Guest::owl);
        let fish = self.visit.as_ref().and_then(Guest::fish);
        let walk = if let Some(v) = fish {
            Some(light::walk_matrix(v.mid()))
        } else if let Some(v) = shelter {
            Some(light::walk_matrix(v.feet()))
        } else if let Some(v) = nap {
            Some(light::walk_matrix(v.center()))
        } else if let Some(v) = seated {
            Some(light::walk_matrix(v.shadow_center()))
        } else if let Some(v) = toast {
            Some(light::walk_matrix(v.shadow_center()))
        } else if let Some(pull) = &pulling {
            Some(light::walk_matrix(pull.shadow_center()))
        } else if let Some(w) = &walker {
            Some(light::walk_matrix(w.coat.w_axis.truncate()))
        } else {
            // one map for the lot of them
            let at = figures.iter().map(|f| f.body.w_axis.truncate());
            at.clone().reduce(Vec3::min).zip(at.reduce(Vec3::max)).map(|(a, b)| light::crowd_matrix(((a + b) * 0.5).with_y(0.3), a.distance(b) * 0.5))
        };
        let opacity = walker.as_ref().map(|w| w.opacity)
            .or_else(|| pulling.as_ref().map(|p| p.opacity))
            .or_else(|| seated.map(|v| v.seated()))
            .or_else(|| toast.map(|v| v.opacity()))
            .unwrap_or(-1.);
        let cutaway = seated.map_or(0., |v| v.cutaway(cam));
        Guests { walker, figures, spans, kept, gift, toast, nap, shelter, fish, cast, boots, camper, walk, opacity, cutaway }
    }

    /// The key light's shadow maps: one for the camp, one for whoever is visiting.
    fn cast_shadows(&self, guests: &Guests) {
        let gl = &self.gl;
        self.light.cast(gl, |u| {
            for &ni in &self.order {
                let Some(mi) = self.nodes[ni].visible_mesh() else { continue };
                let prim = &self.meshes[mi][0];
                let deform = if matches!(prim.kind, Kind::Wood(_)) { self.deform(u, ni, prim.kind, prim.half).0 } else { Vec4::ZERO };
                u.m4("uModel", &self.nodes[ni].world).v4("uDeform", deform);
                for prim in &self.meshes[mi] {
                    if !matches!(prim.kind, Kind::Shell | Kind::Ground | Kind::Oil) {
                        prim.mesh.draw(gl, GL::TRIANGLES);
                    }
                }
            }
            for (p, pose) in &guests.kept {
                pose.send(u);
                p.mesh.draw(gl, GL::TRIANGLES);
            }
        });
        if let Some(matrix) = &guests.walk {
            self.light.cast_walk(gl, matrix, |u| {
                u.v3("uLimbUp", Vec3::X);
                let mut whose = None;
                for (i, (p, pose)) in guests.cast.iter().enumerate() {
                    // whiskers throw no shadow worth the trouble
                    if let Some(f) = guests.whose(i) {
                        if p.part == 8. { continue; }
                        if whose != Some(f.square) { u.v3("uLimbUp", f.square); whose = Some(f.square); }
                    }
                    pose.send(u);
                    p.mesh.draw(gl, GL::TRIANGLES);
                }
            });
        }
        self.light.bind(gl);
    }

    fn clear_scene(&self, rt: &Targets, f: &Frame) {
        let (gl, bg) = (&self.gl, f.sky.horizon);
        gl.bind_framebuffer(GL::FRAMEBUFFER, Some(&rt.msaa.fb));
        gl.viewport(0, 0, self.size.w, self.size.h);
        gl.depth_mask(true);
        gl.clear_bufferfv_with_f32_array(GL::COLOR, 0, &[bg.x, bg.y, bg.z, 1.0]);
        gl.clear_bufferfv_with_f32_array(GL::COLOR, 1, &[0.0, 0.0, 0.0, 0.0]);
        gl.clear(GL::DEPTH_BUFFER_BIT);
        gl.enable(GL::DEPTH_TEST);
        gl.depth_func(GL::LEQUAL);
        gl.disable(GL::BLEND);
        gl.enable(GL::CULL_FACE);
        gl.cull_face(GL::BACK);
    }

    /// The opaque cels: food, iron, wood, stones and ground.
    fn draw_camp(&self, f: &Frame, guests: &Guests) {
        let gl = &self.gl;
        // WebGL retains uniforms per program. Set the shared values once per
        // frame, even when dozens of stones and coals share the same shader.
        let p = &self.p;
        for prog in [&p.iron, &p.oil, &p.bacon, &p.white, &p.yolk, &p.ground, &p.wood] {
            self.lights(&prog.bind(gl), f, guests.walk.as_ref());
        }
        for prog in [&p.bacon, &p.white, &p.yolk] { prog.bind(gl).v4("uBite", Vec4::ZERO).v2("uGnaw", Vec2::ZERO); }

        for prog in [&p.iron, &p.wood, &p.ground] {
            prog.bind(gl).v4("uKindling", f.kindling).v4("uGreen", f.green).v4("uGold", f.gold).v4("uBreath", f.puff);
        }

        for &ni in &self.order {
            let Some(mi) = self.nodes[ni].visible_mesh() else { continue };
            let model = self.nodes[ni].world;
            let nrm = Mat3::from_mat4(model).inverse().transpose();
            for prim in &self.meshes[mi] {
                let prog = match prim.kind {
                    Kind::Shell => continue,
                    Kind::Iron => &self.p.iron,
                    Kind::Oil => &self.p.oil,
                    Kind::Bacon(_) => &self.p.bacon,
                    Kind::Egg(_) => &self.p.white,
                    Kind::Yolk => &self.p.yolk,
                    Kind::Ground => &self.p.ground,
                    Kind::Wood(_) => &self.p.wood,
                };
                let u = prog.bind(gl);
                let (deform, wob) = self.deform(&u, ni, prim.kind, prim.half);
                u.m4("uModel", &model).m3("uNrmMat", &nrm).v3("uSmear", self.smear(ni)).v4("uDeform", deform).v2("uWob", wob);
                match prim.kind {
                    Kind::Iron => {
                        u.v3("uPan", self.nodes[self.i_pan].world.w_axis.truncate());
                    }
                    Kind::Oil => {
                        let egg = |k: usize| {
                            let mut rim = self.eggs[k];
                            let n = &self.nodes[self.food[k + 3].node];
                            rim.w = rim.z * (n.s.x / n.bs.x - 1.0);
                            rim
                        };
                        u.v3("uOnS", f.bacon).v3("uOnE", f.eggs).f("uHeat", f.heat);
                        u.v4("uS0", self.strips[0]).v4("uS1", self.strips[1]).v4("uS2", self.strips[2]).v3("uHL", self.strip_hl).v3("uHW", self.strip_hw)
                            .v4("uE0", egg(0)).v4("uE1", egg(1)).v4("uE2", egg(2)).f("uBoost", self.boost);
                    }
                    Kind::Bacon(seed) => {
                        u.f("uSeed", seed).v2("uHalf", Vec2::new(prim.half.x, prim.half.z)).v2("uGnaw", self.gnawed(ni, prim.half.x));
                    }
                    Kind::Egg(k) => {
                        let y = &self.nodes[self.yolk_nodes[k]];
                        let mut foot = self.yolks[k];
                        foot.z *= y.s.x / y.bs.x;
                        u.f("uSeed", k as f32 * 3.7 + 1.0).v3("uYolk", foot);
                    }
                    Kind::Yolk => {
                        u.v2("uWob2", Vec2::new(wob.x, -wob.y) * 1.5);
                    }
                    Kind::Wood(w) => {
                        let n = &self.nodes[ni];
                        let mut fuel = Vec4::new(-1., 0., 0., 0.);
                        let mut seed = ni;
                        for bed in &self.beds {
                            if bed.node == ni {
                                fuel = bed.paint();
                            } else if let Some(batch) = bed.coals.iter().find(|b| b.node == ni) {
                                fuel = batch.fuel;
                                seed = bed.node;
                            }
                        }
                        u.v4("uFuel", fuel);
                        u.f("uWood", w).f("uBurn", self.burn).f("uSeed", (seed % 7) as f32).f("uReach", 3.1 + 1.9 * smooth(0.1, 0.9, n.t.distance(n.bt))).m4("uHome", &Mat4::from_scale_rotation_translation(n.bs, n.br, n.bt));
                    }
                    Kind::Ground => {
                        u.v4("uLog0", self.logs[0]).v4("uLog1", self.logs[1]).v2("uLogR", self.log_r);
                        for (bed, name) in self.beds.iter().zip(["uAsh0", "uAsh1"]) {
                            let batch = &bed.coals[0];
                            let n = &self.nodes[batch.node];
                            let density = bed.coals.iter().map(|b| smooth(0.56, 2.87, b.time) * (1. - b.age)).fold(0., f32::max);
                            u.v4(name, Vec4::new(n.t.x, n.t.z, n.s.x, density));
                        }
                        u.f("uBootScale", hiker::SCALE);
                        u.v4("uSocket", self.visit.as_ref().map_or(Vec4::ZERO, |v| v.hiker().map_or(Vec4::ZERO, |v| v.socket()))).i("uPrints", self.prints.len() as i32);
                        for (name, (at, born)) in PRINTS.iter().zip(&self.prints) {
                            let fresh = 1.0 - smooth(0.45, 1.0, (self.clock - born) / PRINT_LIFE);
                            u.v4(name, at.truncate().extend(at.w * fresh.max(0.01)));
                        }
                        if let Some(v) = guests.nap {
                            v.shadows(&u);
                        } else {
                            // only those with their feet on the ground
                            const SHADOWS: [&str; 5] = ["uPet[0]", "uPet[1]", "uPet[2]", "uPet[3]", "uPet[4]"];
                            let stood = guests.figures.iter().filter(|f| f.dim < 0.7 && f.feet[0].w_axis.y < thief::FLOOR);
                            let mut n = 0;
                            for (f, name) in stood.zip(SHADOWS) {
                                let (at, side) = ((f.feet[0].w_axis + f.feet[1].w_axis).truncate() * 0.5, f.square * 0.36 * f.girth * (1. - f.dim));
                                let (a, b) = (at - side, at + side);
                                u.v4(name, Vec4::new(a.x, a.z, b.x, b.z));
                                n += 1;
                            }
                            u.i("uPetCount", n);
                        }
                        if let Some(w) = &guests.walker {
                            let [a, b] = &w.feet;
                            u.f("uWalk", w.opacity);
                            u.v4("uSole0", a.sole).v4("uSole1", b.sole).v2("uLift", Vec2::new(a.lift, b.lift));
                        } else if let Some(v) = guests.shelter {
                            let (a, b) = (v.feet(), v.right() * 0.33);
                            let shadow = Vec4::new(a.x - b.x, a.z - b.z, a.x + b.x, a.z + b.z);
                            u.v4("uSole0", shadow).v4("uSole1", shadow).v2("uLift", Vec2::ZERO).f("uWalk", 1. - v.dusk());
                        } else if let Some(v) = guests.fish {
                            let (line, lift) = v.shadow();
                            u.v4("uSole0", line).v4("uSole1", line).v2("uLift", Vec2::splat(lift)).f("uWalk", 1. - v.dusk());
                        } else if guests.camper || !guests.figures.is_empty() {
                            u.v2("uLift", Vec2::splat(1.));
                        }
                    }
                    Kind::Shell => {}
                }
                prim.mesh.draw(gl, GL::TRIANGLES);
            }
        }
    }

    /// The trees go behind the visitors, before those fade into the clearing.
    fn draw_grove(&self, f: &Frame) {
        let gl = &self.gl;
        if f.sky.mist > 0. || f.sky.day > 0. {
            gl.disable(GL::CULL_FACE);
            gl.enable(GL::BLEND);
            gl.blend_func_separate(GL::SRC_ALPHA, GL::ONE_MINUS_SRC_ALPHA, GL::ZERO, GL::ONE);
            gl.depth_mask(false);
            self.grove.draw(gl, &f.vp, f.cam, &f.sky);
            gl.depth_mask(true);
            gl.enable(GL::CULL_FACE);
            gl.disable(GL::BLEND);
        }
    }

    fn draw_guests(&self, f: &Frame, guests: &Guests) {
        let gl = &self.gl;
        let &Guests { gift, toast, nap, shelter, fish, boots, camper, opacity, cutaway, .. } = guests;
        let (cast, day, fading) = (&guests.cast, f.sky.day, guests.fading());
        let raid = !guests.spans.is_empty();
        let swag = guests.swag();
        if !cast.is_empty() {
            if day > 0. || fading {
                gl.enable(GL::BLEND);
                gl.blend_func_separate(GL::SRC_ALPHA, GL::ONE_MINUS_SRC_ALPHA, GL::ZERO, GL::ONE);
            }
            let u = if let (Some(owl), Some(v)) = (&self.owl, shelter) {
                owl.paint(gl, v)
            } else if let Some(u) = fish.and_then(|v| self.shoal.paint(gl, v)) {
                u
            } else if let (Some(pets), Some(_)) = (&self.pets, nap) {
                pets.paint(gl)
            } else if camper {
                let u = self.p.camper.bind(gl);
                u.f("uWarmth", gift.map_or(0., |v| v.warmth()))
                    .f("uOpacity", opacity).f("uCutaway", cutaway);
                u
            } else { self.p.fur.bind(gl) };
            self.lights(&u, f, guests.walk.as_ref());
            u.v3("uSmear", Vec3::ZERO).v3("uLimbUp", Vec3::X);
            // Only blend the frontmost surface while a visitor fades.
            // Otherwise the jacket and scarf show through her face.
            if fading {
                gl.color_mask(false, false, false, false);
                for (p, pose) in cast {
                    gl.front_face(pose.winding());
                    pose.send(&u);
                    p.mesh.draw(gl, GL::TRIANGLES);
                }
                gl.color_mask(true, true, true, true);
            }
            let mut next = 0;
            for (i, (p, pose)) in cast.iter().enumerate().take(swag).skip(boots) {
                if toast.is_some() && p.part >= toast::FIRST_PROP as f32 { continue; }
                // each of them has a look of its own
                if raid && i == next {
                    if let Some(r) = guests.whose(i) {
                        u.v4("uEye", r.eyes).v4("uMien", r.mien).f("uDim", r.dim).v3("uCoat", r.coat).v3("uLimbUp", r.square);
                    }
                    next = guests.spans[guests.spans.partition_point(|&end| end <= i)];
                }
                if camper || nap.is_some() || shelter.is_some() || fish.is_some() { gl.front_face(pose.winding()); }
                pose.send(&u);
                let normal = Mat3::from_mat4(pose.model);
                let normal = if shelter.is_some() || fish.is_some() || (raid && p.part == 1.) { normal.inverse().transpose() } else { normal };
                u.m3("uNrmMat", &normal).f("uPart", p.part);
                p.mesh.draw(gl, GL::TRIANGLES);
            }
            gl.front_face(GL::CCW);
        }

        if let Some(u) = (swag < cast.len() || !guests.kept.is_empty()).then(|| self.swag.paint(gl)).flatten() {
            self.lights(&u, f, guests.walk.as_ref());
            u.v3("uSmear", Vec3::ZERO).v3("uLimbUp", Vec3::X).i("uPaint", 5);
            for (p, pose) in cast[swag..].iter().chain(&guests.kept) {
                pose.send(&u);
                u.m3("uNrmMat", &Mat3::from_mat4(pose.model)).f("uPart", p.part - thief::swag::FIRST)
                    .v2("uToast", pose.wob).f("uDusk", pose.wob.y);
                p.mesh.draw(gl, GL::TRIANGLES);
            }
        }

        if boots > 0 {
            let u = self.p.boot.bind(gl);
            self.lights(&u, f, guests.walk.as_ref());
            u.v3("uSmear", Vec3::ZERO).f("uOpacity", opacity);
            for (p, pose) in &cast[..boots] {
                pose.send(&u);
                u.m3("uNrmMat", &Mat3::from_mat4(pose.model)).f("uPart", p.part);
                p.mesh.draw(gl, GL::TRIANGLES);
            }
        }

        if let (Some(v), Some((_, prog))) = (toast, &self.toast) {
            let u = prog.bind(gl);
            self.lights(&u, f, guests.walk.as_ref());
            v.paint(&u);
            for (p, pose) in cast.iter().filter(|(p, _)| p.part >= toast::FIRST_PROP as f32) {
                gl.front_face(pose.winding());
                pose.send(&u);
                u.m3("uNrmMat", &Mat3::from_mat4(pose.model).inverse().transpose()).f("uPart", p.part - toast::FIRST_PROP as f32);
                p.mesh.draw(gl, GL::TRIANGLES);
            }
            gl.front_face(GL::CCW);
        }

        gl.disable(GL::BLEND);
    }

    /// How far out from its middle a rasher still goes, if two raccoons have been at the ends of it, and how far into the dark they've taken it.
    fn gnawed(&self, ni: usize, half: f32) -> Vec2 {
        let left = self.visit.as_ref().and_then(Guest::thief).filter(|v| v.node == ni);
        left.map_or(Vec2::ZERO, |v| Vec2::new(if v.left() < 1. { half * v.left() + 0.02 } else { 0. }, v.dusk()))
    }

    /// Each piece the ants have, as its meshes and where they are.
    fn scraps(&self) -> impl Iterator<Item = (&ants::Scrap, usize, &crate::Prim, Mat4)> {
        self.colony.scraps().flat_map(move |s| {
            let yolk = s.egg.then(|| {
                let n = &self.nodes[self.yolk_nodes[s.food - 3]];
                (self.yolk_nodes[s.food - 3], s.world * Mat4::from_scale_rotation_translation(n.bs, n.br, n.bt))
            });
            std::iter::once((self.food[s.food].node, s.world)).chain(yolk)
                .filter_map(|(ni, m)| self.nodes[ni].mesh.map(|mesh| (ni, mesh, m)))
                .flat_map(move |(ni, mesh, m)| self.meshes[mesh].iter().map(move |p| (s, ni, p, m)))
        })
    }

    /// Cold on the ground, a rasher keeps the curl it landed with.
    fn stiff(&self, ni: usize, prim: &crate::Prim) -> Vec4 {
        if matches!(prim.kind, Kind::Bacon(_)) { Vec4::new(1., prim.half.x, 0.5, self.bacon_phase.get(&ni).copied().unwrap_or(0.)) } else { Vec4::ZERO }
    }

    /// Food on the ground, as far as the ants have left it.
    fn draw_scraps(&self, f: &Frame, guests: &Guests) {
        let gl = &self.gl;
        for (s, ni, prim, model) in self.scraps() {
            let prog = match prim.kind { Kind::Bacon(_) => &self.p.bacon, Kind::Egg(_) => &self.p.white, Kind::Yolk => &self.p.yolk, _ => continue };
            let u = prog.bind(gl);
            self.lights(&u, f, guests.walk.as_ref());
            let (bite, way) = s.bite();
            u.v4("uBite", Vec4::from_array(bite)).v2("uGnaw", Vec2::ZERO).v2("uBiteWay", way).m4("uModel", &model).m3("uNrmMat", &Mat3::from_mat4(model).inverse().transpose())
                .v3("uSmear", Vec3::ZERO).v4("uDeform", self.stiff(ni, prim)).v2("uWob", Vec2::ZERO).v2("uWob2", Vec2::ZERO);
            match prim.kind {
                Kind::Bacon(seed) => { u.f("uSeed", seed).v2("uHalf", Vec2::new(prim.half.x, prim.half.z)); }
                Kind::Egg(k) => { u.f("uSeed", k as f32 * 3.7 + 1.0).v3("uYolk", self.yolks[k]); }
                _ => {}
            }
            prim.mesh.draw(gl, GL::TRIANGLES);
        }
    }

    /// Raw eggs falling in their shells during a refill.
    fn draw_shells(&self, f: &Frame, guests: &Guests) {
        let gl = &self.gl;
        if let (false, Some(mi)) = (self.shells.is_empty(), self.shell_mesh) {
            let u = self.p.shell.bind(gl);
            self.lights(&u, f, guests.walk.as_ref());
            u.v3("uSmear", Vec3::ZERO).v4("uDeform", Vec4::ZERO).v2("uWob", Vec2::ZERO);
            for m in &self.shells {
                u.m4("uModel", m).m3("uNrmMat", &Mat3::from_mat4(*m).inverse().transpose());
                for prim in &self.meshes[mi] {
                    prim.mesh.draw(gl, GL::TRIANGLES);
                }
            }
            gl.cull_face(GL::FRONT);
            let h = self.p.hull.bind(gl);
            h.m4("uView", &f.view).m4("uProj", &f.proj).v2("uRes", self.size.res()).f("uTime", self.time).v4("uDeform", Vec4::ZERO).v2("uWob", Vec2::ZERO).f("uWidth", 1.8 * f.dpr).v3("uCol", srgb(0x4a2018)).f("uDusk", 0.).v3("uSmear", Vec3::ZERO).i("uPaint", 5);
            for m in &self.shells {
                h.m4("uModel", m).m3("uNrmMV", &Mat3::from_mat4(f.view * *m).inverse().transpose());
                for prim in &self.meshes[mi] {
                    prim.mesh.draw(gl, GL::TRIANGLES);
                }
            }
            gl.cull_face(GL::BACK);
        }
    }

    /// Ink: a darker mix of each thing's own colour, swelling and thinning like a pen.
    fn draw_ink(&self, f: &Frame, guests: &Guests) {
        let (gl, view, dpr) = (&self.gl, f.view, f.dpr);
        let &Guests { toast, nap, shelter, fish, boots, camper, opacity, cutaway, .. } = guests;
        let (cast, day, fading) = (&guests.cast, f.sky.day, guests.fading());
        gl.cull_face(GL::FRONT);
        let u = self.p.hull.bind(gl);
        u.m4("uView", &f.view).m4("uProj", &f.proj).v2("uRes", self.size.res()).f("uTime", self.time).f("uDusk", 0.).i("uPaint", 5).v4("uBite", Vec4::ZERO);
        for &ni in &self.order {
            let Some(mi) = self.nodes[ni].visible_mesh() else { continue };
            let model = self.nodes[ni].world;
            u.m4("uModel", &model).v3("uSmear", self.smear(ni)).m3("uNrmMV", &Mat3::from_mat4(view * model).inverse().transpose());
            for prim in &self.meshes[mi] {
                let (w, col) = match prim.kind {
                    Kind::Iron => (2.3, 0x08060c),
                    Kind::Bacon(_) => (1.9, 0x3d0f18),
                    Kind::Egg(_) => (1.8, 0x4a2014),
                    Kind::Yolk => (1.6, 0x7a2c06),
                    Kind::Wood(5.) => {
                        let b = self.fragments(ni);
                        let width = (2.0 - 1.22 * smooth(0., 1.2, b.time)) * (1. - b.age);
                        (width, 0x0e070c)
                    }
                    Kind::Wood(_) => (2.0, 0x0e070c),
                    Kind::Oil | Kind::Shell | Kind::Ground => continue,
                };
                let (deform, wob) = self.deform(&u, ni, prim.kind, prim.half);
                // the pen gives up on it as it goes into the dark
                let gnawed = if let Kind::Bacon(_) = prim.kind { self.gnawed(ni, prim.half.x) } else { Vec2::ZERO };
                let taken = gnawed.y;
                u.v2("uGnaw", gnawed).f("uDusk", taken);
                u.v4("uDeform", deform).v2("uWob", wob).f("uWidth", w * dpr * (1. - smooth(0.3, 0.7, taken))).v3("uCol", srgb(col));
                prim.mesh.draw(gl, GL::TRIANGLES);
            }
        }
        u.v3("uSmear", Vec3::ZERO).v2("uWob", Vec2::ZERO).v2("uGnaw", Vec2::ZERO).f("uDusk", 0.);
        for (s, ni, prim, model) in self.scraps() {
            let (w, col) = match prim.kind { Kind::Bacon(_) => (1.9, 0x3d0f18), Kind::Egg(_) => (1.8, 0x4a2014), _ => (1.6, 0x7a2c06) };
            let (bite, way) = s.bite();
            u.v4("uBite", Vec4::from_array(bite)).v2("uBiteWay", way).m4("uModel", &model).m3("uNrmMV", &Mat3::from_mat4(view * model).inverse().transpose())
                .v4("uDeform", self.stiff(ni, prim)).f("uWidth", w * dpr).v3("uCol", srgb(col));
            prim.mesh.draw(gl, GL::TRIANGLES);
        }
        u.v4("uBite", Vec4::ZERO).v3("uLimbUp", Vec3::X);
        let raid = !guests.spans.is_empty();
        let mut whose = None;
        if (day > 0. || fading) && !(cast.is_empty() && guests.kept.is_empty()) { gl.enable(GL::BLEND); }
        u.v3("uHorizon", f.sky.horizon).f("uDay", day);
        u.f("uCutaway", cutaway).f("uOpacity", opacity);
        for (i, (p, pose)) in cast.iter().chain(&guests.kept).enumerate() {
            let mine = guests.whose(i);
            if let Some(r) = mine.filter(|r| whose != Some(r.square)) { u.v3("uLimbUp", r.square); whose = Some(r.square); }
            // the pen each part is drawn with, and where it fades into the distance
            let (w, col) = if p.part >= thief::swag::FIRST && (raid || i >= cast.len()) {
                if raid { u.v3("uLimbUp", Vec3::X); }
                gl.front_face(GL::CCW);
                thief::swag::INK[(p.part - thief::swag::FIRST) as usize]
            } else if toast.is_some() && p.part >= toast::FIRST_PROP as f32 {
                gl.front_face(pose.winding());
                toast::INK[p.part as usize - toast::FIRST_PROP]
            } else if camper && p.part >= 6. {
                gl.front_face(pose.winding());
                firewood::INK[p.part as usize - 6]
            } else if camper && i >= boots {
                gl.front_face(pose.winding());
                [(1.42, 0x431820), (0.55, 0x8b4034), (1.9, 0x151324), (1.25, 0x211528), (0.65, 0x3c1e1a), (0.65, 0x120e1c)][p.part as usize]
            } else if shelter.is_some() {
                gl.front_face(pose.winding());
                owl::INK[p.part as usize]
            } else if fish.is_some() {
                gl.front_face(pose.winding());
                fish::INK[p.part as usize]
            } else if nap.is_some() {
                gl.front_face(pose.winding());
                pets::INK[p.part as usize % pets::INK.len()]
            } else if raid {
                [(1.9, 0x1c1220), (2.1, 0x1c1220), (1.9, 0x1c1220), (1.7, 0x0c070e), (1.9, 0x1c1220), (1.9, 0x1c1220), (1.4, 0x0c070e), (1.3, 0x0c070e), (0.5, 0x6a5a60)][p.part as usize]
            } else {
                [(2.3, 0x1a0c10), (2.3, 0x0b070f), (1.1, 0x4a0f10), (1.0, 0x4a2a10), (1.7, 0x3a2430), (2.1, 0x141414)][p.part as usize]
            };
            let far = if i >= cast.len() { 0. } else if raid { mine.map_or(pose.wob.y, |r| r.dim) } else {
                nap.map_or_else(|| shelter.map(|v| v.dusk()).or(fish.map(|v| v.dusk())).unwrap_or(0.), |_| pose.flop.x)
            };
            // thinner for the small ones, or they'd be all outline
            let w = mine.map_or(w, |r| w * (0.45 + 0.55 * r.girth / thief::GROWN));
            pose.send(&u);
            u.m3("uNrmMV", &Mat3::from_mat4(view * pose.model).inverse().transpose());
            u.f("uWidth", w * dpr).v3("uCol", srgb(col)).f("uDusk", far);
            p.mesh.draw(gl, GL::TRIANGLES);
        }
        u.f("uCutaway", 0.).f("uOpacity", 0.);
        gl.front_face(GL::CCW);
        gl.cull_face(GL::BACK);
        gl.disable(GL::BLEND);
    }

    fn draw_firefly(&self, f: &Frame) {
        let Some(v) = self.reply() else { return };
        let (gl, green, gold) = (&self.gl, f.green, f.gold);
        gl.disable(GL::CULL_FACE);
        let (model, wing) = v.insect(green.truncate());
        self.p.beetle.bind(gl).m4("uViewProj", &f.vp).m4("uModel", &model)
            .v3("uCam", f.cam).v3("uHorizon", f.sky.horizon).f("uWing", wing).f("uLight", green.w).f("uFade", v.fade());
        self.beetle.draw(gl, GL::TRIANGLES);

        gl.enable(GL::BLEND);
        gl.blend_func(GL::ONE, GL::ONE);
        gl.depth_mask(false);
        let glow = self.p.glow.bind(gl);
        glow.m4("uView", &f.view).m4("uProj", &f.proj);
        let light = |source: Vec4, radius: f32, core: f32, tint: Vec3| {
            if source.w <= 0.0 { return; }
            glow.v4("uSource", source).f("uRadius", radius).f("uCore", core).v3("uTint", tint);
            self.quad.draw(gl, GL::TRIANGLES);
        };
        let lime = Vec3::new(0.49, 1.0, 0.092);
        light(green, 0.49, 0.11, lime);
        light(gold, 0.36 + 0.11 * gold.w, 0.145, Vec3::new(1.0, 0.52, 0.043));
        for (mote, size) in v.echoes() { light(mote, 0.39 * size, 0.094, lime); }
        gl.depth_mask(true);
        gl.disable(GL::BLEND);
        gl.enable(GL::CULL_FACE);
    }

    /// The sheet, wet spots, beads and streaks use the scene's own depth and antialiasing. They come before the flame
    /// so his face stays legible.
    fn draw_weather(&mut self, f: &Frame, mut pitch: tarp::Pitch) {
        let gl = &self.gl;
        let shelter = self.visit.as_ref().and_then(Guest::owl);
        gl.disable(GL::CULL_FACE);
        gl.enable(GL::BLEND);
        gl.blend_func_separate(GL::SRC_ALPHA, GL::ONE_MINUS_SRC_ALPHA, GL::ZERO, GL::ONE);
        gl.depth_mask(false);
        if let Some(v) = shelter { pitch.leak = v.leak(); }
        self.tarp.draw(gl, &f.vp, f.cam, &self.weather, &pitch, f.sky.day);
        gl.depth_mask(false);
        self.spray.draw(gl, &self.rain, &f.sky, &f.vp, f.cam, f.right, shelter);
        gl.enable(GL::CULL_FACE);
        gl.disable(GL::BLEND);
    }

    /// Flatten the samples, so the fire can see how far away everything is.
    fn resolve(&self, rt: &Targets) {
        let (gl, w, h) = (&self.gl, self.size.w, self.size.h);
        gl.bind_framebuffer(GL::READ_FRAMEBUFFER, Some(&rt.msaa.fb));
        let blit = |from: u32, to: &WebGlFramebuffer, mask: u32| {
            gl.read_buffer(from);
            gl.bind_framebuffer(GL::DRAW_FRAMEBUFFER, Some(to));
            gl.blit_framebuffer(0, 0, w, h, 0, 0, w, h, mask, GL::NEAREST);
        };
        blit(GL::COLOR_ATTACHMENT1, &rt.glow.fb, GL::COLOR_BUFFER_BIT);
        blit(GL::COLOR_ATTACHMENT0, &rt.scene.fb, GL::COLOR_BUFFER_BIT);
        blit(GL::COLOR_ATTACHMENT0, &rt.deep, GL::DEPTH_BUFFER_BIT);
    }

    /// The fire, marched small, then laid over the scene with his face on it.
    fn draw_fire(&mut self, rt: &Targets, f: &Frame) {
        let (gl, w, h, tt) = (&self.gl, self.size.w, self.size.h, self.time);
        let gift = self.visit.as_ref().and_then(Guest::firewood);
        let toast = self.visit.as_ref().and_then(Guest::toast);
        let shelter = self.visit.as_ref().and_then(Guest::owl);
        let body = &self.nodes[self.i_body];
        let squash = body.s / body.bs;
        let fwd = (f.target - f.cam).normalize();
        gl.disable(GL::DEPTH_TEST);
        gl.depth_mask(false);
        gl.cull_face(GL::FRONT);
        gl.active_texture(GL::TEXTURE1);
        gl.bind_texture(GL::TEXTURE_2D, Some(&rt.depth));
        gl.bind_framebuffer(GL::FRAMEBUFFER, Some(&rt.flat));
        gl.enable(GL::BLEND);
        gl.disable(GL::CULL_FACE);
        self.p.dust.bind(gl).v3("uHorizon", f.sky.horizon).f("uDay", f.sky.day);
        self.dust.draw(gl, &self.p.dust, &f.view, &f.proj, true, self.fire_level(), tt);
        gl.enable(GL::CULL_FACE);
        gl.active_texture(GL::TEXTURE3);
        gl.bind_texture(GL::TEXTURE_3D, Some(&self.noise));
        let shared = |p: &Prog| {
            p.bind(gl)
                .m4("uViewProj", &f.vp)
                .i("uDepth", 1)
                .i("uNoise", 3)
                .v3("uCam", f.cam)
                .v3("uFwd", fwd)
                .v2("uNF", NEAR_FAR)
                .f("uScale", self.size.fire_scale)
                .v3("uBody", body.world.transform_point3(Vec3::ZERO))
                .v3("uSquash", squash)
                .v2("uAim", self.face.aim)
                .f("uTime", tt)
                .f("uFlare", self.flare);
        };

        gl.bind_framebuffer(GL::FRAMEBUFFER, Some(&rt.fire.fb));
        gl.viewport(0, 0, rt.fire.w, rt.fire.h);
        // mixed into the last frame's fire, as a shutter would, unless the camera has moved since
        let seen = (f.cam, f.target);
        // a slow drift moves the picture by less than a pixel or two a frame, and may carry the mix along
        let moved = match self.seen {
            Some((c, t)) => c.distance(f.cam) + t.distance(seen.1),
            _ => 1.0,
        };
        self.seen = Some(seen);
        let keep = (-self.dt * 36.0).exp() * (1.0 - smooth(0.010, 0.030, moved));
        if keep <= 0.0 {
            gl.clear_bufferfv_with_f32_array(GL::COLOR, 0, &[0.0; 4]);
        }
        gl.enable(GL::BLEND);
        gl.blend_color(0.0, 0.0, 0.0, 1.0 - keep);
        gl.blend_func(GL::CONSTANT_ALPHA, GL::ONE_MINUS_CONSTANT_ALPHA);
        shared(&self.p.fire);
        let u = self.p.fire.bind(gl);
        let far = self.mender.is_some() || f.puff.w > 0.0 || gift.is_some();
        let gentle = gift.map_or_else(|| toast.map_or(0., |v| v.gentle()), |v| v.gentle());
        u.v4("uKindling", f.kindling).v2("uWicks", Vec2::new(self.beds[0].wick, self.beds[1].wick))
            .f("uGentle", shelter.map_or(gentle, |v| v.warmth()));
        u.v4("uBreath", f.puff).v4("uTail", f.tail).f("uPinch", if self.reply().is_some() { 1.0 } else { 0.0 });
        let bx = if far { &self.fire_box_wide } else { &self.fire_box };
        u.v3("uBoxMin", if far { flame::WIDE_MIN } else { flame::MIN })
            .v3("uBoxMax", if far { flame::WIDE_MAX } else { flame::MAX })
            .v3("uPan", self.nodes[self.i_pan].world.transform_point3(Vec3::ZERO))
            .v3("uHeart", self.face.o - self.face.f * 0.38 - Vec3::Y * 0.10)
            .f("uHot", self.expr.heat)
            .f("uGust", self.gust)
            .f("uHush", self.visit.as_ref().and_then(|v| v.thief()).map_or(0.0, |v| v.hush()))
            .f("uJitter", ((self.frames % 1024) as f32 * 0.618_034).fract())
            .f("uFlick", self.fire_level())
            .v2("uPuff", self.expr.puff)
            .v4("uLog0", self.logs[0])
            .v4("uLog1", self.logs[1]);
        let (a0, a1) = (&self.arms[0], &self.arms[1]);
        u.v3("uArmS0", a0.s)
            .v3("uArmC0", a0.c)
            .v3("uArmH0", a0.hand)
            .v3("uArmD0", a0.d)
            .v3("uArmP0", a0.p)
            .v3("uArmQ0", a0.q)
            .v3("uArmS1", a1.s)
            .v3("uArmC1", a1.c)
            .v3("uArmH1", a1.hand)
            .v3("uArmD1", a1.d)
            .v3("uArmP1", a1.p)
            .v3("uArmQ1", a1.q)
            .v2("uArmG", Vec2::new(a0.grip, a1.grip))
            .v2("uArmE", Vec2::new(a0.ext, a1.ext));
        bx.draw(gl, GL::TRIANGLES);

        gl.bind_framebuffer(GL::FRAMEBUFFER, Some(&rt.flat));
        gl.viewport(0, 0, w, h);
        gl.blend_func(GL::ONE, GL::ONE_MINUS_SRC_ALPHA);
        gl.active_texture(GL::TEXTURE2);
        gl.bind_texture(GL::TEXTURE_2D, Some(&rt.fire.tex));
        shared(&self.p.fire_over);
        let u = self.p.fire_over.bind(gl);
        u.i("uFire", 2)
            // world size of a pixel, one unit away
            .f("uPix", 2.0 * (self.fov * 0.5).tan() / h as f32)
            .v3("uBodyR", BODY_RAD)
            .v3("uFaceR", self.face.r)
            .v3("uFaceU", self.face.u)
            .v3("uFaceO", self.face.o)
            .f("uFaceS", FACE_SIZE);
        let e = &self.expr;
        let open = e.open * self.lid;
        u.v4("uEyeA", Vec4::new(open.x, open.y, e.low.x, e.low.y))
            .v4("uEyeB", Vec4::new(e.slant.x, e.slant.y, e.size.x, e.size.y))
            .v4("uIris", Vec4::new(e.gaze.x, e.gaze.y, e.iris, e.pupil))
            .v4("uMode", Vec4::new(e.arc, e.spiral, e.shock, e.squeeze))
            .v4("uBrow", e.brow)
            .v4("uMouthA", Vec4::new(e.wide, e.smile, e.gape + self.mumble * 0.10, e.round))
            .v4("uMouthB", Vec4::new(e.skew, e.wave, e.teeth, e.fang))
            .v4("uMark", Vec4::new(e.blush, e.sweat, e.vein, e.drool))
            .v4("uMark2", Vec4::new(e.bubble, e.shine, self.spin, self.mumble_phase))
            .v3("uFaceT", Vec3::new(e.tilt, self.face_off.x, self.face_off.y));
        bx.draw(gl, GL::TRIANGLES);
        gl.disable(GL::CULL_FACE);
        self.dust.draw(gl, &self.p.dust, &f.view, &f.proj, false, self.fire_level(), tt);
        gl.enable(GL::CULL_FACE);
        for unit in [GL::TEXTURE1, GL::TEXTURE2, GL::TEXTURE0] {
            gl.active_texture(unit);
            gl.bind_texture(GL::TEXTURE_2D, None);
        }
        gl.active_texture(GL::TEXTURE0);
        gl.cull_face(GL::BACK);
        gl.bind_framebuffer(GL::FRAMEBUFFER, Some(&rt.deep));
        gl.enable(GL::DEPTH_TEST);
    }

    /// Everything see-through that isn't fire.
    fn draw_steam_and_sparks(&mut self, f: &Frame) {
        let (gl, tt) = (&self.gl, self.time);
        let toast = self.visit.as_ref().and_then(Guest::toast);
        let shelter = self.visit.as_ref().and_then(Guest::owl);
        gl.enable(GL::BLEND);
        gl.depth_mask(false);
        gl.disable(GL::CULL_FACE);

        // grease beads on the bacon (ride with the pan)
        gl.blend_func_separate(GL::SRC_ALPHA, GL::ONE_MINUS_SRC_ALPHA, GL::ZERO, GL::ONE);
        let scale = self.size.h as f32 / (2.0 * (self.fov * 0.5).tan());
        let pan_w = self.nodes[self.i_pan].world;
        let u = self.p.points.bind(gl);
        u.m4("uView", &f.view).m4("uProj", &f.proj).f("uTime", tt).f("uScale", scale).f("uHeat", f.heat).v3("uOnS", f.bacon).f("uBurst", self.burst_at);
        u.m4("uModel", &pan_w).f("uMode", 3.0);
        if let Some(m) = &self.beads { m.draw(gl, GL::POINTS); }

        // steam
        let u = self.p.steam.bind(gl);
        let cam_up = Vec3::new(f.view.x_axis.y, f.view.y_axis.y, f.view.z_axis.y);
        u.m4("uViewProj", &f.vp).v3("uRight", f.right).v3("uUp", (cam_up + Vec3::Y * 0.35).normalize()).f("uTime", tt);
        let wind = self.weather.wind;
        let breeze = Vec3::new(wind.x, 0., wind.y) * 0.36;
        u.v3("uBreeze", breeze - shelter.map_or(Vec3::ZERO, |v| v.right() * v.wind() * 0.72));
        let steam_op = 0.20 * (1.0 + 1.1 * self.boost);
        for pl in &self.plumes {
            u.v3("uCenter", pl.pos).v2("uSize", Vec2::new(pl.w, pl.h)).f("uSeed", pl.seed).f("uAspect", pl.w / pl.h).f("uOpacity", steam_op);
            self.quad.draw(gl, GL::TRIANGLES);
        }

        if let Some((centres, opacity)) = toast.and_then(Toast::plumes) {
            for (i, at) in centres.into_iter().enumerate() {
                u.v3("uCenter", at).v2("uSize", Vec2::new(0.65, 0.97)).f("uSeed", 1.5 + 0.83*i as f32)
                    .f("uAspect", 0.67).f("uOpacity", opacity);
                self.quad.draw(gl, GL::TRIANGLES);
            }
        }

        if let Some((at, opacity)) = self.visit.as_ref().and_then(Guest::fish).and_then(Flop::smoke) {
            u.v3("uCenter", at).v2("uSize", Vec2::new(0.9, 1.15)).f("uSeed", 4.1).f("uAspect", 0.78).f("uOpacity", opacity);
            self.quad.draw(gl, GL::TRIANGLES);
        }

        // splashes, shell chips, crumbs and sparks
        self.fx.draw(gl, &self.p.fx, &f.view, &f.proj, scale);

        // additive sparks + embers + poke burst (they glow)
        gl.blend_func(GL::ONE, GL::ONE);
        let u = self.p.points.bind(gl);
        // The pan transform and frame uniforms are still set from the grease beads.
        u.f("uMode", 1.0);
        if let Some(m) = &self.sparks { m.draw(gl, GL::POINTS); }
        u.m4("uModel", &Mat4::IDENTITY).f("uMode", 0.0);
        if let Some(m) = &self.embers { m.draw(gl, GL::POINTS); }
        u.f("uMode", 2.0);
        if let Some(m) = &self.burst { m.draw(gl, GL::POINTS); }

        gl.depth_mask(true);
        gl.disable(GL::BLEND);
        gl.disable(GL::DEPTH_TEST);
    }

    /// Bloom, then the film finish on its way to the screen.
    fn finish(&self, rt: &Targets, f: &Frame) {
        let (gl, w, h, tt) = (&self.gl, self.size.w, self.size.h, self.time);
        gl.bind_vertex_array(Some(&self.empty));
        gl.active_texture(GL::TEXTURE0);

        let pass = |dst: &Target, prog: &Prog, src: &Target, dir: Option<Vec2>| {
            gl.bind_framebuffer(GL::FRAMEBUFFER, Some(&dst.fb));
            gl.viewport(0, 0, dst.w, dst.h);
            let u = prog.bind(gl);
            gl.bind_texture(GL::TEXTURE_2D, Some(&src.tex));
            u.i("uTex", 0);
            if let Some(d) = dir {
                u.v2("uDir", d);
            }
            gl.draw_arrays(GL::TRIANGLES, 0, 3);
        };
        pass(&rt.half_a, &self.p.bright, &rt.glow, None);
        for _ in 0..2 {
            pass(&rt.half_b, &self.p.blur, &rt.half_a, Some(Vec2::new(1.4 / rt.half_a.w as f32, 0.0)));
            pass(&rt.half_a, &self.p.blur, &rt.half_b, Some(Vec2::new(0.0, 1.4 / rt.half_a.h as f32)));
        }
        pass(&rt.q_a, &self.p.blur, &rt.half_a, Some(Vec2::new(1.0 / rt.half_a.w as f32, 0.0)));
        for _ in 0..2 {
            pass(&rt.q_b, &self.p.blur, &rt.q_a, Some(Vec2::new(2.0 / rt.q_a.w as f32, 0.0)));
            pass(&rt.q_a, &self.p.blur, &rt.q_b, Some(Vec2::new(0.0, 2.0 / rt.q_a.h as f32)));
        }

        gl.bind_framebuffer(GL::FRAMEBUFFER, None);
        gl.viewport(0, 0, w, h);
        let u = self.p.comp.bind(gl);
        gl.active_texture(GL::TEXTURE0);
        gl.bind_texture(GL::TEXTURE_2D, Some(&rt.scene.tex));
        gl.active_texture(GL::TEXTURE1);
        gl.bind_texture(GL::TEXTURE_2D, Some(&rt.half_a.tex));
        gl.active_texture(GL::TEXTURE2);
        gl.bind_texture(GL::TEXTURE_2D, Some(&rt.q_a.tex));
        u.i("uScene", 0).i("uB1", 1).i("uB2", 2).f("uStrength", 0.50 - 0.18 * f.sky.day + 0.14 * self.flare).f("uTime", tt).f("uDpr", f.dpr);
        gl.draw_arrays(GL::TRIANGLES, 0, 3);
        for unit in [GL::TEXTURE2, GL::TEXTURE1, GL::TEXTURE0] {
            gl.active_texture(unit);
            gl.bind_texture(GL::TEXTURE_2D, None);
        }
    }
}
