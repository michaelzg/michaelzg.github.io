//! Ants. Whatever is left lying on the ground belongs to them. They file in out of the dark, line up along one edge
//! of each piece, and eat their way across to the other, and every ant goes home with a crumb.
//!
//! They keep to themselves: a piece that's theirs is a `Scrap`, apart from the food in the pan, so a fresh
//! breakfast and the next visitor can both arrive while they are still at it.

use std::f32::consts::{PI, TAU};

use glam::{Mat4, Vec2, Vec3, Vec3Swizzles};
use web_sys::{WebGl2RenderingContext as GL, WebGlBuffer, WebGlVertexArrayObject};

use crate::guest::GROUND;
use crate::shaders::HEAD;
use crate::{gfx, smooth, Rng};

/// Where the trail comes out of the dark, and how far in they are before they can be seen.
const NEST: f32 = 7.2;
const SEEN: f32 = 6.3;
const SPEED: f32 = 1.15;
/// The last stretch, where the file spreads out along the edge.
const FAN: f32 = 0.75;
const LENGTH: f32 = 0.27;
const STRIDE: usize = 12;
const CAPACITY: usize = 320;

/// A piece of food on the ground.
pub struct Scrap {
    /// Which of the six it was.
    pub food: usize,
    pub egg: bool,
    pub world: Mat4,
    at: Vec3,
    /// Toward the edge they start from, how far off that is, and half the width across it.
    way: Vec2,
    reach: f32,
    half: f32,
    eaten: f32,
    trail: Vec<Vec2>,
    length: f32,
}

impl Scrap {
    /// For the shaders: its middle, its reach and how much has gone.
    pub fn bite(&self) -> ([f32; 4], Vec2) {
        ([self.at.x, self.at.z, self.reach, self.eaten.min(1.)], self.way)
    }

    /// How far from the middle the eaten edge is, as a share of the reach. Matches `bitten` in shaders.rs.
    fn edge(&self) -> f32 {
        1.18 - 2.36 * self.eaten.min(1.)
    }

    fn slot(&self, across: f32, back: f32) -> Vec2 {
        let e = self.edge().clamp(-1., 1.05);
        let half = if self.egg { self.half * (1. - e * e).max(0.).sqrt() * 1.1 + 0.09 } else { self.half + 0.09 };
        self.at.xz() + self.way * (e * self.reach + 0.06 + back) + self.way.perp() * across * half
    }

    fn along(&self, s: f32) -> Vec2 {
        let u = (s / self.length).clamp(0., 1.) * (self.trail.len() - 1) as f32;
        let i = (u as usize).min(self.trail.len() - 2);
        self.trail[i].lerp(self.trail[i + 1], u - i as f32)
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Doing {
    /// On the way in, this far along. Less than nothing is still at home.
    In(f32),
    Eating(f32),
    /// On the way home, this far still to go.
    Out(f32),
}

struct Ant {
    scrap: u32,
    doing: Doing,
    /// Its place along the edge, and which side of the file it keeps to.
    across: f32,
    back: f32,
    /// How long it waits to fall in behind the others once the plate is clean.
    turn: f32,
    lane: f32,
    size: f32,
    pace: f32,
    phase: f32,
    at: Vec2,
    dir: Vec2,
    jump: f32,
    crumb: Option<Vec3>,
}

pub struct Colony {
    scraps: Vec<(u32, Scrap)>,
    ants: Vec<Ant>,
    nest: f32,
    next: u32,
    rng: Rng,
}

impl Colony {
    pub fn new() -> Self {
        Self { scraps: Vec::new(), ants: Vec::new(), nest: 0., next: 0, rng: Rng(0x0a27_5eed) }
    }

    pub fn scraps(&self) -> impl Iterator<Item = &Scrap> {
        self.scraps.iter().map(|(_, s)| s).filter(|s| s.eaten < 1.)
    }

    /// A piece has been left on the ground. `half` is its size before `world`, and `view` the way the viewer is.
    pub fn leave(&mut self, food: usize, egg: bool, world: Mat4, half: Vec3, view: f32) {
        let rng = &mut self.rng;
        let at = world.w_axis.truncate();
        let bearing = at.x.atan2(at.z);
        let wrap = |a: f32| (a + PI).rem_euclid(TAU) - PI;
        if self.ants.is_empty() {
            // out of the dark beside the fire, on the side where the first piece fell
            self.nest = bearing + 0.85 * wrap(bearing - view).signum();
        }
        // round the fire and never through it
        let (sweep, r1) = (wrap(bearing - self.nest), at.xz().length());
        let mut trail: Vec<Vec2> = (0..=32).map(|i| {
            let u = i as f32 / 32.;
            let a = self.nest + sweep * u.powf(1.15);
            let r = NEST + (r1 - NEST) * u.powf(0.8) + 0.16 * (u * 9. + food as f32).sin() * (1. - u) * u * 4.;
            Vec2::new(a.sin(), a.cos()) * r
        }).collect();
        let size = Vec3::new(world.x_axis.length(), world.y_axis.length(), world.z_axis.length()) * half;
        let inward = (trail[26] - at.xz()).normalize_or(Vec2::X);
        let (way, reach, wide) = if egg {
            (inward, size.x.max(size.z), size.x.max(size.z))
        } else {
            // a rasher goes from one end to the other
            let axis = world.x_axis.truncate().xz().normalize_or(Vec2::X);
            (axis * if axis.dot(inward) < 0. { -1. } else { 1. }, size.x, size.z)
        };
        let door = at.xz() + way * (reach + 0.10);
        for (i, p) in trail.iter_mut().enumerate() {
            *p = p.lerp(door, smooth(0.72, 1., i as f32 / 32.));
        }
        let length = trail.windows(2).map(|w| w[0].distance(w[1])).sum();
        self.next += 1;
        let n = if egg { 14 } else { 10 };
        for i in 0..n {
            // a scout or two, then the rest
            let wait = if i < 2 { 0.9 * i as f32 } else { 2.4 + 0.30 * i as f32 } + rng.range(0., 0.25);
            self.ants.push(Ant {
                scrap: self.next, doing: Doing::In(-wait * SPEED), across: ((i * 3 % n) as f32 + 0.5) / n as f32 * 2. - 1.,
                back: if i % 3 == 1 { 0.13 } else { 0. }, turn: 0.27 * i as f32, lane: rng.range(0.03, 0.13), size: LENGTH * rng.range(0.86, 1.16), pace: rng.range(0.92, 1.10), phase: rng.range(0., TAU),
                at: trail[0], dir: (trail[1] - trail[0]).normalize_or(Vec2::X), jump: 9., crumb: None,
            });
        }
        self.scraps.push((self.next, Scrap { food, egg, world, at, way, reach, half: wide, eaten: 0., trail, length }));
    }

    /// Something heavy came down nearby. Everybody jumps.
    pub fn startle(&mut self, at: Vec3) {
        for a in &mut self.ants {
            if a.at.distance(at.xz()) < 2.1 && a.jump > 0.5 { a.jump = 0.; }
        }
    }

    pub fn step(&mut self, dt: f32) {
        if self.scraps.is_empty() { return; }
        let rng = &mut self.rng;
        let scraps = &mut self.scraps;
        self.ants.retain_mut(|a| {
            let Some((_, s)) = scraps.iter_mut().find(|(id, _)| *id == a.scrap) else { return false };
            let pace = SPEED * a.pace;
            a.jump += dt;
            let done = s.eaten >= 1.;
            let goal = match a.doing {
                Doing::In(x) if done => {
                    // too late: turn round, if it ever set out
                    if x < 0. { return false; }
                    a.doing = Doing::Out(x);
                    a.at
                }
                Doing::In(x) => {
                    let x = x + pace * dt;
                    a.doing = Doing::In(x);
                    let left = s.length - x;
                    let lane = a.dir.perp() * a.lane;
                    let p = (s.along(x) - lane).lerp(s.slot(a.across, a.back), smooth(FAN, 0., left));
                    if left <= 0. { a.doing = Doing::Eating(rng.range(4.5, 8.5)); }
                    p
                }
                Doing::Eating(left) => {
                    a.doing = Doing::Eating(left - dt);
                    // the last scrap is gone in a couple of mouthfuls
                    s.eaten += dt * if s.egg { 0.0085 } else { 0.0135 } * (1. + 5. * smooth(0.74, 0.86, s.eaten));
                    // nobody walks off and leaves the last of it
                    if done { a.turn -= dt; }
                    if left <= dt && s.eaten < 0.6 || done && a.turn <= 0. {
                        a.crumb = Some(match (s.egg, a.across.abs() < 0.3 && (0.25..0.75).contains(&s.eaten)) {
                            (true, true) => Vec3::new(1., 0.42, 0.03),
                            (true, false) => Vec3::new(0.93, 0.88, 0.78),
                            _ => if rng.next() < 0.5 { Vec3::new(0.62, 0.09, 0.06) } else { Vec3::new(0.90, 0.62, 0.46) },
                        });
                        a.doing = Doing::Out(s.length);
                    }
                    // shuffling along the edge as they chew
                    s.slot(a.across + 0.05 * (a.phase * 0.21).sin(), a.back)
                }
                Doing::Out(x) => {
                    let x = (x - pace * 0.86 * dt).max(0.);
                    a.doing = Doing::Out(x);
                    if x <= 0. {
                        // back for more, if there is any
                        if done { return false; }
                        a.crumb = None;
                        a.doing = Doing::In(0.);
                    }
                    let left = s.length - x;
                    s.along(x).lerp(s.slot(a.across, a.back), smooth(FAN, 0., left)) - a.dir.perp() * a.lane
                }
            };
            if matches!(a.doing, Doing::In(x) if x < 0.) { return true; }
            // walk there, no faster than legs allow
            let eating = matches!(a.doing, Doing::Eating(_));
            let to = (goal - a.at).clamp_length_max(pace * 1.9 * dt);
            a.at += to;
            let speed = to.length() / dt.max(1e-4);
            a.phase += dt * if eating { 13. } else { 6. + 15. * speed };
            let face = if eating { (-s.way).rotate(Vec2::from_angle(0.3 * a.across + 0.12 * (a.phase * 0.4).sin())) }
                else if speed > 0.15 { to.normalize_or(a.dir) } else { a.dir };
            a.dir = a.dir.lerp(face, 1. - (-11. * dt).exp()).normalize_or(face);
            true
        });
        let ants = &self.ants;
        self.scraps.retain(|(id, s)| s.eaten < 1. || ants.iter().any(|a| a.scrap == *id));
    }

    fn instances(&self, out: &mut Vec<f32>) {
        out.clear();
        for a in &self.ants {
            if matches!(a.doing, Doing::In(x) if x < 0.) || out.len() >= CAPACITY * STRIDE { continue; }
            let shown = smooth(NEST - 0.1, SEEN, a.at.length());
            let u = (a.jump / 0.34).min(1.);
            let eating = matches!(a.doing, Doing::Eating(_)) as u32 as f32;
            let c = a.crumb.unwrap_or(Vec3::ZERO);
            out.extend([a.at.x, GROUND + 0.006 + 0.72 * u * (1. - u), a.at.y, a.size * shown,
                a.dir.x, a.dir.y, a.phase, eating, c.x, c.y, c.z, a.crumb.is_some() as u32 as f32]);
        }
    }
}

// ------------------------------------------------------------------ drawing

const BODY: f32 = 0.;
const LEG: f32 = 1.;
const CRUMB: f32 = 2.;
const SHADE: f32 = 3.;

/// One ant, a unit long, facing along x: position, normal, then what each point belongs to, how far down the leg it
/// is, and which step that leg is on.
fn model() -> (Vec<f32>, Vec<f32>, Vec<f32>) {
    let (mut pos, mut nrm, mut tag) = (vec![], vec![], vec![]);
    let mut put = |p: Vec3, n: Vec3, t: [f32; 3]| {
        pos.extend(p.to_array());
        nrm.extend(n.to_array());
        tag.extend(t);
    };
    for i in 0..10 {
        let edge = |k: i32| { let (s, c) = (k as f32 / 10. * TAU).sin_cos(); Vec3::new(0.50 * c - 0.02, 0., 0.27 * s) };
        for p in [Vec3::ZERO, edge(i + 1), edge(i)] { put(p, Vec3::Y, [SHADE, p.length() * 2., 0.]); }
    }
    let mut ball = |c: Vec3, r: Vec3, kind: f32| {
        const N: [i32; 2] = [8, 5];
        let at = |i: i32, j: i32| {
            let (s, k) = (i as f32 / N[0] as f32 * TAU).sin_cos();
            let (sj, cj) = (j as f32 / N[1] as f32 * PI).sin_cos();
            Vec3::new(k * sj, cj, s * sj)
        };
        for i in 0..N[0] {
            for j in 0..N[1] {
                let q = [at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)];
                for k in [0, 1, 2, 0, 2, 3] { put(c + q[k] * r, (q[k] / r).normalize(), [kind, 0., 0.]); }
            }
        }
    };
    ball(Vec3::new(-0.31, 0.21, 0.), Vec3::new(0.25, 0.155, 0.17), BODY);
    ball(Vec3::new(-0.05, 0.18, 0.), Vec3::new(0.08, 0.060, 0.06), BODY);
    ball(Vec3::new(0.08, 0.19, 0.), Vec3::new(0.14, 0.085, 0.085), BODY);
    ball(Vec3::new(0.30, 0.20, 0.), Vec3::new(0.135, 0.110, 0.130), BODY);
    ball(Vec3::new(0.50, 0.25, 0.), Vec3::new(0.13, 0.110, 0.140), CRUMB);
    // a limb is a three-sided rod through its joints
    let mut limb = |joints: &[Vec3], w: f32, step: f32, swing: bool| {
        for (i, ab) in joints.windows(2).enumerate() {
            let t = (ab[1] - ab[0]).normalize();
            let side = t.cross(Vec3::Y).normalize_or(Vec3::Z);
            let up = side.cross(t);
            let ring = |k: i32| { let (s, c) = (k as f32 / 3. * TAU).sin_cos(); side * c + up * s };
            let down = |j: usize| if swing { (j as f32 / (joints.len() - 1) as f32).min(1.) } else { 0. };
            for k in 0..3 {
                let (a, b) = (ring(k), ring(k + 1));
                for (j, n) in [(0, a), (0, b), (1, b), (0, a), (1, b), (1, a)] {
                    put(ab[j] + n * w * (1. - 0.3 * (i + j) as f32), n, [LEG, down(i + j), step]);
                }
            }
        }
    };
    for side in [-1., 1.] {
        for (i, (x, out)) in [(0.15, 0.20), (0.07, 0.02), (-0.01, -0.24)].into_iter().enumerate() {
            // two sets of three, turn about
            let step = if (i % 2 == 0) == (side > 0.) { 0. } else { PI };
            limb(&[Vec3::new(x, 0.18, 0.05 * side), Vec3::new(x + 0.45 * out, 0.31, 0.24 * side), Vec3::new(x + out, 0., 0.42 * side)], 0.030, step, true);
        }
        limb(&[Vec3::new(0.38, 0.26, 0.05 * side), Vec3::new(0.50, 0.40, 0.11 * side), Vec3::new(0.66, 0.36, 0.17 * side)], 0.020, 0., false);
    }
    (pos, nrm, tag)
}

pub struct Ink {
    vao: WebGlVertexArrayObject,
    buf: WebGlBuffer,
    count: i32,
    data: Vec<f32>,
    paint: gfx::Prog,
}

impl Ink {
    pub fn new(gl: &GL) -> Result<Self, String> {
        let vao = gl.create_vertex_array().ok_or("ant vao")?;
        gl.bind_vertex_array(Some(&vao));
        let (pos, nrm, tag) = model();
        for (i, data) in [&pos, &nrm, &tag].into_iter().enumerate() {
            let b = gl.create_buffer().ok_or("ant mesh")?;
            gl.bind_buffer(GL::ARRAY_BUFFER, Some(&b));
            let a = js_sys::Float32Array::new_with_length(data.len() as u32);
            a.copy_from(data);
            gl.buffer_data_with_array_buffer_view(GL::ARRAY_BUFFER, &a, GL::STATIC_DRAW);
            gl.enable_vertex_attrib_array(i as u32);
            gl.vertex_attrib_pointer_with_i32(i as u32, 3, GL::FLOAT, false, 0, 0);
        }
        let buf = gl.create_buffer().ok_or("ant buffer")?;
        gl.bind_buffer(GL::ARRAY_BUFFER, Some(&buf));
        gl.buffer_data_with_i32(GL::ARRAY_BUFFER, (CAPACITY * STRIDE * 4) as i32, GL::DYNAMIC_DRAW);
        for i in 0..3 {
            gl.enable_vertex_attrib_array(3 + i);
            gl.vertex_attrib_pointer_with_i32(3 + i, 4, GL::FLOAT, false, (STRIDE * 4) as i32, (i * 16) as i32);
            gl.vertex_attrib_divisor(3 + i, 1);
        }
        gl.bind_vertex_array(None);
        let paint = gfx::program(gl, "ants", &(HEAD.to_owned() + VS), &(HEAD.to_owned() + FS))?;
        Ok(Self { vao, buf, count: pos.len() as i32 / 3, data: Vec::new(), paint })
    }

    pub fn draw(&mut self, gl: &GL, colony: &Colony, vp: &Mat4, cam: Vec3, sky: &crate::light::Sky, fire: f32) {
        colony.instances(&mut self.data);
        if self.data.is_empty() { return; }
        gl.enable(GL::BLEND);
        gl.blend_func_separate(GL::SRC_ALPHA, GL::ONE_MINUS_SRC_ALPHA, GL::ZERO, GL::ONE);
        gl.disable(GL::CULL_FACE);
        gl.bind_vertex_array(Some(&self.vao));
        gl.bind_buffer(GL::ARRAY_BUFFER, Some(&self.buf));
        // Do not allocate between taking the view and submitting it.
        let arr = unsafe { js_sys::Float32Array::view(&self.data) };
        gl.buffer_sub_data_with_i32_and_array_buffer_view(GL::ARRAY_BUFFER, 0, &arr);
        self.paint.bind(gl).m4("uVP", vp).v3("uCam", cam).f("uDay", sky.day).f("uFire", fire);
        gl.draw_arrays_instanced(GL::TRIANGLES, 0, self.count, (self.data.len() / STRIDE) as i32);
        gl.enable(GL::CULL_FACE);
        gl.disable(GL::BLEND);
    }
}

const VS: &str = r#"
layout(location=0) in vec3 aPos; layout(location=1) in vec3 aNrm; layout(location=2) in vec3 aTag;
layout(location=3) in vec4 aAt; layout(location=4) in vec4 aWay; layout(location=5) in vec4 aCrumb;
uniform mat4 uVP;
out vec3 vW; out vec3 vN; out vec3 vTag; flat out vec3 vCrumb;
void main(){
  vec3 p = aPos;
  float walk = 1. - aWay.w, kind = aTag.x;
  if (kind > 1.5 && kind < 2.5) p = mix(vec3(0.4, 0.2, 0.), p, aCrumb.w);
  if (kind < 2.5) {
    if (aTag.y > 0.) {
      float a = aWay.z + aTag.z, lift = max(0., cos(a));
      p.x += 0.13*walk*aTag.y*aTag.y*sin(a);
      p.y += 0.10*walk*aTag.y*lift;
    } else {
      // heads down and tails up, working away
      float chew = aWay.w*(0.5 + 0.5*sin(aWay.z));
      p.y += p.x > 0.2 ? -0.09*aWay.w + 0.08*chew : 0.05*aWay.w*smoothstep(0.1, -0.4, p.x);
      p.y += 0.012*walk*sin(aWay.z*2.);
    }
  }
  vec2 f = aWay.xy;
  p *= aAt.w;
  float ground = kind > 2.5 ? -0.67 + 0.004 : aAt.y + p.y;
  vW = vec3(aAt.x + f.x*p.x - f.y*p.z, ground, aAt.z + f.y*p.x + f.x*p.z);
  vN = vec3(f.x*aNrm.x - f.y*aNrm.z, aNrm.y, f.y*aNrm.x + f.x*aNrm.z);
  vTag = aTag; vCrumb = aCrumb.rgb;
  gl_Position = uVP*vec4(vW, 1.);
}
"#;

const FS: &str = r#"
in vec3 vW; in vec3 vN; in vec3 vTag; flat in vec3 vCrumb;
uniform vec3 uCam; uniform float uDay, uFire;
layout(location=0) out vec4 o; layout(location=1) out vec4 oG;
float cut(float e, float v){ float w = fwidth(v)*0.75 + 1e-5; return smoothstep(e - w, e + w, v); }
void main(){
  oG = vec4(0.);
  if (vTag.x > 2.5) { o = vec4(vec3(0.012, 0.008, 0.020), 0.50*(1. - smoothstep(0.55, 1., vTag.y))); return; }
  vec3 n = normalize(vN), v = normalize(uCam - vW), fire = vec3(0., 0.25, 0.1) - vW;
  float r = length(vW.xz), g = max(0., 0.35 + 0.65*dot(n, normalize(fire)))*uFire*(1. - smoothstep(2.8, 7.2, r)*0.80);
  bool crumb = vTag.x > 1.5;
  vec3 base = crumb ? vCrumb : vec3(0.30, 0.060, 0.030);
  vec3 col = crumb ? base*vec3(0.26, 0.20, 0.30) : vec3(0.014, 0.006, 0.014);
  col = mix(col, base*vec3(0.62, 0.34, 0.24), cut(0.22, g));
  col = mix(col, base*vec3(1.25, 0.80, 0.50), cut(0.52, g));
  vec3 sun = mix(base*vec3(0.20, 0.22, 0.32), base*(crumb ? vec3(1.) : vec3(0.55)), cut(0.55, dot(n, normalize(vec3(-0.4, 0.8, 0.3)))));
  col = mix(col, sun + col*0.15, uDay);
  // a shine on each polished segment
  float shine = dot(n, normalize(v + normalize(vec3(-0.3, 1., 0.1))));
  if (!crumb && vTag.x < 0.5) col = mix(col, mix(vec3(0.95, 0.42, 0.20), vec3(0.80, 0.78, 0.82), uDay), cut(0.965, shine)*0.85);
  o = vec4(col, 1.);
}
"#;

#[cfg(test)]
mod tests {
    use super::*;

    fn left() -> Colony {
        let mut c = Colony::new();
        for (i, (x, z)) in [(-3.25, 0.75), (-0.85, 4.45), (1.75, 4.35), (-1.95, 2.85), (-3., 1.95), (3.15, 2.45)].into_iter().enumerate() {
            let egg = i > 2;
            let half = if egg { Vec3::new(0.33, 0.05, 0.33) } else { Vec3::new(0.5, 0.03, 0.12) };
            c.leave(i, egg, Mat4::from_translation(Vec3::new(x, GROUND, z)) * Mat4::from_rotation_y(i as f32), half, 0.);
        }
        c
    }

    #[test]
    fn they_eat_everything_go_home_and_never_cross_the_fire() {
        let mut c = left();
        let (mut t, mut most) = (0., 0.);
        let mut gone = [0.; 6];
        while !c.scraps.is_empty() && t < 120. {
            let before: Vec<_> = c.ants.iter().map(|a| (a.scrap, a.across, a.at)).collect();
            c.step(0.02);
            t += 0.02;
            for a in &c.ants {
                assert!(a.at.is_finite() && a.dir.is_finite());
                assert!(a.at.length() > 2.75, "{} at {t}", a.at);
                if let Some(b) = before.iter().find(|b| (b.0, b.1) == (a.scrap, a.across)) { most = f32::max(most, b.2.distance(a.at) / 0.02); }
            }
            for s in c.scraps() { gone[s.food] = t; }
        }
        assert!(c.ants.is_empty() && c.scraps.is_empty(), "{} ants, {gone:?}", c.ants.len());
        assert!(gone.iter().all(|&g| (14. ..62.).contains(&g)), "{gone:?}");
        assert!(most < SPEED * 2.2, "{most}");
    }

    #[test]
    fn a_crowd_fits_the_buffer_and_faces_what_it_eats() {
        let mut c = left();
        let mut data = vec![];
        let mut busiest = 0;
        for _ in 0..1000 {
            c.step(0.02);
            c.instances(&mut data);
            busiest = busiest.max(data.len() / STRIDE);
            for a in c.ants.iter().filter(|a| matches!(a.doing, Doing::Eating(x) if x < 3.)) {
                let s = &c.scraps.iter().find(|s| s.0 == a.scrap).unwrap().1;
                assert!(a.dir.dot(-s.way) > 0.8);
            }
        }
        assert!(busiest > 50 && busiest * 2 < CAPACITY, "{busiest}");
    }

    #[test]
    fn a_thump_makes_the_near_ones_jump() {
        let mut c = left();
        for _ in 0..400 { c.step(0.02); }
        c.startle(Vec3::new(-1.95, GROUND, 2.85));
        let up = c.ants.iter().filter(|a| a.jump == 0.).count();
        assert!(up > 3 && up < c.ants.len());
    }
}
