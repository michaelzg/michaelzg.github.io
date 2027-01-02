//! The key light's shadow map, and the brush texture that breaks up painted edges.

use glam::{Mat4, Vec3, Vec4};
use web_sys::{WebGl2RenderingContext as GL, WebGlFramebuffer, WebGlTexture};

use crate::gfx::{self, Prog};
use crate::shaders;

const SIZE: i32 = 2048;
const SIZE2: i32 = 1024;

/// Travel along the same fade in either direction, even on a quick second tap.
#[derive(Default)]
pub struct Daylight {
    day: bool,
    progress: f32,
}

/// The same light and weather sample for all passes of one frame.
pub struct Sky {
    pub day: f32,
    pub horizon: Vec3,
    pub mist: f32,
    pub wet: f32,
}

impl Daylight {
    pub fn select(&mut self, day: bool, instant: bool) {
        self.day = day;
        if instant {
            self.progress = if day { 1. } else { 0. };
        }
    }

    pub fn step(&mut self, dt: f32) {
        let delta = dt / 0.85;
        self.progress = (self.progress + if self.day { delta } else { -delta }).clamp(0., 1.);
    }

    pub fn amount(&self) -> f32 {
        crate::smooth(0., 1., self.progress)
    }

    pub fn sky(&self, weather: &crate::weather::Weather) -> Sky {
        use crate::srgb;
        let moonlight = srgb(0x1a1831).lerp(srgb(0x293e59), weather.mist);
        let sunlight = srgb(0xc3e8de).lerp(srgb(0x88a6b3), weather.mist);
        let day = self.amount();
        Sky { day, horizon: moonlight.lerp(sunlight, day), mist: weather.mist, wet: weather.wet }
    }
}

/// Toward the sun or moon, high over the viewer's left shoulder.
pub fn key_dir() -> Vec3 {
    Vec3::new(-0.45, 1.0, 0.5).normalize()
}

/// World to shadow-map clip space, looking down the key light at a square round `mid`.
fn matrix(mid: Vec3, half: f32) -> Mat4 {
    let view = Mat4::look_at_rh(mid + key_dir() * 10.0, mid, Vec3::Y);
    Mat4::orthographic_rh_gl(-half, half, -half, half, 1.0, 20.0) * view
}

pub fn shadow_matrix() -> Mat4 {
    matrix(Vec3::new(-0.2, 0.2, 0.0), 3.6)
}

/// The same for a pair of boots, wherever they have got to.
pub fn walk_matrix(mid: Vec3) -> Mat4 {
    matrix(mid, 4.0)
}

/// And for a whole family, however far apart they stand.
pub fn crowd_matrix(mid: Vec3, apart: f32) -> Mat4 {
    matrix(mid, (apart + 2.2).max(4.0))
}

pub struct Light {
    depth: Prog,
    pub paint: WebGlTexture,
    tex: WebGlTexture,
    fb: WebGlFramebuffer,
    /// For whoever is passing by.
    walk: (WebGlTexture, WebGlFramebuffer),
}

impl Light {
    pub fn new(gl: &GL) -> Result<Light, String> {
        let (tex, fb) = target(gl, SIZE);
        Ok(Light { depth: gfx::program(gl, "shadow", &shaders::depth_vs(), &shaders::depth_fs())?, paint: paint_texture(gl), tex, fb, walk: target(gl, SIZE2) })
    }

    /// Depth from the key light. `cast` sets uModel and draws everything that throws a shadow.
    pub fn cast(&self, gl: &GL, cast: impl Fn(&gfx::U)) {
        self.draw(gl, &self.fb, SIZE, &shadow_matrix(), cast);
    }

    pub fn cast_walk(&self, gl: &GL, at: &Mat4, cast: impl Fn(&gfx::U)) {
        self.draw(gl, &self.walk.1, SIZE2, at, cast);
    }

    fn draw(&self, gl: &GL, fb: &WebGlFramebuffer, size: i32, at: &Mat4, cast: impl Fn(&gfx::U)) {
        gl.bind_framebuffer(GL::FRAMEBUFFER, Some(fb));
        gl.viewport(0, 0, size, size);
        gl.enable(GL::DEPTH_TEST);
        gl.depth_mask(true);
        gl.depth_func(GL::LEQUAL);
        gl.disable(GL::BLEND);
        gl.disable(GL::CULL_FACE);
        gl.clear(GL::DEPTH_BUFFER_BIT);
        gl.enable(GL::POLYGON_OFFSET_FILL);
        gl.polygon_offset(2.0, 4.0);
        let u = self.depth.bind(gl);
        u.m4("uViewProj", at).v4("uDeform", Vec4::ZERO);
        cast(&u);
        gl.disable(GL::POLYGON_OFFSET_FILL);
    }

    /// Shadow map on texture unit 4, brush texture on 5, the passer-by's shadow map on 6.
    pub fn bind(&self, gl: &GL) {
        gl.active_texture(GL::TEXTURE4);
        gl.bind_texture(GL::TEXTURE_2D, Some(&self.tex));
        gl.active_texture(GL::TEXTURE5);
        gl.bind_texture(GL::TEXTURE_2D, Some(&self.paint));
        gl.active_texture(GL::TEXTURE6);
        gl.bind_texture(GL::TEXTURE_2D, Some(&self.walk.0));
        gl.active_texture(GL::TEXTURE0);
    }
}

fn target(gl: &GL, size: i32) -> (WebGlTexture, WebGlFramebuffer) {
    let tex = gl.create_texture().expect("texture");
    gl.bind_texture(GL::TEXTURE_2D, Some(&tex));
    gl.tex_storage_2d(GL::TEXTURE_2D, 1, GL::DEPTH_COMPONENT24, size, size);
    for (k, v) in [
        (GL::TEXTURE_MIN_FILTER, GL::LINEAR),
        (GL::TEXTURE_MAG_FILTER, GL::LINEAR),
        (GL::TEXTURE_WRAP_S, GL::CLAMP_TO_EDGE),
        (GL::TEXTURE_WRAP_T, GL::CLAMP_TO_EDGE),
        (GL::TEXTURE_COMPARE_MODE, GL::COMPARE_REF_TO_TEXTURE),
        (GL::TEXTURE_COMPARE_FUNC, GL::LEQUAL),
    ] {
        gl.tex_parameteri(GL::TEXTURE_2D, k, v as i32);
    }
    let fb = gl.create_framebuffer().expect("framebuffer");
    gl.bind_framebuffer(GL::FRAMEBUFFER, Some(&fb));
    gl.framebuffer_texture_2d(GL::FRAMEBUFFER, GL::DEPTH_ATTACHMENT, GL::TEXTURE_2D, Some(&tex), 0);
    gl.draw_buffers(&js_sys::Array::of1(&GL::NONE.into()));
    gl.read_buffer(GL::NONE);
    gl.bind_framebuffer(GL::FRAMEBUFFER, None);
    (tex, fb)
}

/// Tileable brush texture: r = long dry strokes, g = soft blotches, b = fine tooth.
fn paint_texture(gl: &GL) -> WebGlTexture {
    const N: usize = 256;
    let hash = |x: usize, y: usize, s: u32| -> f32 {
        let mut h = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77) ^ s.wrapping_mul(0xC2B2_AE3D);
        h ^= h >> 15;
        h = h.wrapping_mul(0x2C1B_3C6D);
        h ^= h >> 12;
        h = h.wrapping_mul(0x297A_2D39);
        h ^= h >> 15;
        (h & 0xFFFF) as f32 / 65535.0
    };
    let noise = |x: f32, y: f32, px: usize, py: usize, s: u32| -> f32 {
        let (gx, gy) = (x * px as f32, y * py as f32);
        let (ix, iy) = (gx.floor() as usize, gy.floor() as usize);
        let (fx, fy) = (gx.fract(), gy.fract());
        let (fx, fy) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
        let at = |i: usize, j: usize| hash((ix + i) % px, (iy + j) % py, s);
        let a = at(0, 0) + (at(1, 0) - at(0, 0)) * fx;
        let b = at(0, 1) + (at(1, 1) - at(0, 1)) * fx;
        a + (b - a) * fy
    };
    let mut data = vec![255u8; N * N * 4];
    for y in 0..N {
        for x in 0..N {
            let (u, v) = (x as f32 / N as f32, y as f32 / N as f32);
            let strokes = noise(u, v, 6, 40, 1) * 0.55 + noise(u, v, 12, 80, 2) * 0.30 + noise(u, v, 4, 12, 3) * 0.15;
            let blotch = noise(u, v, 5, 5, 4) * 0.55 + noise(u, v, 11, 11, 5) * 0.30 + noise(u, v, 23, 23, 6) * 0.15;
            let tooth = noise(u, v, 64, 64, 7) * 0.6 + noise(u, v, 128, 128, 8) * 0.4;
            let k = (y * N + x) * 4;
            data[k] = (strokes * 255.0) as u8;
            data[k + 1] = (blotch * 255.0) as u8;
            data[k + 2] = (tooth * 255.0) as u8;
        }
    }
    let t = gl.create_texture().expect("texture");
    gl.bind_texture(GL::TEXTURE_2D, Some(&t));
    gl.pixel_storei(GL::UNPACK_ALIGNMENT, 1);
    let _ = gl.tex_image_2d_with_i32_and_i32_and_i32_and_format_and_type_and_opt_u8_array(
        GL::TEXTURE_2D, 0, GL::RGBA8 as i32, N as i32, N as i32, 0, GL::RGBA, GL::UNSIGNED_BYTE, Some(&data),
    );
    gl.generate_mipmap(GL::TEXTURE_2D);
    gl.tex_parameteri(GL::TEXTURE_2D, GL::TEXTURE_MIN_FILTER, GL::LINEAR_MIPMAP_LINEAR as i32);
    gl.tex_parameteri(GL::TEXTURE_2D, GL::TEXTURE_MAG_FILTER, GL::LINEAR as i32);
    t
}
