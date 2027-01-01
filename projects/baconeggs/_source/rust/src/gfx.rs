//! Thin WebGL2 helpers: programs with cached uniforms, meshes, textures, render targets.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;

use glam::{Mat3, Mat4, Vec2, Vec3, Vec4};
use web_sys::{
    WebGl2RenderingContext as GL, WebGlFramebuffer, WebGlProgram, WebGlRenderbuffer, WebGlShader,
    WebGlTexture, WebGlUniformLocation, WebGlVertexArrayObject,
};

pub struct Prog {
    name: &'static str,
    p: WebGlProgram,
    shaders: [WebGlShader; 2],
    checked: Cell<bool>,
    locs: RefCell<HashMap<&'static str, Option<WebGlUniformLocation>>>,
}

/// Start building a program. The browser compiles several at once as long as nobody asks how one of them is
/// getting on, so start them all and leave the asking to `bind`.
pub fn program(gl: &GL, name: &'static str, vs: &str, fs: &str) -> Result<Prog, String> {
    let p = gl.create_program().ok_or("create_program failed")?;
    let stage = |kind: u32, src: &str| {
        let s = gl.create_shader(kind).ok_or("create_shader failed")?;
        gl.shader_source(&s, src);
        gl.compile_shader(&s);
        gl.attach_shader(&p, &s);
        Ok::<_, String>(s)
    };
    let shaders = [stage(GL::VERTEX_SHADER, vs)?, stage(GL::FRAGMENT_SHADER, fs)?];
    gl.link_program(&p);
    Ok(Prog { name, p, shaders, checked: Cell::new(false), locs: RefCell::default() })
}

pub struct U<'a> {
    gl: &'a GL,
    p: &'a Prog,
}

impl Prog {
    pub fn bind<'a>(&'a self, gl: &'a GL) -> U<'a> {
        if !self.checked.replace(true) {
            self.check(gl);
        }
        gl.use_program(Some(&self.p));
        U { gl, p: self }
    }

    /// Wait for the program, then let go of its shaders. A failure is reported and only its own draws go missing.
    fn check(&self, gl: &GL) {
        if !gl.get_program_parameter(&self.p, GL::LINK_STATUS).as_bool().unwrap_or(false) && !gl.is_context_lost() {
            let [vertex, fragment] = self.shaders.each_ref().map(|s| gl.get_shader_info_log(s).unwrap_or_default());
            let link = gl.get_program_info_log(&self.p).unwrap_or_default();
            web_sys::console::error_1(&format!("{} shader: {link}\n{vertex}\n{fragment}", self.name).into());
        }
        for s in &self.shaders {
            gl.detach_shader(&self.p, s);
            gl.delete_shader(Some(s));
        }
    }
}

impl U<'_> {
    /// Set a uniform, unless the compiler found no use for it and dropped it.
    fn at(&self, n: &'static str, set: impl FnOnce(&WebGlUniformLocation)) -> &Self {
        let mut locs = self.p.locs.borrow_mut();
        if let Some(loc) = locs.entry(n).or_insert_with(|| self.gl.get_uniform_location(&self.p.p, n)) {
            set(loc);
        }
        self
    }
    pub fn f(&self, n: &'static str, v: f32) -> &Self {
        self.at(n, |l| self.gl.uniform1f(Some(l), v))
    }
    pub fn i(&self, n: &'static str, v: i32) -> &Self {
        self.at(n, |l| self.gl.uniform1i(Some(l), v))
    }
    pub fn v2(&self, n: &'static str, v: Vec2) -> &Self {
        self.at(n, |l| self.gl.uniform2f(Some(l), v.x, v.y))
    }
    pub fn v3(&self, n: &'static str, v: Vec3) -> &Self {
        self.at(n, |l| self.gl.uniform3f(Some(l), v.x, v.y, v.z))
    }
    pub fn v4(&self, n: &'static str, v: Vec4) -> &Self {
        self.at(n, |l| self.gl.uniform4f(Some(l), v.x, v.y, v.z, v.w))
    }
    pub fn matrices(&self, n: &'static str, values: &[f32]) -> &Self {
        self.at(n, |l| self.gl.uniform_matrix4fv_with_f32_array(Some(l), false, values))
    }
    pub fn m4(&self, n: &'static str, m: &Mat4) -> &Self {
        self.matrices(n, &m.to_cols_array())
    }
    pub fn m3(&self, n: &'static str, m: &Mat3) -> &Self {
        self.at(n, |l| self.gl.uniform_matrix3fv_with_f32_array(Some(l), false, &m.to_cols_array()))
    }
}

pub struct Mesh {
    vao: WebGlVertexArrayObject,
    count: i32,
    indexed: bool,
}

impl Mesh {
    pub fn draw(&self, gl: &GL, mode: u32) {
        gl.bind_vertex_array(Some(&self.vao));
        if self.indexed {
            gl.draw_elements_with_i32(mode, self.count, GL::UNSIGNED_INT, 0);
        } else {
            gl.draw_arrays(mode, 0, self.count);
        }
    }
}

/// `attrs`: (location, components, data). The vertex count comes from location 0.
pub fn mesh(gl: &GL, attrs: &[(u32, i32, &[f32])], idx: Option<&[u32]>) -> Mesh {
    let vao = gl.create_vertex_array().expect("vao");
    gl.bind_vertex_array(Some(&vao));
    let mut verts = 0;
    for &(loc, size, data) in attrs {
        let b = gl.create_buffer().expect("buffer");
        gl.bind_buffer(GL::ARRAY_BUFFER, Some(&b));
        let a = js_sys::Float32Array::new_with_length(data.len() as u32);
        a.copy_from(data);
        gl.buffer_data_with_array_buffer_view(GL::ARRAY_BUFFER, &a, GL::STATIC_DRAW);
        gl.enable_vertex_attrib_array(loc);
        gl.vertex_attrib_pointer_with_i32(loc, size, GL::FLOAT, false, 0, 0);
        if loc == 0 {
            verts = data.len() as i32 / size;
        }
    }
    let (count, indexed) = match idx {
        Some(ix) => {
            let b = gl.create_buffer().expect("buffer");
            gl.bind_buffer(GL::ELEMENT_ARRAY_BUFFER, Some(&b));
            let a = js_sys::Uint32Array::new_with_length(ix.len() as u32);
            a.copy_from(ix);
            gl.buffer_data_with_array_buffer_view(GL::ELEMENT_ARRAY_BUFFER, &a, GL::STATIC_DRAW);
            (ix.len() as i32, true)
        }
        None => (verts, false),
    };
    gl.bind_vertex_array(None);
    Mesh { vao, count, indexed }
}

fn tex_params(gl: &GL, min: u32) {
    gl.tex_parameteri(GL::TEXTURE_2D, GL::TEXTURE_MIN_FILTER, min as i32);
    gl.tex_parameteri(GL::TEXTURE_2D, GL::TEXTURE_MAG_FILTER, GL::LINEAR as i32);
    gl.tex_parameteri(GL::TEXTURE_2D, GL::TEXTURE_WRAP_S, GL::CLAMP_TO_EDGE as i32);
    gl.tex_parameteri(GL::TEXTURE_2D, GL::TEXTURE_WRAP_T, GL::CLAMP_TO_EDGE as i32);
}

pub struct Target {
    pub fb: WebGlFramebuffer,
    pub tex: WebGlTexture,
    pub w: i32,
    pub h: i32,
}

impl Target {
    pub fn new(gl: &GL, w: i32, h: i32, hdr: bool) -> Result<Target, String> {
        let tex = gl.create_texture().ok_or_else(|| "create_texture failed".to_string())?;
        gl.bind_texture(GL::TEXTURE_2D, Some(&tex));
        let (ifmt, ty) = if hdr { (GL::RGBA16F, GL::HALF_FLOAT) } else { (GL::RGBA8, GL::UNSIGNED_BYTE) };
        let _ = gl.tex_image_2d_with_i32_and_i32_and_i32_and_format_and_type_and_opt_u8_array(
            GL::TEXTURE_2D,
            0,
            ifmt as i32,
            w,
            h,
            0,
            GL::RGBA,
            ty,
            None,
        );
        tex_params(gl, GL::LINEAR);
        let Some(fb) = gl.create_framebuffer() else {
            gl.delete_texture(Some(&tex));
            return Err("create_framebuffer failed".to_string());
        };
        gl.bind_framebuffer(GL::FRAMEBUFFER, Some(&fb));
        gl.framebuffer_texture_2d(GL::FRAMEBUFFER, GL::COLOR_ATTACHMENT0, GL::TEXTURE_2D, Some(&tex), 0);
        let status = gl.check_framebuffer_status(GL::FRAMEBUFFER);
        gl.bind_framebuffer(GL::FRAMEBUFFER, None);
        if status != GL::FRAMEBUFFER_COMPLETE {
            gl.delete_framebuffer(Some(&fb));
            gl.delete_texture(Some(&tex));
            return Err(format!("target framebuffer incomplete: 0x{status:x}"));
        }
        Ok(Target { fb, tex, w, h })
    }
    pub fn free(&self, gl: &GL) {
        gl.delete_framebuffer(Some(&self.fb));
        gl.delete_texture(Some(&self.tex));
    }
}

/// Depth that shaders can read and later passes can test against.
pub fn depth_texture(gl: &GL, w: i32, h: i32) -> Result<WebGlTexture, String> {
    let tex = gl.create_texture().ok_or_else(|| "create_texture failed".to_string())?;
    gl.bind_texture(GL::TEXTURE_2D, Some(&tex));
    gl.tex_storage_2d(GL::TEXTURE_2D, 1, GL::DEPTH_COMPONENT24, w, h);
    tex_params(gl, GL::NEAREST);
    gl.tex_parameteri(GL::TEXTURE_2D, GL::TEXTURE_MAG_FILTER, GL::NEAREST as i32);
    Ok(tex)
}

/// A framebuffer over textures that already exist: colour, glow, and maybe depth.
pub fn framebuffer(gl: &GL, color: &WebGlTexture, glow: &WebGlTexture, depth: Option<&WebGlTexture>) -> Result<WebGlFramebuffer, String> {
    let fb = gl.create_framebuffer().ok_or_else(|| "create_framebuffer failed".to_string())?;
    gl.bind_framebuffer(GL::FRAMEBUFFER, Some(&fb));
    gl.framebuffer_texture_2d(GL::FRAMEBUFFER, GL::COLOR_ATTACHMENT0, GL::TEXTURE_2D, Some(color), 0);
    gl.framebuffer_texture_2d(GL::FRAMEBUFFER, GL::COLOR_ATTACHMENT1, GL::TEXTURE_2D, Some(glow), 0);
    if depth.is_some() {
        gl.framebuffer_texture_2d(GL::FRAMEBUFFER, GL::DEPTH_ATTACHMENT, GL::TEXTURE_2D, depth, 0);
    }
    gl.draw_buffers(&js_sys::Array::of2(&GL::COLOR_ATTACHMENT0.into(), &GL::COLOR_ATTACHMENT1.into()));
    let status = gl.check_framebuffer_status(GL::FRAMEBUFFER);
    gl.bind_framebuffer(GL::FRAMEBUFFER, None);
    if status != GL::FRAMEBUFFER_COMPLETE {
        gl.delete_framebuffer(Some(&fb));
        return Err(format!("framebuffer incomplete: 0x{status:x}"));
    }
    Ok(fb)
}

/// Multisampled colour + glow + depth buffer the scene is drawn into before resolving.
/// Attachment 1 is the glow layer: whatever is written there blooms (fire, embers, sparks).
pub struct Msaa {
    pub fb: WebGlFramebuffer,
    color: WebGlRenderbuffer,
    glow: WebGlRenderbuffer,
    depth: WebGlRenderbuffer,
}

impl Msaa {
    pub fn new(gl: &GL, w: i32, h: i32, samples: i32, hdr: bool) -> Result<Msaa, String> {
        let fb = gl.create_framebuffer().ok_or_else(|| "create_framebuffer failed".to_string())?;
        gl.bind_framebuffer(GL::FRAMEBUFFER, Some(&fb));
        let Some(color) = gl.create_renderbuffer() else {
            gl.bind_framebuffer(GL::FRAMEBUFFER, None);
            gl.delete_framebuffer(Some(&fb));
            return Err("create_renderbuffer failed".to_string());
        };
        gl.bind_renderbuffer(GL::RENDERBUFFER, Some(&color));
        let fmt = if hdr { GL::RGBA16F } else { GL::RGBA8 };
        gl.renderbuffer_storage_multisample(GL::RENDERBUFFER, samples, fmt, w, h);
        gl.framebuffer_renderbuffer(GL::FRAMEBUFFER, GL::COLOR_ATTACHMENT0, GL::RENDERBUFFER, Some(&color));
        let Some(glow) = gl.create_renderbuffer() else {
            gl.bind_framebuffer(GL::FRAMEBUFFER, None);
            gl.delete_framebuffer(Some(&fb));
            gl.delete_renderbuffer(Some(&color));
            return Err("create_renderbuffer failed".to_string());
        };
        gl.bind_renderbuffer(GL::RENDERBUFFER, Some(&glow));
        gl.renderbuffer_storage_multisample(GL::RENDERBUFFER, samples, GL::RGBA8, w, h);
        gl.framebuffer_renderbuffer(GL::FRAMEBUFFER, GL::COLOR_ATTACHMENT1, GL::RENDERBUFFER, Some(&glow));
        let bufs = js_sys::Array::of2(&GL::COLOR_ATTACHMENT0.into(), &GL::COLOR_ATTACHMENT1.into());
        gl.draw_buffers(&bufs);
        let Some(depth) = gl.create_renderbuffer() else {
            gl.bind_framebuffer(GL::FRAMEBUFFER, None);
            gl.delete_framebuffer(Some(&fb));
            gl.delete_renderbuffer(Some(&color));
            gl.delete_renderbuffer(Some(&glow));
            return Err("create_renderbuffer failed".to_string());
        };
        gl.bind_renderbuffer(GL::RENDERBUFFER, Some(&depth));
        gl.renderbuffer_storage_multisample(GL::RENDERBUFFER, samples, GL::DEPTH_COMPONENT24, w, h);
        gl.framebuffer_renderbuffer(GL::FRAMEBUFFER, GL::DEPTH_ATTACHMENT, GL::RENDERBUFFER, Some(&depth));
        let status = gl.check_framebuffer_status(GL::FRAMEBUFFER);
        gl.bind_framebuffer(GL::FRAMEBUFFER, None);
        if status != GL::FRAMEBUFFER_COMPLETE {
            gl.delete_framebuffer(Some(&fb));
            gl.delete_renderbuffer(Some(&color));
            gl.delete_renderbuffer(Some(&glow));
            gl.delete_renderbuffer(Some(&depth));
            return Err(format!("msaa framebuffer incomplete: 0x{status:x}"));
        }
        Ok(Msaa { fb, color, glow, depth })
    }
    pub fn free(&self, gl: &GL) {
        gl.delete_framebuffer(Some(&self.fb));
        gl.delete_renderbuffer(Some(&self.color));
        gl.delete_renderbuffer(Some(&self.glow));
        gl.delete_renderbuffer(Some(&self.depth));
    }
}

/// A single stream of interleaved position, normal and UV values, with
/// constant triangle indices. Only the stream changes between poses.
pub fn moving_mesh(gl: &GL, idx: &[u32], vertices: usize) -> (Mesh, web_sys::WebGlBuffer) {
    let mesh = mesh(gl, &[], Some(idx));
    let stream = gl.create_buffer().expect("vertex stream");
    gl.bind_vertex_array(Some(&mesh.vao));
    gl.bind_buffer(GL::ARRAY_BUFFER, Some(&stream));
    gl.buffer_data_with_i32(GL::ARRAY_BUFFER, (vertices * 32) as i32, GL::DYNAMIC_DRAW);
    for (loc, size, offset) in [(0, 3, 0), (1, 3, 12), (2, 2, 24)] {
        gl.enable_vertex_attrib_array(loc);
        gl.vertex_attrib_pointer_with_i32(loc, size, GL::FLOAT, false, 32, offset);
    }
    gl.bind_vertex_array(None);
    (mesh, stream)
}
