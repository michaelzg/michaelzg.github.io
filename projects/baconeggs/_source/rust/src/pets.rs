//! Two places by the fire. The first paw in the clearing fixes the stage in
//! world space. A later orbit can look over their shoulders at the fire.
mod coat;

use glam::{vec3, Mat3, Mat4, Vec2, Vec3, Vec4};
use web_sys::{WebGl2RenderingContext as GL, WebGlBuffer};

use crate::face::Mood;
use crate::guest::{keys, Cue, Look, GROUND};
use crate::{assets, gfx, shaders, smooth, sound, Piece, Pose, PI, TAU};

pub const KIND: usize = 5;
const DUSK: (f32, f32) = (4.15, 6.4);
// Head, ear, nose, whiskers and the moving coat, in shader order.
pub const INK: [(f32, u32); 5] =
    [(1.55, 0x29131e), (1.5, 0x241222), (1.1, 0x120919), (0.36, 0x6e4c52), (1.65, 0x22111e)];
const END: f32 = 36.;

fn hold(t: f32, a: f32, b: f32, c: f32, d: f32) -> f32 {
    smooth(a, b, t) * (1. - smooth(c, d, t))
}

pub struct Nap {
    pub t: f32,
    stage: Mat4,
    pitch: f32,
    room: f32,
    reduced: bool,
}

impl Nap {
    pub fn new(theta: f32, phi: f32, radius: f32, reduced: bool) -> Self {
        // The ring is oblong. Leave more room for the backs of the animals
        // when the first view looks down the long axis of the logs.
        let depth = 2.98 + 0.46 * theta.sin().abs();
        Self {
            t: 0.,
            stage: Mat4::from_rotation_y(theta) * Mat4::from_translation(vec3(0., GROUND, depth)),
            pitch: phi.clamp(1.02, 1.13) - phi,
            room: (10.85 - radius).max(0.),
            reduced,
        }
    }

    pub fn step(&mut self, dt: f32) -> Vec<Cue> {
        let before = self.t;
        self.t += dt;
        // A few audible pawfalls on the approach and on the way out.
        [1.85, 2.98, 3.86, 4.83, 30.7, 31.76, 32.85, 33.62]
            .into_iter()
            .filter(|&at| before < at && at <= self.t)
            .map(|_| Cue::Foley(sound::PATTER))
            .collect()
    }

    pub fn over(&self) -> bool {
        self.t >= END
    }

    pub fn wide(&self) -> f32 {
        // Reduced motion cuts to a still composition on explicit request.
        if self.reduced {
            1.
        } else {
            hold(self.t, 0., 2.65, 33.3, END)
        }
    }

    pub fn pitch(&self) -> f32 {
        self.pitch * self.wide()
    }

    pub fn framing(&self, aspect: f32, target: Vec3, radius: f32, view: Vec2) -> (Vec3, f32) {
        let k = self.wide();
        let close = if self.reduced { 0. } else { hold(self.t, 8., 13., 25., 29.) };
        let focus = self.center() * 0.44 + Vec3::Y * 0.37;
        // In portrait leave room for the wag until the tails fold in.
        let wide = 1.5 * (1. - smooth(1., 1.25, aspect)) * (k - close);
        let distance = (radius + self.room * k + wide - 0.54 * close).clamp(crate::ZOOM.0, crate::ZOOM.1);
        let target = target.lerp(focus, k) + self.right() * (0.2 * wide);
        // Frame the two tails and paws even after orbiting to the side.
        // Use the endpoints of the wag, not the tip on each frame.
        let tucked = if self.reduced { 0. } else { hold(self.t, 11., 13., 25., 27.) };
        let points = [
            vec3(-2.20 + 0.55 * tucked, 0.9, 0.48),
            vec3(3.42 - 1.57 * tucked, 0.90, 0.92),
            vec3(-1.66, 0., 1.04), vec3(1.94, 0., 1.20),
            vec3(0., 1.75, -0.60),
        ].map(|p| self.stage.transform_point3(p));
        let fit = crate::frame_radius(view, aspect, target, points);
        (target, distance + k * (fit - distance).max(0.))
    }

    pub fn center(&self) -> Vec3 {
        self.stage.w_axis.truncate()
    }
    pub fn right(&self) -> Vec3 {
        self.stage.x_axis.truncate()
    }

    pub fn turn(&self) -> f32 {
        keys(
            &[
                (0., 0.),
                (1.2, -0.86),
                (2.65, -0.5),
                (3.42, 0.88),
                (5.9, 0.),
                (26., 0.),
                (28., -0.38),
                (30., -0.7),
                (31.8, 0.73),
                (34.3, 0.),
            ],
            self.t,
        )
    }

    pub fn mind(&self) -> (Mood, Look) {
        let mood = match self.t {
            t if t < 3.2 => Mood::Wonder,
            t if t < 6.45 => Mood::Tender,
            t if t < 8.1 => Mood::Happy,
            t if t < 14. => Mood::Tender,
            t if t < 20. => Mood::Nestled,
            t if t < 25.5 => Mood::Sleepy,
            t if t < 27. => Mood::Wonder,
            t if t < 34. => Mood::Tender,
            _ => return (Mood::Content, Look::You),
        };
        (mood, Look::At(self.center() + self.right() * (self.turn() * 2.6) + Vec3::Y * 0.47))
    }

    fn root(&self, dog: bool) -> Mat4 {
        let scale = if dog { vec3(-1.18, 1.18, 1.18) } else { Vec3::splat(0.96) };
        self.stage * Mat4::from_scale(scale) * path(self.t, dog)
    }

    // Fade each animal as a unit. Measuring every vertex separately leaves
    // a head or tail behind as the rest of the body crosses the tree line.
    pub fn dusk(&self, dog: bool) -> f32 {
        let at = self.root(dog).w_axis;
        smooth(DUSK.0, DUSK.1, at.x.hypot(at.z))
    }

    pub fn shadows(&self) -> [Vec4; 2] {
        [false, true].map(|dog| {
            let m = self.root(dog);
            let a = m.transform_point3(vec3(-0.57, 0., 0.));
            let b = m.transform_point3(vec3(0.61, 0., 0.));
            Vec4::new(a.x, a.z, b.x, b.z)
        })
    }
}

// Local +X leads on the walk in, +Z faces the viewer. A half turn on
// little steps brings the nose round first, then the hindquarters follow.
fn path(t: f32, dog: bool) -> Mat4 {
    let t = if dog { t - 1.45 } else { t };
    let arrive = smooth(-0.55, 4.7, t);
    let turn = smooth(28.75, 30.65, t);
    let leave = smooth(29.95, 34.4, t);
    let x = -1.035 + 0.14 * hold(t, 8.1, 10.8, 25.8, 27.1) - 6.35 * (1. - arrive) - 0.27 * turn - 6.45 * leave;
    let z = 0.36 * (1. - arrive) + 0.36 * turn + 0.32 * leave;
    Mat4::from_translation(vec3(x, 0., z)) * Mat4::from_rotation_y(-PI * turn)
}

struct Animal {
    dog: bool,
    t: f32,
    curl: f32,
    chest: Vec3,
    hip: Vec3,
    head: Mat4,
    ear: f32,
    lids: f32,
    breath: f32,
    tail: f32,
    wag: f32,
    stretch: f32,
}

impl Animal {
    fn new(t: f32, dog: bool, reduced: bool) -> Self {
        // The dog flops down first. The kitten kneads twice before it
        // commits. On waking, the hips come up in a long bow.
        let bed = if dog { t } else { t - 1.2 };
        let wake = if dog { t - 1.45 } else { t };
        let rest = |a, b, c, d| smooth(a, b, bed) * (1. - smooth(c, d, wake));
        let curl = rest(8.6, 11.1, 25.9, 27.4);
        let hind = rest(8.5, 9.95, 26., 26.95);
        let down = rest(9.45, 10.85, 27., 28.2);
        let chin = rest(10.22, 11.9, 25.45, 26.1);
        let stretch = hold(wake, 26.1, 27., 27.36, 28.35);
        let meet = hold(t, 5.78, 6.56, 6.83, 7.33);
        let sniff = hold(t, 7.15, 7.86, 8.36, 9.23);
        let stride = Self::stride(dog);
        let pace = TAU * t / stride;
        let moving = 1. - hold(wake, 3.42, 4.75, 28.72, 29.8);
        let energy = if reduced { 0.38 } else { 1. };
        let step = moving * (2. * pace).cos() * energy;
        let breath = (t * if dog { 1.63 } else { 2.1 }).sin() * energy;
        let hip = vec3(-0.39 + 0.083 * curl, 0.69 - 0.375 * hind + 0.029 * step + 0.055 * stretch, 0.259 * curl);
        let chest = vec3(
            0.36 + 0.051 * curl + 0.105 * stretch,
            0.68 - 0.39 * down + 0.022 * step + 0.014 * breath,
            0.12 * curl,
        );
        let mut at = vec3(0.555 + 0.075 * stretch, 0.95 + 0.023 * step + 0.012 * breath, 0.);
        at.y += 0.068 * sniff - 0.25 * down + 0.035 * stretch;
        at = at.lerp(if dog { vec3(0.545, 0.785, 0.) } else { vec3(0.66, 0.955, 0.) }, meet);
        at = at.lerp(vec3(0.46 + 0.032 * stretch, 0.67, 0.447), curl);
        at.y -= chin * (0.264 - breath * 0.006);
        let peek = hold(t, 1.7, 2.9, 4., 4.85);
        let yaw = 1.34 + 0.23 * meet + 0.86 * sniff
            - (if dog { 0.22 } else { 0.74 }) * peek
            - 1.76 * curl
            - 0.74 * stretch
            - 0.45 * hold(wake, 28.22, 28.95, 29.55, 30.8);
        let pitch = -0.10 - 0.28 * sniff + 0.12 * meet + 0.045 * step - 0.13 * curl + 0.083 * chin + 0.23 * stretch;
        let roll = -0.12 * curl + 0.16 * peek + 0.13 * sniff + 0.23 * hold(wake, 25.6, 26., 26.24, 26.8);
        let head = Mat4::from_translation(at)
            * Mat4::from_rotation_y(yaw)
            * Mat4::from_rotation_x(pitch)
            * Mat4::from_rotation_z(roll);
        let blink = |at| hold(t, at, at + 0.1, at + 0.14, at + 0.26);
        let shut = rest(10.87, 11.78, 25.17, 25.72);
        let lids = (1. - shut)
            * (1. - blink(if dog { 5.04 } else { 3.49 }))
            * (1. - 0.9 * meet)
            * (1. - 0.83 * stretch)
            * (1. - blink(if dog { 9. } else { 9.85 }));
        let flick = hold(bed, 17.1, 17.22, 17.27, 17.6) + hold(wake, 24.75, 24.89, 25.2, 25.54);
        let ear = (if dog { 0.13 * step + 0.22 * stretch } else { 0.05 * peek - 0.21 * chin }) + 0.28 * flick * energy;
        let tail = rest(9.38, 11.87, 25.73, 27.);
        let wag = energy * (0.75 + 0.25 * (t * 2.).sin());
        Self { dog, t, curl, chest, hip, head, ear, lids, breath, tail, wag, stretch }
    }

    fn stride(dog: bool) -> f32 {
        if dog {
            0.52
        } else {
            0.58
        }
    }

    fn ear(&self, side: f32) -> Mat4 {
        let hinge = if self.dog { vec3(0.252, 0.155, -0.04) } else { vec3(0.205, 0.15, 0.01) };
        self.head
            * Mat4::from_scale(vec3(side, 1., 1.))
            * Mat4::from_translation(hinge)
            * Mat4::from_rotation_z(self.ear * if side > 0. { 1. } else { 0.68 })
    }

    // Sample the path at successive planted contacts. During stance the
    // paw stays at that world point, even while the spine turns past it.
    fn paw(&self, front: bool, side: f32) -> Vec3 {
        let period = Self::stride(self.dog);
        let phase = self.t / period
            + if front {
                0.
            } else if self.dog {
                0.5
            } else {
                0.66
            }
            + if side > 0. { 0.5 } else { 0. };
        let u = (phase + 0.25).fract();
        let mid = self.t + (0.25 - u) * period;
        let plant = |t| path(t, self.dog).transform_point3(vec3(if front { 0.41 } else { -0.36 }, 0.073, 0.158 * side));
        let (a, b) = (plant(mid), plant(mid + period));
        let swing = smooth(0.51, 1., u);
        let mut p = path(self.t, self.dog).inverse().transform_point3(a.lerp(b, swing));
        p.y += (swing * PI).sin() * 0.12 * (a.distance(b) * 3.).min(1.);
        let tucked =
            if front { vec3(0.44 + side * 0.098, 0.073, 0.59) } else { vec3(0.017, 0.073, 0.09 * side + 0.284) };
        p = p.lerp(tucked, self.curl);
        if front {
            p.x += 0.29 * self.stretch;
            if !self.dog {
                p.y += hold(self.t, 8.85, 9.2, 10.21, 10.73) * 0.076 * (side * (self.t * 8.).cos()).max(0.);
            }
        }
        p
    }
}

pub struct Pair {
    heads: Vec<Piece>,
    bodies: [(Piece, WebGlBuffer); 2],
    paint: gfx::Prog,
}

impl Pair {
    pub fn load(gl: &GL, bytes: &[u8]) -> Result<Self, String> {
        let file = assets::load(bytes)?;
        let mut heads = vec![];
        let parts = [
            (0., "CatHead"),
            (1., "CatEar"),
            (2., "CatNose"),
            (3., "CatWhiskers"),
            (5., "DogHead"),
            (6., "DogEar"),
            (7., "DogNose"),
        ];
        for (part, name) in parts {
            let p =
                file.meshes.iter().flatten().find(|p| p.material == name).ok_or_else(|| format!("missing {name}"))?;
            let uv = p.uv.as_ref().ok_or("missing coat coordinates")?;
            let mesh = gfx::mesh(
                gl,
                &[(0, 3, p.pos.as_flattened()), (1, 3, p.nrm.as_flattened()), (2, 2, uv.as_flattened())],
                Some(&p.idx),
            );
            heads.push(Piece { mesh, part });
        }
        let template = coat::Coat::pose(&Animal::new(0., false, false), true);
        let bodies = [4., 9.].map(|part| {
            let (mesh, stream) = gfx::moving_mesh(gl, &template.indices, template.vertices.len());
            (Piece { mesh, part }, stream)
        });
        let paint = gfx::program(gl, "pets", &shaders::cel_vs(), &shaders::pets_fs())?;
        Ok(Self { heads, bodies, paint })
    }

    pub fn cast<'a>(&'a self, gl: &GL, nap: &Nap, out: &mut Vec<(&'a Piece, Pose)>) {
        let rigid = |model| Pose { model, deform: Vec4::ZERO, wob: Vec2::ZERO, flop: Vec3::ZERO, limb: Mat3::IDENTITY };
        for dog in [false, true] {
            // Omit the depth and shadow passes too when the pet is gone.
            if nap.dusk(dog) >= 1. { continue; }
            let root = nap.root(dog);
            let animal = Animal::new(nap.t, dog, nap.reduced);
            let body = coat::Coat::pose(&animal, false);
            let (piece, stream) = &self.bodies[dog as usize];
            gl.bind_buffer(GL::ARRAY_BUFFER, Some(stream));
            // No allocation between borrowing wasm memory and the upload.
            let data = unsafe { js_sys::Float32Array::view(body.vertices.as_flattened()) };
            gl.buffer_sub_data_with_i32_and_array_buffer_view(GL::ARRAY_BUFFER, 0, &data);
            out.push((piece, rigid(root)));
            for p in self.heads.iter().filter(|p| (p.part >= 5.) == dog) {
                if p.part % 5. == 1. {
                    for side in [-1., 1.] {
                        out.push((p, rigid(root * animal.ear(side))));
                    }
                } else {
                    out.push((p, rigid(root * animal.head)));
                }
            }
        }
    }

    pub fn paint<'a>(&'a self, gl: &'a GL, nap: &Nap) -> gfx::U<'a> {
        let u = self.paint.bind(gl);
        let lids = [false, true].map(|dog| Animal::new(nap.t, dog, nap.reduced).lids);
        u.v2("uLids", lids.into()).v2("uDusk", Vec2::new(nap.dusk(false), nap.dusk(true)));
        u
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{camera_fov, guest::Guest, DEFAULT_PHI, DEFAULT_RADIUS, DEFAULT_TARGET};

    #[test]
    fn the_fire_waits_for_both_visitors_and_reduced_motion_keeps_a_still_view() {
        for (dt, reduced) in [(0.05, false), (1. / 60., true)] {
            let mut visit = Guest::Pets(Nap::new(0.7, 0.84, 8.1, reduced));
            let shot = |v: &Nap| (v.framing(1.4, DEFAULT_TARGET, 8.1, Vec2::new(0.7, 0.84 + v.pitch())), v.pitch());
            let start = shot(visit.pets().unwrap());
            let mut steps = 0;
            while !visit.over() && visit.time() < 37. {
                assert_eq!(visit.kind(), KIND);
                let v = visit.pets().unwrap();
                if reduced {
                    assert_eq!(start, shot(v));
                }
                if (14.0..25.).contains(&v.t) {
                    for dog in [true, false] {
                        let a = Animal::new(v.t, dog, reduced);
                        assert_eq!((a.curl, a.tail, a.lids), (1., 1., 0.));
                        assert!(a.head.w_axis.y < 0.42);
                    }
                }
                steps += visit.step(dt).len();
            }
            assert_eq!(steps, 8);
            assert!((visit.time() - END).abs() < dt + 0.001);
            if !reduced {
                assert_eq!(start, shot(visit.pets().unwrap()));
            }
        }
    }

    #[test]
    fn noses_meet_and_a_planted_paw_holds_its_place() {
        let mut nap = Nap::new(1.8, DEFAULT_PHI, DEFAULT_RADIUS, false);
        nap.t = 6.66;
        let tip = |dog, point| (nap.root(dog) * Animal::new(nap.t, dog, false).head).transform_point3(point);
        let cat = tip(false, vec3(0., -0.08, 0.376));
        let dog = tip(true, vec3(0., -0.063, 0.499));
        assert!(cat.distance(dog) < 0.024);
        for dog in [false, true] {
            let foot = |t| path(t, dog).transform_point3(Animal::new(t, dog, false).paw(true, -1.));
            for stride in [5., 6., 7., 60., 61.] {
                let mid = Animal::stride(dog) * stride;
                assert!(foot(mid - 0.1).distance(foot(mid + 0.1)) < 0.00001);
            }
        }
    }

    #[test]
    fn each_pet_fades_at_the_tree_line_and_keeps_a_paw_down_through_turns() {
        let mut nap = Nap::new(PI * 0.5, DEFAULT_PHI, DEFAULT_RADIUS, false);
        for dog in [false, true] {
            let mut previous = 1.;
            for i in 0..=1080 {
                nap.t = i as f32 / 30.;
                let dusk = nap.dusk(dog);
                if i == 0 || i == 1080 { assert_eq!(dusk, 1.); }
                if nap.t < 6. {
                    assert!(dusk <= previous);
                } else if nap.t < 29. {
                    assert_eq!(dusk, 0.);
                } else {
                    assert!(dusk >= previous);
                }
                previous = dusk;
                let pet = Animal::new(nap.t, dog, false);
                let low = pet.paw(false, -1.).y.min(pet.paw(false, 1.).y);
                assert!((low - 0.073).abs() < 1e-5);
            }
        }
    }

    #[test]
    fn greeting_and_resting_poses_are_grounded_outside_the_ring_and_in_frame() {
        let template = coat::Coat::pose(&Animal::new(0., false, false), true);
        assert!(template.indices.iter().all(|&i| (i as usize) < template.vertices.len()));
        for t in [6.2, 6.66, 7.1, 8., 8.5, 10.5, 16., 28.] {
            for dog in [true, false] {
                let body = coat::Coat::pose(&Animal::new(t, dog, false), false);
                assert_eq!(body.vertices.len(), template.vertices.len());
                assert!(body.vertices.as_flattened().iter().all(|v| v.is_finite()));
                assert!(body.vertices.iter().any(|v| v[1] <= 0.));
                for theta in [0., 0.5 * PI, PI, 1.5 * PI] {
                    let mut nap = Nap::new(theta, DEFAULT_PHI, DEFAULT_RADIUS, false);
                    nap.t = t;
                    for (aspect, yaw) in [(1.78, theta), (1., theta), (0.46, theta), (0.46, theta + PI * 0.5)] {
                        let view = Vec2::new(yaw, DEFAULT_PHI);
                        let (center, r) = nap.framing(aspect, DEFAULT_TARGET, DEFAULT_RADIUS, view);
                        let eye = center
                            + Mat4::from_rotation_y(yaw).transform_vector3(vec3(
                                0.,
                                DEFAULT_PHI.cos(),
                                DEFAULT_PHI.sin(),
                            )) * r;
                        let vp = Mat4::perspective_rh_gl(camera_fov(aspect), aspect, crate::NEAR_FAR.x, crate::NEAR_FAR.y)
                            * Mat4::look_at_rh(eye, center, Vec3::Y);
                        let root = nap.root(dog);
                        for v in &body.vertices {
                            let point = root.transform_point3(Vec3::from_slice(v));
                            assert!(point.y >= GROUND - 0.005);
                            assert!(Vec2::new(point.x, point.z).length() > 2.4);
                            let xy = vp.project_point3(point).truncate();
                            assert!(xy.abs().max_element() < 0.97, "{t}s, {theta}, {aspect}, {xy:?}");
                        }
                    }
                }
            }
        }
    }
}
