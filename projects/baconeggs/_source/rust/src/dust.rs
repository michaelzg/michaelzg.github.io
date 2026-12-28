//! Dust, the way a cel painter does it: round billows in two or three flat tones that swell, drift and are eaten
//! away from the inside. Each puff is a camera-facing square, simulated here and streamed like the sparks in `fx`.

use glam::{Mat4, Vec2, Vec3};
use web_sys::{WebGl2RenderingContext as GL, WebGlBuffer, WebGlVertexArrayObject};

use crate::gfx::Prog;
use crate::guest::GROUND;
use crate::{Rng, NEAR_FAR, TAU};

struct Puff {
    p: Vec3,
    v: Vec3,
    age: f32,
    life: f32,
    from: f32,
    to: f32,
    seed: f32,
}

pub struct Dust {
    puffs: Vec<Puff>,
    vao: WebGlVertexArrayObject,
    buf: WebGlBuffer,
    data: Vec<f32>,
    rng: Rng,
}

const FLOATS: usize = 8; // centre, size, corner, life, seed
const MOST: usize = 160;

impl Dust {
    pub fn new(gl: &GL) -> Dust {
        let vao = gl.create_vertex_array().expect("vao");
        gl.bind_vertex_array(Some(&vao));
        let buf = gl.create_buffer().expect("buffer");
        gl.bind_buffer(GL::ARRAY_BUFFER, Some(&buf));
        gl.buffer_data_with_i32(GL::ARRAY_BUFFER, (MOST * 6 * FLOATS * 4) as i32, GL::DYNAMIC_DRAW);
        for loc in 0..2 {
            gl.enable_vertex_attrib_array(loc);
            gl.vertex_attrib_pointer_with_i32(loc, 4, GL::FLOAT, false, (FLOATS * 4) as i32, loc as i32 * 16);
        }
        gl.bind_vertex_array(None);
        Dust { puffs: Vec::new(), vao, buf, data: Vec::new(), rng: Rng(0x51A7_0D37) }
    }

    fn push(&mut self, p: Vec3, v: Vec3, life: f32, from: f32, to: f32) {
        if self.puffs.len() < MOST {
            let seed = self.rng.next();
            self.puffs.push(Puff { p, v, age: 0.0, life, from, to, seed });
        }
    }

    /// Billows rolling out from under something that just came down along a line.
    pub fn stamp(&mut self, a: Vec3, b: Vec3, weight: f32) {
        let n = (5.0 + 11.0 * weight) as usize;
        let across = (b - a).cross(Vec3::Y).normalize_or(Vec3::X);
        for i in 0..n {
            let side = if i % 2 == 0 { 1.0 } else { -1.0 };
            let r = &mut self.rng;
            let along = r.next();
            let out = (across * side + (b - a).normalize_or(Vec3::Z) * r.range(-0.5, 0.9) * (along - 0.2)).normalize();
            let (speed, size) = (r.range(0.6, 1.9) * (0.5 + 0.6 * weight), r.range(0.20, 0.46) * (0.6 + 0.5 * weight));
            let p = a.lerp(b, along) + across * side * r.range(0.2, 0.4) + Vec3::Y * size * 0.35;
            let v = out * speed + Vec3::Y * r.range(0.10, 0.55) * (0.5 + 0.5 * weight);
            let life = r.range(1.0, 2.3) * (0.7 + 0.4 * weight);
            self.push(p, v, life, size * 0.40, size * 1.7);
        }
    }

    /// A spray thrown one way.
    pub fn fling(&mut self, at: Vec3, way: Vec3, n: usize, weight: f32) {
        for _ in 0..n {
            let r = &mut self.rng;
            let (a, s) = (r.range(0.0, TAU), r.range(0.0, 0.55));
            let v = (way + Vec3::new(a.cos() * s, r.range(0.15, 0.85), a.sin() * s)) * r.range(0.6, 2.4) * weight;
            let size = r.range(0.14, 0.42) * (0.5 + 0.5 * weight);
            let (off, life) = (Vec3::new(r.range(-0.12, 0.12), size * 0.4, r.range(-0.12, 0.12)), r.range(0.8, 2.1));
            self.push(at + off, v, life, size * 0.35, size * 1.75);
        }
    }

    pub fn update(&mut self, dt: f32) {
        for p in &mut self.puffs {
            p.age += dt;
            p.v *= (-3.4 * dt).exp();
            p.v.y += 0.10 * dt;
            p.p += p.v * dt;
            p.p.y = p.p.y.max(GROUND + p.size() * 0.42);
        }
        self.puffs.retain(|p| p.age < p.life);
    }

    /// Draws the puffs behind the fire, or the ones in front of it, furthest first.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(&mut self, gl: &GL, prog: &Prog, view: &Mat4, proj: &Mat4, behind: bool, fire: f32, time: f32) {
        let depth = |p: Vec3| -(view.transform_point3(p).z);
        let edge = depth(Vec3::ZERO);
        let mut order: Vec<(f32, usize)> = self.puffs.iter().enumerate().map(|(i, p)| (depth(p.p), i)).filter(|&(d, _)| (d > edge) == behind).collect();
        if order.is_empty() {
            return;
        }
        order.sort_by(|a, b| b.0.total_cmp(&a.0));
        self.data.clear();
        for (_, i) in &order {
            let p = &self.puffs[*i];
            for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                self.data.extend_from_slice(&[p.p.x, p.p.y, p.p.z, p.size(), x, y, p.age / p.life, p.seed]);
            }
        }
        gl.bind_vertex_array(Some(&self.vao));
        gl.bind_buffer(GL::ARRAY_BUFFER, Some(&self.buf));
        // see `Fx::draw`: nothing may allocate between making this view and uploading it
        let arr = unsafe { js_sys::Float32Array::view(&self.data) };
        gl.buffer_sub_data_with_i32_and_array_buffer_view(GL::ARRAY_BUFFER, 0, &arr);
        gl.blend_func_separate(GL::SRC_ALPHA, GL::ONE_MINUS_SRC_ALPHA, GL::ZERO, GL::ONE);
        prog.bind(gl).m4("uView", view).m4("uProj", proj).v2("uNF", Vec2::new(NEAR_FAR.x, NEAR_FAR.y)).i("uDepth", 1).i("uPaint", 5).f("uFire", fire).f("uTime", time);
        gl.draw_arrays(GL::TRIANGLES, 0, (order.len() * 6) as i32);
    }
}

impl Puff {
    fn size(&self) -> f32 {
        let u = self.age / self.life;
        self.from + (self.to - self.from) * (1.0 - (1.0 - u).powi(3))
    }
}
