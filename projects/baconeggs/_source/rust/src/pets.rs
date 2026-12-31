//! One to four visitors by the fire. The first paw in the clearing fixes the stage in
//! world space. A later orbit can look over their shoulders at the fire.
mod coat;
mod lineup;

use lineup::Lineup;

use glam::{vec3, Mat3, Mat4, Vec2, Vec3, Vec4};
use web_sys::{WebGl2RenderingContext as GL, WebGlBuffer};

use crate::face::Mood;
use crate::guest::{keys, Cue, Look, GROUND};
use crate::{assets, gfx, shaders, smooth, sound, Piece, Pose, Rng, PI, TAU};

pub const KIND: usize = 5;
const DUSK: (f32, f32) = (4.15, 6.4);
// Head, ear, nose, whiskers and the moving coat, in shader order.
pub const INK: [(f32, u32); 5] =
    [(1.55, 0x29131e), (1.5, 0x241222), (1.1, 0x120919), (0.36, 0x6e4c52), (1.65, 0x22111e)];
const EXTRA_SLEEP: f32 = 24.;
const END: f32 = 36. + EXTRA_SLEEP;

// Hold the choreography once everyone is asleep. Breaths and dreaming
// ears keep real time, while the walk out resumes on the same stride.
fn action_time(elapsed: f32) -> f32 {
    elapsed - (elapsed - 21.).clamp(0., EXTRA_SLEEP)
}

fn hold(t: f32, a: f32, b: f32, c: f32, d: f32) -> f32 {
    smooth(a, b, t) * (1. - smooth(c, d, t))
}

// Material IDs in pets.glsl. The same choice controls the silhouette in
// all three passes, including the tuft on the tail and the ear hinges.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Fur {
    Ginger, Silver, Tuxedo, Calico, SealPoint, Snow, Tortie, Blue, Bengal, Ragdoll, Van,
    Pied, Golden, Beagle, Dalmatian, Shiba, Husky,
}
use Fur::*;

const CATS: [Fur; 11] = [Ginger, Silver, Tuxedo, Calico, SealPoint, Snow, Tortie, Blue, Bengal, Ragdoll, Van];
const DOGS: [Fur; 6] = [Pied, Golden, Beagle, Dalmatian, Shiba, Husky];
const SPOTS: [f32; 5] = [-0.56, -0.28, 0., 0.28, 0.56];

const MAX_PETS: usize = 4;

impl Fur {
    fn dog(self) -> bool {
        self as i32 >= Pied as i32
    }
}

pub struct Guests {
    fur: Vec<Fur>,
    angle: f32,
    mirrored: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum Role {
    Solo,
    Pair,
    Front,
    Sitting,
    Flank,
}

impl Role {
    fn greets(self) -> bool { matches!(self, Self::Pair | Self::Front) }
}

// A path is local to one seat. Keep it fixed during the visit, including
// during a camera orbit. A positive delay brings a pet in a little later.
struct Place {
    fur: Fur,
    frame: Mat4,
    delay: f32,
    role: Role,
}

impl Place {
    fn time(&self, elapsed: f32) -> f32 {
        // The front two meet on the same beat even when they walk in
        // separately. Stagger their breathing, stretches and exits again.
        let together = if self.role.greets() { hold(elapsed, 4.9, 6.4, 7.4, 9.2) } else { 0. };
        elapsed - self.delay * (1. - together)
    }

    fn root(&self, elapsed: f32) -> Mat4 {
        self.frame * path(action_time(self.time(elapsed)), self.fur.dog())
    }

    // Fade each animal as a unit. Measuring every vertex separately leaves
    // a head or tail behind as the rest of the body crosses the tree line.
    fn dusk(&self, elapsed: f32) -> f32 {
        let at = self.root(elapsed).w_axis;
        smooth(DUSK.0, DUSK.1, at.x.hypot(at.z))
    }

    // The tail, front paws and ears while settled. Use the endpoints of
    // the wag, not the tip on each frame.
    fn bounds(&self, elapsed: f32, reduced: bool) -> [Vec3; 3] {
        let tucked = if reduced { 0. } else { hold(action_time(self.time(elapsed)), 11., 13., 25., 27.) };
        let tail = if self.fur.dog() { -2.9 + 1.33 * tucked } else { -2.29 + 0.57 * tucked };
        [vec3(tail, 0.93, 0.78), vec3(-1.73, 0., 1.08), vec3(0., 1.48, -0.5)].map(|p| self.frame.transform_point3(p))
    }

    fn pose(&self, elapsed: f32, reduced: bool) -> Animal {
        Animal::new(self.time(elapsed), self.fur.dog(), reduced, self.role)
    }
}

pub struct Nap {
    pub t: f32,
    places: Vec<Place>,
    angle: f32,
    stage: Mat4,
    lateral: Vec3,
    pitch: f32,
    room: f32,
    reduced: bool,
}

impl Nap {
    pub fn new(theta: f32, phi: f32, radius: f32, reduced: bool, guests: Guests) -> Self {
        // The ring is oblong. Leave more room for the backs of the animals
        // when the first view looks down the long axis of the logs.
        let count = guests.fur.len();
        let group = count > 2;
        let angle = if group { guests.angle * 0.46 } else { guests.angle };
        let site = theta + angle;
        let depth = 2.98 + 0.46 * site.sin().abs();
        let side = if guests.mirrored { -1. } else { 1. };
        let stage = Mat4::from_rotation_y(site) * Mat4::from_translation(vec3(0., GROUND, depth))
            * Mat4::from_scale(vec3(side, 1., 1.));
        let mut places = Vec::with_capacity(count);
        for (i, &fur) in guests.fur.iter().enumerate() {
            let dog = fur.dog();
            let dir = if i % 2 == 0 { 1. } else { -1. };
            let size = (if dog { 1.18 } else { 0.96 }) * if group { 0.85 } else { 1. };
            // Only the middle two touch noses. Additional visitors follow
            // the sides of the ring on separate paths behind them.
            let role = match (count, i) {
                (1, _) => Role::Solo,
                (2, _) => Role::Pair,
                (_, 0 | 1) => Role::Front,
                (_, 2) => Role::Sitting,
                _ => Role::Flank,
            };
            let seat = match role {
                Role::Solo => Mat4::from_translation(Vec3::X * size * 0.94),
                Role::Sitting | Role::Flank => {
                    Mat4::from_translation(vec3(-2.58, 0., 1.84 - depth))
                        * Mat4::from_rotation_y(-0.27)
                        * Mat4::from_translation(Vec3::X * size * 1.035)
                }
                _ => Mat4::IDENTITY,
            };
            let frame = stage * Mat4::from_scale(vec3(dir, 1., 1.)) * seat * Mat4::from_scale(Vec3::splat(size));
            // The standard dog walk already starts 1.45 seconds later.
            let delay = match i {
                0 if count > 1 && dog && guests.fur[1].dog() => -0.96,
                1 if !dog && !guests.fur[0].dog() => 0.93,
                2 => if dog { -0.48 } else { 0.54 },
                3 => if dog { -1.28 } else { 1.28 },
                _ => 0.,
            };
            places.push(Place { fur, frame, delay, role });
        }
        Self {
            t: 0.,
            places,
            angle,
            stage,
            lateral: vec3(theta.cos(), 0., -theta.sin()) * (depth * angle.sin()),
            pitch: phi.clamp(1.02, 1.13) - phi,
            room: (10.85 - radius).max(0.),
            reduced,
        }
    }

    pub fn step(&mut self, dt: f32) -> Vec<Cue> {
        let before = action_time(self.t);
        self.t += dt;
        let after = action_time(self.t);
        // A few audible pawfalls on the approach and on the way out.
        [1.85, 2.98, 3.86, 4.83, 30.7, 31.76, 32.85, 33.62]
            .into_iter()
            .filter(|&at| before < at && at <= after)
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
            hold(self.t, 0., 2.65, END - 2.7, END)
        }
    }

    pub fn pitch(&self) -> f32 {
        self.pitch * self.wide()
    }

    pub fn framing(&self, screen: Vec2, target: Vec3, radius: f32, view: Vec2) -> (Vec3, f32) {
        let aspect = screen.x / screen.y;
        let k = self.wide();
        let close = if self.reduced { 0. } else { hold(action_time(self.t), 8., 13., 25., 29.) };
        // Leave space below the paws for the control bar (two rows on
        // phones). Portrait's wider vertical field already buys some room.
        let bar = if screen.x <= 484. { 116. } else { 68. };
        let margin = ((bar + 16.) / screen.y - 0.4 * (1. - aspect.min(1.))).clamp(0., 0.32);
        // Follow more of the sideways displacement in a narrow view.
        let narrow = 1. - smooth(1., 1.45, aspect);
        let angle = self.angle.abs();
        let focus = self.center() * 0.44 + self.lateral * (0.41 * narrow)
            + Vec3::Y * (0.37 - 0.36 * angle - 3.2 * margin);
        // In portrait leave room for the wag until the tails fold in.
        let wide = 1.5 * (1. - smooth(1., 1.25, aspect)) * (k - close);
        let distance = radius + (self.room + narrow * angle + 5.6 * margin) * k + wide - 0.54 * close;
        // Room for two more wagging tails on either side, especially
        // when a portrait screen frames the clearing by its width.
        let group = if self.places.len() > 2 { narrow * (4.4 * k - 1.1 * close) } else { 0. };
        let bias = match self.places.as_slice() {
            [a, b] => (b.fur.dog() as i8 - a.fur.dog() as i8) as f32 * 0.2 * wide,
            _ => 0.,
        };
        let distance = distance.clamp(crate::ZOOM.0, crate::ZOOM.1) + group;
        let target = target.lerp(focus, k) + self.right() * bias;
        // Keep every tail and paw in frame even after orbiting to the side.
        let fit = crate::frame_radius(view, aspect, target, self.places.iter().flat_map(|p| p.bounds(self.t, self.reduced)));
        (target, distance + k * (fit - distance).max(0.))
    }

    pub fn center(&self) -> Vec3 {
        self.stage.w_axis.truncate()
    }
    pub fn right(&self) -> Vec3 {
        self.stage.x_axis.truncate()
    }

    pub fn turn(&self) -> f32 {
        if self.places.len() == 1 {
            let p = &self.places[0];
            return ((p.root(self.t).w_axis.truncate() - self.center()).dot(self.right()) / 2.6).clamp(-0.86, 0.);
        }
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
            action_time(self.t),
        )
    }

    pub fn mind(&self) -> (Mood, Look) {
        let mood = match action_time(self.t) {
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

    pub fn shadows(&self, u: &gfx::U) {
        const SHADOWS: [&str; MAX_PETS] = ["uPet[0]", "uPet[1]", "uPet[2]", "uPet[3]"];
        for (place, name) in self.places.iter().zip(SHADOWS) {
            let m = place.root(self.t);
            let a = m.transform_point3(vec3(-0.57, 0., 0.));
            let b = m.transform_point3(vec3(0.61, 0., 0.));
            u.v4(name, Vec4::new(a.x, a.z, b.x, b.z));
        }
        u.i("uPetCount", self.places.len() as i32);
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
    sitting: f32,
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
    fn new(elapsed: f32, dog: bool, reduced: bool, role: Role) -> Self {
        let sit = role == Role::Sitting;
        // The dog flops down first. The kitten kneads twice before it
        // commits. On waking, the hips come up in a long bow.
        let t = action_time(elapsed);
        let bed = if dog { elapsed } else { elapsed - 1.2 };
        let wake = if dog { t - 1.45 } else { t };
        let rest = |a, b, c, d| smooth(a, b, bed) * (1. - smooth(c, d, wake));
        // One flanking animal sits back on its haunches and nods off.
        let sitting = if sit { rest(8.6, 10.5, 25.9, 27.4) } else { 0. };
        let curl = if sit { 0. } else { rest(8.6, 11.1, 25.9, 27.4) };
        let hind = rest(8.5, 9.95, 26., 26.95);
        let down = if sit { 0. } else { rest(9.45, 10.85, 27., 28.2) };
        let chin = rest(10.22, 11.9, 25.45, 26.1);
        let stretch = hold(wake, 26.1, 27., 27.36, 28.35);
        let meet = if role.greets() { hold(t, 5.78, 6.56, 6.83, 7.33) } else { 0. };
        let sniff = hold(t, 7.15, 7.86, 8.36, 9.23);
        let stride = Self::stride(dog);
        let pace = TAU * t / stride;
        let moving = 1. - hold(wake, 3.42, 4.75, 28.72, 29.8);
        let energy = if reduced { 0.38 } else { 1. };
        let step = moving * (2. * pace).cos() * energy;
        let breath = (elapsed * if dog { 1.63 } else { 2.1 }).sin() * energy;
        let hip = vec3(-0.39 + 0.083 * curl, 0.69 - 0.375 * hind + 0.029 * step + 0.055 * stretch, 0.259 * curl);
        let chest = vec3(
            0.36 + 0.051 * curl + 0.105 * stretch - 0.16 * sitting,
            0.68 - 0.39 * down + 0.022 * step + 0.014 * breath,
            0.12 * curl,
        );
        let mut at = vec3(0.555 + 0.075 * stretch, 0.95 + 0.023 * step + 0.012 * breath, 0.);
        at.y += 0.068 * sniff - 0.25 * down + 0.035 * stretch;
        at = at.lerp(if dog { vec3(0.545, 0.785, 0.) } else { vec3(0.66, 0.955, 0.) }, meet);
        at = at.lerp(vec3(0.46 + 0.032 * stretch, 0.67, 0.447), curl);
        at.y -= chin * (0.264 - breath * 0.006);
        at += vec3(-0.22, 0.22, 0.09) * sitting;
        let peek = hold(t, 1.7, 2.9, 4., 4.85);
        let yaw = 1.34 + 0.23 * meet + 0.86 * sniff
            - (if dog { 0.22 } else { 0.74 }) * peek
            - 1.76 * curl - 0.97 * sitting
            - 0.74 * stretch
            - 0.45 * hold(wake, 28.22, 28.95, 29.55, 30.8);
        let pitch = -0.10 - 0.28 * sniff + 0.12 * meet + 0.045 * step - 0.13 * curl + 0.32 * sitting + 0.083 * chin + 0.23 * stretch;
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
        let flick = shut * hold(bed % 12., 5.1, 5.22, 5.27, 5.6) + hold(wake, 24.75, 24.89, 25.2, 25.54);
        let ear = (if dog { 0.13 * step + 0.22 * stretch } else { 0.05 * peek - 0.21 * chin }) + 0.28 * flick * energy;
        // Lower the front pair’s tails before the greeting so the
        // visitors behind them stay visible, then finish the curl.
        let dip = if role == Role::Front { 0.72 * hold(t, 3.8, 5.7, 10., 11.87) } else { 0. };
        let tail = dip + (1. - dip) * rest(9.38, 11.87, 25.73, 27.);
        let wag = energy * (0.75 + 0.25 * (t * 2.).sin());
        Self { dog, t, curl, sitting, chest, hip, head, ear, lids, breath, tail, wag, stretch }
    }

    fn stride(dog: bool) -> f32 {
        if dog {
            0.52
        } else {
            0.58
        }
    }

    fn ear(&self, side: f32, fur: Fur) -> Mat4 {
        let hinge = match fur {
            Shiba | Husky => vec3(0.18, 0.162, -0.06),
            _ if self.dog => vec3(0.252, 0.155, -0.04),
            _ => vec3(0.205, 0.15, 0.01),
        };
        let (size, tilt) = match fur {
            Shiba => (0.84, 0.08),
            Husky => (1.05, -0.10),
            Beagle => (1.20, 0.04),
            Golden => (1.07, 0.09),
            Dalmatian => (0.88, 0.15),
            SealPoint | Bengal => (1.15, -0.12),
            Blue | Ragdoll => (0.86, 0.10),
            _ => (1., 0.),
        };
        self.head
            * Mat4::from_scale(vec3(side, 1., 1.))
            * Mat4::from_translation(hinge)
            * Mat4::from_rotation_z(tilt + self.ear * if side > 0. { 1. } else { 0.68 })
            * Mat4::from_scale(Vec3::splat(size))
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
        let u = (phase + 0.25).rem_euclid(1.);
        let mid = self.t + (0.25 - u) * period;
        let plant = |t| path(t, self.dog).transform_point3(vec3(if front { 0.41 } else { -0.36 }, 0.073, 0.158 * side));
        let (a, b) = (plant(mid), plant(mid + period));
        let swing = smooth(0.51, 1., u);
        let mut p = path(self.t, self.dog).inverse().transform_point3(a.lerp(b, swing));
        p.y += (swing * PI).sin() * 0.12 * (a.distance(b) * 3.).min(1.);
        let tucked =
            if front { vec3(0.44 + side * 0.098, 0.073, 0.59) } else { vec3(0.017, 0.073, 0.09 * side + 0.284) };
        p = p.lerp(tucked, self.curl);
        p.x += self.sitting * if front { -0.16 } else { 0.23 };
        if front {
            p.x += 0.29 * self.stretch;
            if !self.dog {
                p.y += hold(self.t, 8.85, 9.2, 10.21, 10.73) * 0.076 * (side * (self.t * 8.).cos()).max(0.);
            }
        }
        p
    }
}

pub struct Pets {
    lineup: Lineup,
    heads: Vec<Piece>,
    bodies: [(Piece, WebGlBuffer); MAX_PETS],
    paint: gfx::Prog,
}

impl Pets {
    pub fn choose(&mut self, rng: &mut Rng) -> Guests {
        self.lineup.draw(rng)
    }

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
        let template = coat::Coat::pose(&Animal::new(0., false, false, Role::Solo), Ginger, true);
        let bodies = std::array::from_fn(|_| {
            let (mesh, stream) = gfx::moving_mesh(gl, &template.indices, template.vertices.len());
            (Piece { mesh, part: 4. }, stream)
        });
        let paint = gfx::program(gl, "pets", &shaders::cel_vs(), &shaders::pets_fs())?;
        let lineup = Lineup::new();
        Ok(Self { heads, bodies, paint, lineup })
    }

    pub fn cast<'a>(&'a self, gl: &GL, nap: &Nap, out: &mut Vec<(&'a Piece, Pose)>) {
        for (place, (piece, stream)) in nap.places.iter().zip(&self.bodies) {
            let fur = place.fur;
            let dog = fur.dog();
            // Omit the depth and shadow passes too when the pet is gone.
            let dusk = place.dusk(nap.t);
            if dusk >= 1. { continue; }
            let root = place.root(nap.t);
            let animal = place.pose(nap.t, nap.reduced);
            // Rigid meshes have no wobble or laces. Carry the coat, lid
            // opening and fade through those spare pose channels.
            let wob = Vec2::new(fur as i32 as f32, animal.lids);
            let rigid = |model| Pose { model, deform: Vec4::ZERO, wob, flop: Vec3::X * dusk, limb: Mat3::IDENTITY };
            let body = coat::Coat::pose(&animal, fur, false);
            gl.bind_buffer(GL::ARRAY_BUFFER, Some(stream));
            // No allocation between borrowing wasm memory and the upload.
            let data = unsafe { js_sys::Float32Array::view(body.vertices.as_flattened()) };
            gl.buffer_sub_data_with_i32_and_array_buffer_view(GL::ARRAY_BUFFER, 0, &data);
            out.push((piece, rigid(root)));
            // The two spitz dogs share the cat’s upright ear sculpt.
            let ear = if dog && !matches!(fur, Shiba | Husky) { 6. } else { 1. };
            for p in &self.heads {
                if p.part == ear {
                    for side in [-1., 1.] {
                        out.push((p, rigid(root * animal.ear(side, fur))));
                    }
                } else if p.part % 5. != 1. && (p.part >= 5.) == dog {
                    out.push((p, rigid(root * animal.head)));
                }
            }
        }
    }

    pub fn paint<'a>(&'a self, gl: &'a GL) -> gfx::U<'a> {
        let u = self.paint.bind(gl);
        u
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{camera_fov, guest::Guest, DEFAULT_PHI, DEFAULT_RADIUS, DEFAULT_TARGET};

    fn group(fur: &[Fur], angle: f32, mirrored: bool) -> Guests {
        Guests { fur: fur.to_vec(), angle, mirrored }
    }

    #[test]
    fn groups_hold_their_places_and_doze_together() {
        let mut lineup = Lineup::new();
        let mut rng = Rng(1571);
        for _ in 0..28 {
            let guests = lineup.draw(&mut rng);
            let count = guests.fur.len();
            let nap = Nap::new(0., DEFAULT_PHI, DEFAULT_RADIUS, false, guests);
            assert_eq!(nap.places.len(), count);
            for (i, place) in nap.places.iter().enumerate() {
                for t in [15., 25., 38., 49.] {
                    let pose = place.pose(t, false);
                    assert_eq!(pose.lids, 0.);
                    assert_eq!(pose.sitting + pose.curl, 1.);
                    assert_eq!(place.root(t), place.root(15.));
                    for other in &nap.places[..i] {
                        let delta = other.root(t).w_axis - place.root(t).w_axis;
                        assert!(delta.length() > 1.4);
                    }
                }
                assert_eq!(place.role.greets(), count > 1 && i < 2);
                assert!(place.root(END).w_axis.truncate().length() > DUSK.1);
            }
        }
    }

    #[test]
    fn the_fire_waits_for_both_visitors_and_reduced_motion_keeps_a_still_view() {
        for (dt, reduced) in [(0.05, false), (1. / 60., true)] {
            let mut visit = Guest::Pets(Nap::new(0.7, 0.84, 8.1, reduced, group(&[Ginger, Pied], 0., false)));
            let shot = |v: &Nap| {
                (v.framing(Vec2::new(1120., 800.), DEFAULT_TARGET, 8.1, Vec2::new(0.7, 0.84 + v.pitch())), v.pitch())
            };
            let start = shot(visit.pets().unwrap());
            let mut steps = 0;
            while !visit.over() && visit.time() < END + 1. {
                assert_eq!(visit.kind(), KIND);
                let v = visit.pets().unwrap();
                if reduced {
                    assert_eq!(start, shot(v));
                }
                if (14.0..49.).contains(&v.t) {
                    assert_eq!(steps, 4);
                    if v.t >= 20. {
                        assert_eq!(v.mind().0, Mood::Sleepy);
                    }
                    for dog in [true, false] {
                        let a = v.places[dog as usize].pose(v.t, reduced);
                        assert_eq!((a.curl, a.tail, a.lids), (1., 1., 0.));
                        assert!(a.head.w_axis.y < 0.42);
                    }
                } else if (49.8..50.).contains(&v.t) {
                    assert_eq!(v.places[0].pose(v.t, reduced).lids, 1.);
                    assert_eq!(v.places[1].pose(v.t, reduced).lids, 0.);
                }
                steps += visit.step(dt).len();
            }
            assert_eq!(steps, 8);
            assert!((visit.time() - 60.).abs() < dt + 0.001);
            if !reduced {
                assert_eq!(start, shot(visit.pets().unwrap()));
            }
        }
    }

    #[test]
    fn breathing_and_ear_flicks_continue_through_the_nap() {
        for dog in [false, true] {
            let asleep = |t| Animal::new(t, dog, false, Role::Pair);
            let dream = if dog { 29.24 } else { 30.44 };
            let a = asleep(dream);
            let b = asleep(dream + 1.);
            assert!(a.ear > b.ear + 0.2);
            assert_ne!(a.chest.y, b.chest.y);
            assert_eq!(a.paw(true, -1.), b.paw(true, -1.));
        }
    }

    #[test]
    fn noses_meet_and_a_planted_paw_holds_its_place() {
        let guests = group(&[Ginger, Pied], -0.62, true);
        let mut nap = Nap::new(1.8, DEFAULT_PHI, DEFAULT_RADIUS, false, guests);
        nap.t = 6.66;
        let tip = |i: usize, point| {
            let p = &nap.places[i];
            (p.root(nap.t) * p.pose(nap.t, false).head).transform_point3(point)
        };
        let cat = tip(0, vec3(0., -0.08, 0.376));
        let dog = tip(1, vec3(0., -0.063, 0.499));
        assert!(cat.distance(dog) < 0.024);
        for dog in [false, true] {
            let foot = |t| {
                let pet = Animal::new(t, dog, false, Role::Pair);
                path(pet.t, dog).transform_point3(pet.paw(true, -1.))
            };
            for (stride, delay) in [(5., 0.), (6., 0.), (7., 0.), (60., EXTRA_SLEEP), (61., EXTRA_SLEEP)] {
                let mid = Animal::stride(dog) * stride + delay;
                assert!(foot(mid - 0.1).distance(foot(mid + 0.1)) < 0.00001);
            }
        }
    }

    #[test]
    fn each_pet_fades_at_the_tree_line_and_keeps_a_paw_down_through_turns() {
        for pets in [&[Husky][..], &[Ginger, Pied], &[Ragdoll, Husky, Golden, Shiba], &[Pied, Golden, Snow, Blue]] {
            let nap = Nap::new(PI * 0.5, DEFAULT_PHI, DEFAULT_RADIUS, false, group(pets, 0., false));
            for place in &nap.places {
                let mut previous = 1.;
                for i in 0..=1800 {
                    let t = i as f32 / 30.;
                    let dusk = place.dusk(t);
                    if i == 0 || i == 1800 { assert_eq!(dusk, 1.); }
                    if t < 6. {
                        assert!(dusk <= previous);
                    } else if t < 52. {
                        assert_eq!(dusk, 0.);
                    } else {
                        assert!(dusk >= previous);
                    }
                    previous = dusk;
                    let pet = place.pose(t, false);
                    let low = pet.paw(false, -1.).y.min(pet.paw(false, 1.).y);
                    assert!((low - 0.073).abs() < 1e-5);
                }
            }
        }
    }

    #[test]
    fn greeting_and_resting_poses_are_grounded_outside_the_ring_and_in_frame() {
        let template = coat::Coat::pose(&Animal::new(0., false, false, Role::Solo), Ginger, true);
        assert!(template.indices.iter().all(|&i| (i as usize) < template.vertices.len()));
        for t in [6.2, 6.66, 7.1, 8., 8.5, 10.5, 16., 52.] {
            // Check the broadest tails at both ends of the arc.
            for (pets, i) in [
                (&[Ragdoll, Husky][..], 0), (&[Ragdoll, Husky][..], 1), (&[Husky][..], 0),
                (&[Ragdoll, Husky, Golden, Shiba][..], 2), (&[Ragdoll, Husky, Golden, Shiba][..], 3),
            ] {
                let visit = Nap::new(0., DEFAULT_PHI, DEFAULT_RADIUS, false, group(pets, 0., false));
                let body = coat::Coat::pose(&visit.places[i].pose(t, false), pets[i], false);
                assert_eq!(body.vertices.len(), template.vertices.len());
                assert!(body.vertices.as_flattened().iter().all(|v| v.is_finite()));
                assert!(body.vertices.iter().any(|v| v[1] <= 0.));
                for (site, angle, mirrored) in [
                    (0., 0., false), (0.5 * PI, 0., false), (PI, 0., true), (1.5 * PI, 0., false),
                    (0.5 * PI, 0.62, true), (0.5 * PI, 0.62, false), (0.5 * PI, -0.32, false), (0.5 * PI, -0.32, true),
                ] {
                    let theta = site - angle;
                    let guests = group(pets, angle, mirrored);
                    let mut nap = Nap::new(theta, DEFAULT_PHI, DEFAULT_RADIUS, false, guests);
                    nap.t = t;
                    for (width, height, bar) in [
                        (1280., 720., 68.), (844., 390., 68.), (568., 320., 58.), (900., 640., 68.), (720., 720., 68.), (980., 800., 68.), (1024., 768., 68.),
                        (390., 844., 116.), (375., 667., 116.), (320., 568., 116.), (480., 640., 116.), (1920., 1080., 68.),
                    ] {
                        let aspect = width / height;
                        for yaw in [theta, theta + PI * 0.5] {
                            let view = Vec2::new(yaw, DEFAULT_PHI);
                            let (center, r) = nap.framing(Vec2::new(width, height), DEFAULT_TARGET, DEFAULT_RADIUS, view);
                            let eye = center
                                + Mat4::from_rotation_y(yaw).transform_vector3(vec3(
                                    0.,
                                    DEFAULT_PHI.cos(),
                                    DEFAULT_PHI.sin(),
                                )) * r;
                            let vp = Mat4::perspective_rh_gl(camera_fov(aspect), aspect, crate::NEAR_FAR.x, crate::NEAR_FAR.y)
                                * Mat4::look_at_rh(eye, center, Vec3::Y);
                            let root = nap.places[i].root(t);
                            for v in &body.vertices {
                                let point = root.transform_point3(Vec3::from_slice(v));
                                assert!(point.y >= GROUND - 0.005);
                                assert!(Vec2::new(point.x, point.z).length() > 2.4);
                                let xy = vp.project_point3(point).truncate();
                                assert!(xy.abs().max_element() < 0.97, "{t}s, {angle}, {mirrored}, {pets:?} #{i}, {aspect}, {xy:?}");
                                let bottom = height * (1. + xy.y) * 0.5;
                                assert!(yaw != theta || bottom > bar, "{t}s, {angle}, {mirrored}, {pets:?} #{i}, {width}x{height}, {bottom}px");
                            }
                        }
                    }
                }
            }
        }
    }
}
