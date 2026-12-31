//! Bacon and Eggs: a fire spirit keeping a skillet sizzling over a log campfire.
//! Blender-built models (GLB) painted by a hand-written WebGL2 pipeline.

mod assets;
mod beetle;
mod camper;
mod charcoal;
mod dust;
mod face;
mod firefly;
mod firewood;
mod flame;
mod fx;
mod gfx;
mod grove;
mod guest;
mod hiker;
mod light;
mod owl;
mod pets;
mod rain;
mod shaders;
mod tarp;
mod thief;
mod toast;
mod weather;

#[cfg(test)]
mod tests;

use std::collections::HashMap;

use glam::{Mat3, Mat4, Quat, Vec2, Vec3, Vec4};
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{HtmlCanvasElement, WebGl2RenderingContext as GL, WebGlFramebuffer, WebGlTexture, WebGlVertexArrayObject};

use face::{Expr, Mood};
use gfx::{Mesh, Msaa, Prog, Target};
use guest::{Cue, Guest, Look};
use hiker::Visit;
use light::key_dir;
use thief::Raid;

const TAU: f32 = std::f32::consts::TAU;
const PI: f32 = std::f32::consts::PI;

fn srgb(hex: u32) -> Vec3 {
    let f = |c: u32| {
        let c = c as f32 / 255.0;
        if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
    };
    Vec3::new(f((hex >> 16) & 255), f((hex >> 8) & 255), f(hex & 255))
}

pub struct Rng(u32);
impl Rng {
    fn next(&mut self) -> f32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        // scramble the state so successive draws aren't correlated
        (x.wrapping_mul(0x9E37_79B9) >> 8) as f32 / (1u32 << 24) as f32
    }
    fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.next()
    }
}

#[derive(Clone)]
struct Node {
    parent: Option<usize>,
    bt: Vec3,
    br: Quat,
    bs: Vec3,
    t: Vec3,
    r: Quat,
    s: Vec3,
    mesh: Option<usize>,
    world: Mat4,
    /// A flying piece's motion trail, inherited by its yolk.
    smear: Vec3,
}

impl Node {
    fn visible_mesh(&self) -> Option<usize> {
        // Food is hidden by a uniform zero scale. Check the world transform so
        // children of a hidden egg also skip the draw and the matrix inverse.
        if self.world.x_axis == Vec4::ZERO { None } else { self.mesh }
    }
}

/// Which shader paints a mesh. Bacon and egg white carry the seed that makes each piece its own.
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Iron,
    Oil,
    Bacon(f32),
    Egg(usize),
    Yolk,
    Shell,
    Ground,
    /// Bark 0, riven face 1, sawn end 2, coal 3, stone 4, broken timber 5.
    Wood(f32),
}

struct Prim {
    mesh: Mesh,
    kind: Kind,
    /// Half extents in the mesh's own space.
    half: Vec3,
}

/// Part of a visitor. The part number selects the material in its shader.
struct Piece {
    mesh: Mesh,
    part: f32,
}

/// Models that come and go. They load after the scene is up.
struct Visitors {
    /// The left boot, its mirror image, and what's above the ankle.
    boots: [Vec<Piece>; 2],
    leg: Vec<Piece>,
    raccoon: Raccoon,
}

/// Pairs are its left and its right.
struct Raccoon {
    head: Vec<Piece>,
    ears: [Vec<Piece>; 2],
    body: Vec<Piece>,
    arm: Vec<Piece>,
    hands: [Vec<Piece>; 2],
    tail: Vec<Piece>,
}

/// How a piece is placed and bent for one draw. `deform` is described with DEFORM in the shaders.
#[derive(Clone, Copy)]
struct Pose {
    model: Mat4,
    deform: Vec4,
    wob: Vec2,
    flop: Vec3,
    limb: Mat3,
}

impl Pose {
    // The sleeve can approach from either side. The second hand also
    // reflects the mesh in the vertex shader to turn the thumb inward.
    fn winding(&self) -> u32 {
        if self.model.determinant() * (if self.deform.x == 7. { self.deform.z } else { 1. }) < 0. { GL::CW } else { GL::CCW }
    }

    fn send(&self, u: &gfx::U) {
        u.m4("uModel", &self.model).v4("uDeform", self.deform).v2("uWob", self.wob).v3("uFlop", self.flop).m3("uLimb", &self.limb);
    }
}

struct Plume {
    pos: Vec3,
    w: f32,
    h: f32,
    seed: f32,
}

#[derive(Clone, Copy, PartialEq)]
enum FState {
    Pan,
    Held,
    Eaten,
    Falling,
    /// In somebody else's hands.
    Taken,
}

/// One piece of food. Its flight is re-rolled on every flip; `drop` sends it to a flame hand instead.
#[derive(Clone, Copy)]
struct Food {
    node: usize,
    is_egg: bool,
    state: FState,
    delay: f32,
    dur: f32,
    height: f32,
    axis: Vec3,
    turns: f32,
    yaw: f32,
    wobble: f32,
    drift: Vec3,
    drop: bool,
    arm: usize,
    catch_pt: Vec3,
    hold_rot: Quat,
    fall_t0: f32,
    fall_h: f32,
    fall_off: Vec3,
    fall_ph: f32,
    land_t: f32,
}

impl Food {
    /// In pan space, so a tilt of the skillet doesn't turn off one end.
    fn contact(&self, t: f32, rise: f32) -> f32 {
        if self.state != FState::Pan { return 0.0; }
        smooth(0.0, 0.14, t - self.land_t) * (1.0 - smooth(0.002, 0.09, rise))
    }

    /// A rasher put back by the spirit after launch wasn't in the pan for
    /// that toss. It mustn't join a flight halfway through.
    fn toss_progress(&self, now: f32, launched: f32) -> f32 {
        if self.land_t > launched { -1.0 } else { (now - launched - self.delay) / self.dur }
    }

    fn new(node: usize, is_egg: bool) -> Food {
        Food {
            node,
            is_egg,
            state: FState::Pan,
            delay: 0.1,
            dur: 0.6,
            height: 0.8,
            axis: Vec3::X,
            turns: TAU,
            yaw: 0.0,
            wobble: 0.0,
            drift: Vec3::ZERO,
            drop: false,
            arm: 0,
            catch_pt: Vec3::ZERO,
            hold_rot: Quat::IDENTITY,
            fall_t0: -99.0,
            fall_h: 3.0,
            fall_off: Vec3::ZERO,
            fall_ph: 0.0,
            land_t: -99.0,
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum APhase {
    Rest,
    Reach,
    Wait,
    Carry,
    Feed,
    Retract,
}

/// A flame arm: grows out of the body's side, catches food, carries it to the mouth, feeds, retracts.
#[derive(Clone, Copy)]
struct Arm {
    side: f32,
    phase: APhase,
    t0: f32,
    dur: f32,
    from: Vec3,
    to: Vec3,
    item: Option<usize>,
    reach_at: f32,
    hand: Vec3,
    grip: f32,
    ext: f32,
    s: Vec3,
    c: Vec3,
    d: Vec3,
    p: Vec3,
    q: Vec3,
}

impl Arm {
    fn new(side: f32) -> Arm {
        Arm {
            side,
            phase: APhase::Rest,
            t0: 0.0,
            dur: 1.0,
            from: Vec3::ZERO,
            to: Vec3::ZERO,
            item: None,
            reach_at: 0.0,
            hand: Vec3::ZERO,
            grip: 0.0,
            ext: 0.0,
            s: Vec3::ZERO,
            c: Vec3::ZERO,
            d: Vec3::X,
            p: Vec3::Z,
            q: Vec3::Y,
        }
    }
    fn go(&mut self, phase: APhase, t: f32, dur: f32, to: Vec3) {
        self.phase = phase;
        self.t0 = t;
        self.dur = dur;
        self.from = self.hand;
        self.to = to;
    }
}

const SOCKETS: [Vec3; 2] = [Vec3::new(-1.97, -0.615, -1.87), Vec3::new(1.95, -0.605, -1.50)];

/// Direction of the skillet handle.
const HANDLE: Vec3 = Vec3::new(-0.94, 0.0, 0.34);

/// Camera limits: how far it tilts and zooms.
const PHI: (f32, f32) = (0.40, 1.36);
const ZOOM: (f32, f32) = (3.2, 12.5);
// Frame the front stones on wide screens and the side stones in portrait.
const DEFAULT_RADIUS: f32 = 10.5;
const DEFAULT_TARGET: Vec3 = Vec3::new(-0.06, 0.54, 0.0);
const DEFAULT_PHI: f32 = 1.03;
const CLOSE_UP_RADIUS: f32 = 5.8;

fn camera_fov(aspect: f32) -> f32 {
    let base = 32f32.to_radians();
    if aspect >= 1.0 { base } else { (2.0 * ((base * 0.5).tan() / aspect).atan()).min(75f32.to_radians()) }
}

/// Minimum distance along the current orbit that keeps a set of points
/// inside the frame, leaving extra room above the controls.
fn frame_radius(angles: Vec2, aspect: f32, target: Vec3, points: impl IntoIterator<Item = Vec3>) -> f32 {
    let (s, c) = angles.x.sin_cos();
    let (tilt, height) = angles.y.sin_cos();
    let eye = Vec3::new(s * tilt, height, c * tilt);
    let right = Vec3::new(c, 0., -s);
    let up = eye.cross(right);
    let tan = (camera_fov(aspect) * 0.5).tan();
    points.into_iter().map(|point| {
        let p = point - target;
        let y = p.dot(up);
        let vertical = (y / 0.86).max(-y / 0.76);
        let horizontal = p.dot(right).abs() / (aspect * 0.86);
        p.dot(eye) + vertical.max(horizontal) / tan
    }).fold(0., f32::max)
}

// Wide visitor shots move the eye back well past the manual zoom limit.
// Leave room beyond the clearing for the roots of the farthest trees.
const NEAR_FAR: Vec2 = Vec2::new(0.2, 80.0);

/// Seconds a bootprint takes to blow away, and the shader's names for them.
const PRINT_LIFE: f32 = 55.0;
const PRINTS: [&str; 6] = ["uPrint[0]", "uPrint[1]", "uPrint[2]", "uPrint[3]", "uPrint[4]", "uPrint[5]"];

/// Share of a toss spent winding up.
const WINDUP: f32 = 0.12;
/// The pan hits its perch a beat before the toss settles.
const PAN_IMPACT: f32 = 0.85;

/// Bit positions shared with the page's sound bank. Multiple occurrences of
/// the same cue before the next read play as one sound.
mod sound {
    pub const LAUNCH: u32 = 1 << 0;
    pub const CLUNK: u32 = 1 << 1;
    pub const CATCH: u32 = 1 << 2;
    pub const CRUNCH: u32 = 1 << 3;
    pub const GULP: u32 = 1 << 4;
    pub const EGG: u32 = 1 << 5;
    pub const BACON: u32 = 1 << 6;
    pub const STEP: u32 = 1 << 7;
    pub const KICK: u32 = 1 << 8;
    pub const KNOCK: u32 = 1 << 9;
    pub const PATTER: u32 = 1 << 10;
    pub const TUG: u32 = 1 << 11;
    pub const WHOOSH: u32 = 1 << 12;
    pub const LAND: u32 = 1 << 13;
    pub const BREATH: u32 = 1 << 14;
    pub const WHISPER: u32 = 1 << 15;
    pub const SLEEVE: u32 = 1 << 16;
    pub const CHARCOAL: u32 = 1 << 17;
    pub const WOOD: u32 = 1 << 18;
    pub const EMBER: u32 = 1 << 19;
    pub const KINDLE: u32 = 1 << 20;
    pub const SIGH: u32 = 1 << 21;
    pub const CRACKLE: u32 = 1 << 22;
    pub const CRUMBS: u32 = 1 << 23;
    pub const BOARD: u32 = 1 << 24;
    pub const SCRAPE: u32 = 1 << 25;
    pub const SET_DOWN: u32 = 1 << 26;
    pub const LIFT: u32 = 1 << 27;
    pub const DROP: u32 = 1 << 28;
    pub const HOOT: u32 = 1 << 29;
    pub const RUFFLE: u32 = 1 << 30;

    pub fn pan(from: f32, to: f32, duration: f32) -> u32 {
        let due = |at: f32| from < at * duration && at * duration <= to;
        let mut cues = 0;
        if due(super::WINDUP) { cues |= LAUNCH; }
        if due(super::PAN_IMPACT) { cues |= CLUNK; }
        cues
    }
}

/// Leave room for the pan above the target, its back row and a rasher turned
/// end-on. Split any shortfall between looking up and easing back so the
/// spirit stays in view. A deliberate close-up still gets the same zoom.
fn toss_framing(target: Vec3, radius: f32, fov: f32, progress: f32, lift: f32) -> (Vec3, f32) {
    let room = radius.max(CLOSE_UP_RADIUS) * (0.5 * fov).sin();
    let extra = (1.20 + lift - room).max(0.0);
    // The earliest and latest pieces crest about a third of a toss apart.
    let amount = extra * smooth(0.0, 0.32, progress) * (1.0 - smooth(0.67, 1.0, progress));
    (target + Vec3::Y * (0.60 * amount), radius + 1.50 * amount)
}

const REACH_T: f32 = 0.5;
const CARRY_T: f32 = 0.62;
const FEED_T: f32 = 0.38;
const RETRACT_T: f32 = 0.5;
const CHEW_T: f32 = 2.8;

fn ease_io(x: f32) -> f32 {
    if x < 0.5 { 2.0 * x * x } else { 1.0 - (-2.0 * x + 2.0).powi(2) / 2.0 }
}
fn ease_out(x: f32) -> f32 {
    1.0 - (1.0 - x).powi(3)
}
fn bez(a: Vec3, c: Vec3, b: Vec3, t: f32) -> Vec3 {
    a.lerp(c, t).lerp(c.lerp(b, t), t)
}
fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let u = ((x - a) / (b - a)).clamp(0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}

fn ease_out_back(u: f32) -> f32 {
    let (c1, c3) = (1.70158, 2.70158);
    1.0 + c3 * (u - 1.0).powi(3) + c1 * (u - 1.0).powi(2)
}

/// The white spreads immediately. The yolk holds its shape for a beat, then
/// flattens and rebounds once. Divide out the parent white's scale so the
/// dome keeps its own volume and its foot stays planted on the white.
fn egg_landing(age: f32) -> (Vec3, Vec3) {
    let spread = ease_out((age / 0.55).clamp(0.0, 1.0));
    let radius = 0.40 + 0.60 * spread;
    let white = Vec3::new(radius, 1.0 + 0.48 * (1.0 - spread), radius);
    let settle = smooth(0.08, 0.31, age);
    let bounce = smooth(0.08, 0.24, age) * (1.0 - smooth(0.24, 0.65, age));
    let width = 0.69 + 0.31 * settle + 0.06 * bounce;
    let yolk = Vec3::new(width, 1.0 + 0.18 * (1.0 - settle) - 0.15 * bounce, width);
    (white, yolk / white)
}

struct Pointer {
    id: i32,
    x: f32,
    y: f32,
}

struct Progs {
    bacon: Prog,
    white: Prog,
    yolk: Prog,
    iron: Prog,
    shell: Prog,
    wood: Prog,
    camper: Prog,
    ground: Prog,
    boot: Prog,
    fur: Prog,
    beetle: Prog,
    glow: Prog,
    dust: Prog,
    hull: Prog,
    fire: Prog,
    fire_over: Prog,
    steam: Prog,
    oil: Prog,
    points: Prog,
    bright: Prog,
    blur: Prog,
    comp: Prog,
    fx: Prog,
}

/// The plane the face is painted on. It turns with the camera, the way an animator cheats a face to the lens.
#[derive(Clone, Copy)]
struct FacePlane {
    r: Vec3,
    u: Vec3,
    f: Vec3,
    /// The point on the body's skin between the eyes.
    o: Vec3,
    /// sin and cos of the turn.
    aim: Vec2,
}

/// The pixel budget can hold the buffer size steady even when a CSS resize
/// changes the resolution at which the fire is marched.
#[derive(Clone, Copy, Debug, PartialEq)]
struct RenderSize {
    w: i32,
    h: i32,
    fire_scale: f32,
}

impl RenderSize {
    fn new(w: i32, h: i32, css_w: f32) -> Self {
        let (w, h) = (w.max(1), h.max(1));
        let scale: f32 = if w as f32 / css_w >= 1.5 { 0.5 } else { 0.75 };
        let fire_scale = scale.min((700_000.0 / (w as f32 * h as f32)).sqrt());
        Self { w, h, fire_scale }
    }
}

struct Targets {
    msaa: Msaa,
    depth: WebGlTexture,
    /// The resolved scene, without and with its depth attached.
    flat: WebGlFramebuffer,
    deep: WebGlFramebuffer,
    fire: Target,
    scene: Target,
    glow: Target,
    half_a: Target,
    half_b: Target,
    q_a: Target,
    q_b: Target,
}

#[wasm_bindgen]
pub struct App {
    gl: GL,
    p: Progs,
    nodes: Vec<Node>,
    order: Vec<usize>,
    meshes: Vec<Vec<Prim>>,
    quad: Mesh,
    beetle: Mesh,
    perches: Vec<Vec3>,
    daylight: light::Daylight,
    weather: weather::Weather,
    rain: rain::Rain,
    spray: rain::Spray,
    tarp: tarp::Tarp,
    grove: grove::Grove,
    empty: WebGlVertexArrayObject,
    embers: Option<Mesh>,
    burst: Option<Mesh>,
    sparks: Option<Mesh>,
    beads: Option<Mesh>,
    fire_box: Mesh,
    fire_box_wide: Mesh,
    noise: WebGlTexture,
    plumes: Vec<Plume>,
    /// Oil and yolk uniforms use this order: three rashers, then three eggs.
    food: [Food; 6],
    strips: [Vec4; 3],
    strip_hl: Vec3,
    strip_hw: Vec3,
    bacon_phase: HashMap<usize, f32>,
    /// Each egg on the pan floor: centre x, z and radius. And each yolk on its white.
    eggs: [Vec4; 3],
    yolks: [Vec3; 3],
    yolk_nodes: [usize; 3],
    /// Yolks slosh on springs: offset and speed, pushed by the skillet.
    wob: [(Vec2, Vec2); 3],
    pan_v: Vec3,
    logs: [Vec4; 2],
    log_r: Vec2,
    // framebuffer
    size: RenderSize,
    css_w: f32,
    css_h: f32,
    hdr: bool,
    samples: i32,
    rt: Option<Targets>,
    // camera
    target: Vec3,
    radius: f32,
    theta: f32,
    phi: f32,
    d_theta: f32,
    d_phi: f32,
    fov: f32,
    pointers: Vec<Pointer>,
    down_at: Option<(f32, f32, f64)>,
    moved: f32,
    pinch: Option<f32>,
    pointer_ndc: Vec2,
    pointer_seen: f32,
    // animation
    clock: f32,
    time: f32,
    reduced: bool,
    rng: Rng,
    next_blink: f32,
    blink_t: f32,
    double_blink: bool,
    gaze: Vec2,
    gaze_target: Vec2,
    next_glance: f32,
    mumble_t: f32,
    next_mumble: f32,
    mumble_phase: f32,
    saute_t: f32,
    burst_at: f32,
    pending_sounds: u32,
    landing_due: bool,
    sizzle: f32,
    expr: Expr,
    expr_goal: Expr,
    mood: Mood,
    next_expr: f32,
    dart_t: f32,
    dart_side: f32,
    spin: f32,
    face_off: Vec2,
    after_flip: Option<(Mood, f32)>,
    toss_dur: f32,
    toss_lift: f32,
    toss_tilt: f32,
    toss_push: f32,
    arms: [Arm; 2],
    fx: fx::Fx,
    snack_on: bool,
    chomp_t: f32,
    chew_until: f32,
    last_jaw: f32,
    gulp_fired: bool,
    refill_on: bool,
    last_eat: f32,
    lean: Vec3,
    shells: Vec<Mat4>,
    shell_mesh: Option<usize>,
    last_reaction: Mood,
    forced_drops: usize,
    dizzy_amt: f32,
    // derived each frame
    flare: f32,
    lid: f32,
    /// Squash and stretch, on a spring, and how far fire has crept along the logs.
    pop: (f32, f32),
    burn: f32,
    face: FacePlane,
    /// Which way he is facing, about the vertical. He turns to keep looking at whoever is watching.
    head: f32,
    mumble: f32,
    tossing: bool,
    boost: f32,
    flicker: f32,
    light: light::Light,
    /// Previous camera position and target for mixing consecutive fire frames.
    seen: Option<(Vec3, Vec3)>,
    frames: u32,
    dt: f32,
    /// How high the fire is reaching just now.
    gust: f32,
    /// How hard the skillet just came down, 1 fading to 0.
    bang: f32,
    i_pan: usize,
    i_root: usize,
    i_body: usize,
    // ---- things that happen by themselves
    visitors: Option<Visitors>,
    camper: Vec<Piece>,
    toast: Option<(Vec<Piece>, Prog)>,
    pets: Option<pets::Pets>,
    owl: Option<owl::Pepper>,
    beds: [firewood::Bed; 2],
    timber: [charcoal::Timber; 2],
    visit: Option<Guest>,
    /// How often each kind has come, which two came last, and the one that has been sent for.
    visits: [u32; guest::KINDS],
    last_two: [Option<usize>; 2],
    sent_for: Option<usize>,
    next_visit: f32,
    /// The arm doing the mending, and how brightly it lights what's around it.
    mender: Option<usize>,
    hand_light: Vec4,
    dust: dust::Dust,
    /// Bootprints: x, z, heading, side of the body; and when each was made.
    prints: Vec<(Vec4, f32)>,
    /// The ground shaking: when, how hard.
    quake: (f32, f32),
    /// The bows of the laces, on springs.
    flop: [(Vec3, Vec3, Vec3); 2],
    /// The stones that get kicked, on the left and on the right, and the shape of every stone.
    loose: [usize; 2],
    shapes: HashMap<usize, Vec<Vec3>>,
}

fn err(e: impl ToString) -> JsValue {
    JsValue::from_str(&e.to_string())
}

fn points_mesh(gl: &GL, a: &[f32], b: &[f32]) -> Mesh {
    gfx::mesh(gl, &[(0, 4, a), (1, 4, b)], None)
}

fn free_targets(gl: &GL, rt: &Targets) {
    rt.msaa.free(gl);
    gl.delete_texture(Some(&rt.depth));
    gl.delete_framebuffer(Some(&rt.flat));
    gl.delete_framebuffer(Some(&rt.deep));
    for t in [&rt.scene, &rt.glow, &rt.fire, &rt.half_a, &rt.half_b, &rt.q_a, &rt.q_b] {
        t.free(gl);
    }
}

fn build_targets(gl: &GL, size: RenderSize, samples: i32, hdr: bool) -> Result<Targets, String> {
    let RenderSize { w, h, fire_scale } = size;
    let scene = Target::new(gl, w, h, hdr)?;
    let glow = match Target::new(gl, w, h, false) {
        Ok(t) => t,
        Err(e) => {
            scene.free(gl);
            return Err(e);
        }
    };
    let depth = match gfx::depth_texture(gl, w, h) {
        Ok(d) => d,
        Err(e) => {
            scene.free(gl);
            glow.free(gl);
            return Err(e);
        }
    };
    let cleanup_base = |gl: &GL| {
        scene.free(gl);
        glow.free(gl);
        gl.delete_texture(Some(&depth));
    };
    let msaa = match Msaa::new(gl, w, h, samples, hdr) {
        Ok(m) => m,
        Err(e) => {
            cleanup_base(gl);
            return Err(e);
        }
    };
    let flat = match gfx::framebuffer(gl, &scene.tex, &glow.tex, None) {
        Ok(fb) => fb,
        Err(e) => {
            msaa.free(gl);
            cleanup_base(gl);
            return Err(e);
        }
    };
    let deep = match gfx::framebuffer(gl, &scene.tex, &glow.tex, Some(&depth)) {
        Ok(fb) => fb,
        Err(e) => {
            gl.delete_framebuffer(Some(&flat));
            msaa.free(gl);
            cleanup_base(gl);
            return Err(e);
        }
    };
    let specs = [
        ((w as f32 * fire_scale).ceil() as i32, (h as f32 * fire_scale).ceil() as i32, hdr),
        ((w / 2).max(1), (h / 2).max(1), hdr),
        ((w / 2).max(1), (h / 2).max(1), hdr),
        ((w / 4).max(1), (h / 4).max(1), hdr),
        ((w / 4).max(1), (h / 4).max(1), hdr),
    ];
    let mut extras: Vec<Target> = Vec::with_capacity(5);
    for (tw, th, thdr) in specs {
        match Target::new(gl, tw.max(1), th.max(1), thdr) {
            Ok(t) => extras.push(t),
            Err(e) => {
                for t in &extras {
                    t.free(gl);
                }
                gl.delete_framebuffer(Some(&deep));
                gl.delete_framebuffer(Some(&flat));
                msaa.free(gl);
                cleanup_base(gl);
                return Err(e);
            }
        }
    }
    let mut it = extras.into_iter();
    Ok(Targets {
        msaa,
        flat,
        deep,
        fire: it.next().unwrap(),
        depth,
        scene,
        glow,
        half_a: it.next().unwrap(),
        half_b: it.next().unwrap(),
        q_a: it.next().unwrap(),
        q_b: it.next().unwrap(),
    })
}

/// Box the flame volume is ray-marched inside (world space).
fn box_mesh(gl: &GL, lo: Vec3, hi: Vec3) -> Mesh {
    let pos: Vec<f32> = (0..8u32)
        .flat_map(|i| {
            [
                if i & 1 != 0 { hi.x } else { lo.x },
                if i & 2 != 0 { hi.y } else { lo.y },
                if i & 4 != 0 { hi.z } else { lo.z },
            ]
        })
        .collect();
    let idx: [u32; 36] = [0, 2, 3, 0, 3, 1, 4, 5, 7, 4, 7, 6, 0, 4, 6, 0, 6, 2, 1, 3, 7, 1, 7, 5, 0, 1, 5, 0, 5, 4, 2, 6, 7, 2, 7, 3];
    gfx::mesh(gl, &[(0, 3, &pos)], Some(&idx))
}

/// Tileable 3D value noise (two octaves) that the flames scroll through.
const BODY_RAD: Vec3 = Vec3::new(1.12, 0.64, 1.00);
/// Where the mouth sits on the face plane.
const LIPS: Vec2 = Vec2::new(0.0, -0.245);
/// Size of the face on the body.
const FACE_SIZE: f32 = 1.17;

#[wasm_bindgen]
impl App {
    #[wasm_bindgen(constructor)]
    pub fn new(canvas: HtmlCanvasElement, glb: &[u8], reduced: bool) -> Result<App, JsValue> {
        let opts = js_sys::Object::new();
        js_sys::Reflect::set(&opts, &"antialias".into(), &false.into())?;
        js_sys::Reflect::set(&opts, &"alpha".into(), &false.into())?;
        js_sys::Reflect::set(&opts, &"powerPreference".into(), &"high-performance".into())?;
        let gl: GL = canvas.get_context_with_context_options("webgl2", &opts)?.ok_or("WebGL2 unavailable")?.dyn_into()?;
        let hdr = gl.get_extension("EXT_color_buffer_float").ok().flatten().is_some();
        let max_samples = gl.get_parameter(GL::MAX_SAMPLES)?.as_f64().unwrap_or(4.0) as i32;
        // Ink lines need four samples to stay clean.
        let samples = max_samples.clamp(0, 4);

        use shaders::*;
        let prog = |name: &str, vs: String, fs: String| gfx::program(&gl, name, &vs, &fs).map_err(err);
        let p = Progs {
            bacon: prog("bacon", cel_vs(), bacon_fs())?,
            white: prog("egg white", cel_vs(), white_fs())?,
            yolk: prog("yolk", cel_vs(), yolk_fs())?,
            iron: prog("iron", cel_vs(), iron_fs())?,
            shell: prog("shell", cel_vs(), shell_fs())?,
            wood: prog("wood", cel_vs(), wood_fs())?,
            camper: prog("camper", cel_vs(), camper_fs())?,
            ground: prog("ground", cel_vs(), ground_fs())?,
            boot: prog("boot", cel_vs(), boot_fs())?,
            fur: prog("fur", cel_vs(), fur_fs())?,
            beetle: prog("firefly", beetle::vs(), beetle::fs())?,
            glow: prog("firefly glow", beetle::glow_vs(), beetle::glow_fs())?,
            dust: prog("dust", dust_vs(), dust_fs())?,
            hull: prog("hull", hull_vs(), hull_fs())?,
            fire: prog("fire", flame::box_vs(), flame::march_fs())?,
            fire_over: prog("fire over", flame::box_vs(), flame::over_fs())?,
            steam: prog("steam", steam_vs(), steam_fs())?,
            oil: prog("oil", cel_vs(), oil_fs())?,
            points: prog("points", points_vs(), points_fs())?,
            bright: prog("bright", fullscreen_vs(), bright_fs())?,
            blur: prog("blur", fullscreen_vs(), blur_fs())?,
            comp: prog("composite", fullscreen_vs(), composite_fs())?,
            fx: prog("fx", fx_vs(), fx_fs())?,
        };

        let light = light::Light::new(&gl).map_err(err)?;

        // ---- the Blender asset
        let asset = assets::load(glb).map_err(err)?;
        let mut meshes = Vec::new();
        for prims in &asset.meshes {
            let mut out = Vec::new();
            for pr in prims {
                let pos: Vec<f32> = pr.pos.iter().flatten().copied().collect();
                let nrm: Vec<f32> = pr.nrm.iter().flatten().copied().collect();
                let uv: Vec<f32> = match &pr.uv {
                    Some(u) => u.iter().flatten().copied().collect(),
                    None => vec![0.0; pr.pos.len() * 2],
                };
                let mesh = gfx::mesh(&gl, &[(0, 3, &pos), (1, 3, &nrm), (2, 2, &uv)], Some(&pr.idx));
                let m = pr.material.as_str();
                let nth = || m.chars().last().and_then(|c| c.to_digit(10)).unwrap_or(1);
                let kind = match m {
                    _ if m.starts_with("M_Bacon") => Kind::Bacon(nth() as f32),
                    _ if m.starts_with("M_Egg") => Kind::Egg(nth() as usize - 1),
                    "M_Oil" => Kind::Oil,
                    "M_Yolk" => Kind::Yolk,
                    "M_Shell" => Kind::Shell,
                    "M_Ground" => Kind::Ground,
                    "M_Bark" => Kind::Wood(0.0),
                    "M_Split" => Kind::Wood(1.0),
                    "M_End" => Kind::Wood(2.0),
                    "M_Coal" => Kind::Wood(3.0),
                    "M_Stone" => Kind::Wood(4.0),
                    _ => Kind::Iron,
                };
                let half = pr.pos.iter().fold(Vec3::ZERO, |a, v| a.max(Vec3::from(*v).abs()));
                out.push(Prim { mesh, kind, half });
            }
            meshes.push(out);
        }
        let mut names = HashMap::new();
        let mut nodes: Vec<Node> = Vec::new();
        for (i, n) in asset.nodes.iter().enumerate() {
            names.insert(n.name.as_str(), i);
            nodes.push(Node {
                parent: n.parent,
                bt: n.t,
                br: n.r,
                bs: n.s,
                t: n.t,
                r: n.r,
                s: n.s,
                mesh: n.mesh,
                world: Mat4::IDENTITY,
                smear: Vec3::ZERO,
            });
        }
        let get = |n: &str| names.get(n).copied().ok_or_else(|| err(format!("missing node {n}")));
        let i_pan = get("Pan")?;
        let i_root = get("SpiritRoot")?;
        let i_body = get("SpiritBody")?;

        // quad: x -0.5..0.5, y 0..1
        let quad = gfx::mesh(
            &gl,
            &[
                (0, 3, &[-0.5, 0.0, 0.0, 0.5, 0.0, 0.0, 0.5, 1.0, 0.0, -0.5, 0.0, 0.0, 0.5, 1.0, 0.0, -0.5, 1.0, 0.0]),
                (2, 2, &[0.0, 0.0, 1.0, 0.0, 1.0, 1.0, 0.0, 0.0, 1.0, 1.0, 0.0, 1.0]),
            ],
            None,
        );
        let empty = gl.create_vertex_array().ok_or("vao")?;
        let fire_box = box_mesh(&gl, flame::MIN, flame::MAX);
        let fire_box_wide = box_mesh(&gl, flame::WIDE_MIN, flame::WIDE_MAX);
        let dust = dust::Dust::new(&gl);
        let fxs = fx::Fx::new(&gl);
        let shell_mesh = names.get("EggShell").and_then(|&i| nodes[i].mesh);
        let noise = flame::noise(&gl);

        let beetle = beetle::mesh(&gl);
        let mut order = asset.order.clone();
        let logs = [get("Log1")?, get("Log2")?];
        let timber = [nodes[logs[0]].mesh.ok_or("Log1 mesh")?, nodes[logs[1]].mesh.ok_or("Log2 mesh")?].map(|whole| {
            charcoal::Timber::new(&gl, whole, &asset.meshes[whole], &mut meshes)
        });
        let beds = logs.map(|i| firewood::Bed::new(i, &mut nodes, &mut order));
        let mut app = App {
            beetle,
            perches: Vec::new(),
            daylight: light::Daylight::default(),
            weather: weather::Weather::new(reduced),
            rain: rain::Rain::new(reduced),
            spray: rain::Spray::new(&gl).map_err(err)?,
            tarp: tarp::Tarp::new(&gl).map_err(err)?,
            grove: grove::Grove::new(&gl).map_err(err)?,
            gl,
            p,
            nodes,
            order,
            meshes,
            quad,
            empty,
            embers: None,
            burst: None,
            sparks: None,
            beads: None,
            fire_box,
            fire_box_wide,
            noise,
            plumes: Vec::new(),
            food: [
                Food::new(get("Bacon1")?, false),
                Food::new(get("Bacon2")?, false),
                Food::new(get("Bacon3")?, false),
                Food::new(get("Egg1")?, true),
                Food::new(get("Egg2")?, true),
                Food::new(get("Egg3")?, true),
            ],
            strips: [Vec4::ZERO; 3],
            strip_hl: Vec3::ZERO,
            strip_hw: Vec3::ZERO,
            bacon_phase: HashMap::new(),
            eggs: [Vec4::ZERO; 3],
            yolks: [Vec3::ZERO; 3],
            yolk_nodes: [get("Egg1_Yolk")?, get("Egg2_Yolk")?, get("Egg3_Yolk")?],
            wob: [(Vec2::ZERO, Vec2::ZERO); 3],
            pan_v: Vec3::ZERO,
            logs: [Vec4::ZERO; 2],
            log_r: Vec2::ZERO,
            size: RenderSize::new(1, 1, 1.0),
            css_w: 1.0,
            css_h: 1.0,
            hdr,
            samples,
            rt: None,
            target: DEFAULT_TARGET,
            radius: DEFAULT_RADIUS,
            theta: 0.0,
            phi: DEFAULT_PHI,
            d_theta: 0.0,
            d_phi: 0.0,
            fov: 32f32.to_radians(),
            pointers: Vec::new(),
            down_at: None,
            moved: 0.0,
            pinch: None,
            pointer_ndc: Vec2::ZERO,
            pointer_seen: -99.0,
            clock: 0.0,
            time: 0.0,
            reduced,
            rng: Rng(0x9E3779B9),
            next_blink: 1.8,
            blink_t: -1.0,
            double_blink: false,
            gaze: Vec2::ZERO,
            gaze_target: Vec2::ZERO,
            next_glance: 2.5,
            mumble_t: -99.0,
            next_mumble: 4.0,
            mumble_phase: 0.0,
            saute_t: -99.0,
            burst_at: -99.0,
            pending_sounds: 0,
            landing_due: false,
            sizzle: 1.0,
            expr: Expr::REST,
            expr_goal: Expr::REST,
            mood: Mood::Content,
            next_expr: 1.5,
            dart_t: 0.0,
            dart_side: 1.0,
            spin: 0.0,
            face_off: Vec2::ZERO,
            after_flip: None,
            toss_dur: 1.35,
            toss_lift: 0.24,
            toss_tilt: 0.24,
            toss_push: 0.16,
            arms: [Arm::new(-1.0), Arm::new(1.0)],
            fx: fxs,
            snack_on: false,
            chomp_t: -99.0,
            chew_until: -99.0,
            last_jaw: 0.0,
            gulp_fired: false,
            refill_on: false,
            last_eat: -99.0,
            lean: Vec3::ZERO,
            shells: Vec::new(),
            shell_mesh,
            last_reaction: Mood::Content,
            forced_drops: 0,
            dizzy_amt: 0.0,
            flare: 0.0,
            lid: 1.0,
            pop: (0.0, 0.0),
            burn: 0.0,
            face: FacePlane { r: Vec3::X, u: Vec3::Y, f: Vec3::Z, o: Vec3::Z, aim: Vec2::Y },
            head: 0.0,
            mumble: 0.0,
            tossing: false,
            boost: 0.0,
            flicker: 1.0,
            light,
            seen: None,
            frames: 0,
            dt: 0.0,
            gust: 1.0,
            bang: 0.0,
            i_pan,
            i_root,
            i_body,
            visitors: None,
            camper: Vec::new(),
            toast: None,
            pets: None,
            owl: None,
            beds,
            timber,
            visit: None,
            visits: [0; guest::KINDS],
            last_two: [None; 2],
            sent_for: None,
            next_visit: 14.0,
            mender: None,
            hand_light: Vec4::ZERO,
            dust,
            prints: Vec::new(),
            quake: (-99.0, 0.0),
            flop: [(Vec3::ZERO, Vec3::ZERO, Vec3::ZERO); 2],
            loose: [get("Stone8")?, get("Stone5")?],
            shapes: HashMap::new(),
        };
        // the two stones that get kicked stand a little clear of the others
        for (i, at) in app.loose.into_iter().zip(SOCKETS) {
            app.nodes[i].bt = at;
            app.nodes[i].t = at;
            let shape = app.nodes[i].mesh.map_or(Vec::new(), |m| asset.meshes[m].iter().flat_map(|p| p.pos.iter().map(|v| Vec3::from(*v))).collect());
            app.shapes.insert(i, shape);
        }
        app.update_world();
        // Save the actual crests after seating the two loose stones in their sockets.
        for (i, node) in asset.nodes.iter().enumerate().filter(|(_, n)| n.name.starts_with("Stone")) {
            let Some(mesh) = node.mesh else { continue };
            let world = app.nodes[i].world;
            let top = asset.meshes[mesh].iter().flat_map(|p| &p.pos)
                .map(|&v| world.transform_point3(v.into())).max_by(|a, b| a.y.total_cmp(&b.y));
            if let Some(p) = top { app.perches.push(p); }
            app.rain.stone(i, &app.nodes[i], &asset.meshes[mesh]);
        }
        app.build_effects(&asset, get)?;
        Ok(app)
    }

    pub fn resize(&mut self, w: i32, h: i32, css_w: f32, css_h: f32) {
        self.css_w = css_w.max(1.0);
        self.css_h = css_h.max(1.0);
        if self.gl.is_context_lost() {
            self.rt = None;
            return;
        }
        let size = RenderSize::new(w, h, self.css_w);
        if self.size == size && self.rt.is_some() { return; }
        self.size = size;
        self.seen = None;
        let aspect = size.w as f32 / size.h as f32;
        self.fov = camera_fov(aspect);
        if let Some(rt) = self.rt.take() {
            free_targets(&self.gl, &rt);
        }
        let mut attempts = Vec::with_capacity(3);
        attempts.push((self.samples, self.hdr));
        if self.hdr {
            attempts.push((self.samples, false));
        }
        if self.samples > 0 {
            attempts.push((0, false));
        }
        for (samples, hdr) in attempts {
            if let Ok(rt) = build_targets(&self.gl, size, samples, hdr) {
                self.samples = samples;
                self.hdr = hdr;
                self.rt = Some(rt);
                break;
            }
        }
    }

    pub fn pointer_down(&mut self, id: i32, x: f32, y: f32, now: f64) {
        self.pointers.retain(|p| p.id != id);
        self.pointers.push(Pointer { id, x, y });
        if self.pointers.len() == 1 {
            self.down_at = Some((x, y, now));
            self.moved = 0.0;
        } else {
            self.down_at = None;
            self.pinch = Some(self.pinch_dist());
        }
        self.note_pointer(x, y);
    }

    pub fn pointer_move(&mut self, id: i32, x: f32, y: f32) {
        self.note_pointer(x, y);
        let Some(k) = self.pointers.iter().position(|p| p.id == id) else { return };
        let (px, py) = (self.pointers[k].x, self.pointers[k].y);
        self.pointers[k].x = x;
        self.pointers[k].y = y;
        if self.pointers.len() == 1 {
            let (dx, dy) = (x - px, y - py);
            self.moved += dx.abs() + dy.abs();
            let s = TAU / self.css_h * 0.75;
            self.d_theta -= dx * s;
            self.d_phi -= dy * s;
        } else {
            let d = self.pinch_dist();
            if let Some(p0) = self.pinch {
                if d > 1.0 && p0 > 1.0 {
                    self.radius = (self.radius * p0 / d).clamp(ZOOM.0, ZOOM.1);
                }
            }
            self.pinch = Some(d);
        }
    }

    pub fn pointer_up(&mut self, id: i32, _x: f32, _y: f32, now: f64) {
        let single = self.pointers.len() == 1;
        self.pointers.retain(|p| p.id != id);
        if single {
            if let Some((_, _, t0)) = self.down_at.take() {
                if self.moved < 8.0 && now - t0 < 450.0 {
                    self.tap();
                }
            }
        }
        if self.pointers.len() < 2 {
            self.pinch = None;
        }
    }

    /// Load the models for things that happen now and then. Until this is called, nothing does.
    pub fn add_visitors(&mut self, glb: &[u8]) -> Result<(), JsValue> {
        let asset = assets::load(glb).map_err(err)?;
        let gl = &self.gl;
        let piece = |pr: &assets::Prim, mirror: bool| {
            let x = if mirror { -1.0 } else { 1.0 };
            let flip = |v: &[[f32; 3]]| v.iter().flat_map(|p| [p[0] * x, p[1], p[2]]).collect::<Vec<f32>>();
            let uv: Vec<f32> = pr.uv.as_ref().map_or_else(|| vec![0.0; pr.pos.len() * 2], |u| u.iter().flatten().copied().collect());
            let mut idx = pr.idx.clone();
            if mirror {
                for triangle in idx.as_chunks_mut::<3>().0 {
                    triangle.swap(1, 2);
                }
            }
            let part = match pr.material.as_str() {
                "M_Leather" | "M_FurHead" => 0.0,
                "M_Sole" | "M_FurBody" => 1.0,
                "M_Lace" | "M_FurArm" => 2.0,
                "M_Brass" | "M_FurHand" => 3.0,
                "M_Wool" | "M_FurTail" => 4.0,
                "M_Cloth" | "M_FurEar" => 5.0,
                "M_FurNose" => 6.0,
                "M_FurEye" => 7.0,
                _ => 8.0,
            };
            Piece { mesh: gfx::mesh(gl, &[(0, 3, &flip(&pr.pos)), (1, 3, &flip(&pr.nrm)), (2, 2, &uv)], Some(&idx)), part }
        };
        let of = |start: &str, mirror: bool| -> Vec<Piece> {
            asset.nodes.iter().filter(|n| n.name.starts_with(start)).filter_map(|n| n.mesh).flat_map(|m| asset.meshes[m].iter().map(|p| piece(p, mirror)).collect::<Vec<_>>()).collect()
        };
        let raccoon = Raccoon {
            head: of("RacHead", false),
            ears: [of("RacEar", false), of("RacEar", true)],
            body: of("RacBody", false),
            arm: of("RacArm", false),
            hands: [of("RacHand", true), of("RacHand", false)],
            tail: of("RacTail", false),
        };
        let v = Visitors { boots: [of("Boot", false), of("Boot", true)], leg: of("Leg", false), raccoon };
        if v.boots[0].is_empty() || v.leg.is_empty() || v.raccoon.head.is_empty() {
            return Err(err("somebody is missing from the visitors' model"));
        }
        self.visitors = Some(v);
        self.next_visit = self.next_visit.max(self.clock + 6.0);
        Ok(())
    }

    pub fn add_camper(&mut self, glb: &[u8]) -> Result<(), JsValue> {
        self.camper = camper::load(&self.gl, glb, &firewood::PARTS).map_err(err)?;
        Ok(())
    }

    pub fn camper_unavailable(&mut self) {
        if matches!(self.sent_for, Some(0 | firewood::KIND | toast::KIND)) { self.sent_for = None; }
    }

    pub fn add_toast(&mut self, glb: &[u8]) -> Result<(), JsValue> {
        let mut kit = camper::load(&self.gl, glb, &toast::PARTS).map_err(err)?;
        // Leave room for all fourteen pieces of the camper after the hand.
        for p in kit.iter_mut().filter(|p| p.part >= 6.) {
            p.part += firewood::PARTS.len() as f32;
        }
        let paint = gfx::program(&self.gl, "toast", &shaders::cel_vs(), &shaders::toast_fs()).map_err(err)?;
        self.toast = Some((kit, paint));
        Ok(())
    }

    pub fn toast_unavailable(&mut self) {
        if self.sent_for == Some(toast::KIND) { self.sent_for = None; }
    }

    pub fn add_pets(&mut self, glb: &[u8]) -> Result<(), JsValue> {
        self.pets = Some(pets::Pets::load(&self.gl, glb).map_err(err)?);
        Ok(())
    }

    pub fn pets_unavailable(&mut self) {
        if self.sent_for == Some(pets::KIND) { self.sent_for = None; }
    }

    pub fn add_owl(&mut self, glb: &[u8]) -> Result<(), JsValue> {
        self.owl = Some(owl::Pepper::load(&self.gl, glb).map_err(err)?);
        Ok(())
    }

    pub fn owl_unavailable(&mut self) {
        if self.sent_for == Some(owl::KIND) { self.sent_for = None; }
    }

    /// Send for a visitor (0 hiker, 1 raccoon, 2 firefly, 3 firewood, 4 toast, 5 pets, 6 owl). They come at once, or as soon as the fire is free.
    pub fn send_for(&mut self, kind: usize) {
        if kind < guest::KINDS && self.on_stage() != kind as i32 {
            self.sent_for = Some(kind);
        }
    }

    /// Who is here now, by the same numbers, or -1.
    pub fn on_stage(&self) -> i32 {
        self.visit.as_ref().map_or(-1, |v| v.kind() as i32)
    }

    /// Who has been sent for and hasn't come yet, or -1.
    pub fn expected(&self) -> i32 {
        self.sent_for.map_or(-1, |k| k as i32)
    }

    /// Drain the sound cues since the previous read, including taps between frames.
    pub fn take_sounds(&mut self) -> u32 {
        std::mem::take(&mut self.pending_sounds)
    }

    /// How much food is sizzling, from zero to one, as drawn in the last frame.
    pub fn sizzle(&self) -> f32 {
        self.sizzle
    }

    /// Restore the saved light before the first frame without playing the transition.
    pub fn set_day(&mut self, day: bool) {
        self.daylight.select(day, self.frames == 0 || self.reduced);
    }

    /// 0 clear, 1 automatic, 2 continuous rain.
    pub fn set_weather(&mut self, mode: u32) { self.weather.select(mode, self.theta); }

    pub fn rain_intensity(&self) -> f32 { self.weather.rain }
    pub fn rain_cover(&self) -> f32 { self.weather.cover }
    pub fn rain_wetness(&self) -> f32 { self.weather.wet }
    pub fn small_device(&mut self, small: bool) { self.rain.size(small); }

    /// Exercise a whole shower without issuing the intervening draw calls.
    pub fn debug_advance(&mut self, seconds: f32) {
        for _ in 0..(seconds.clamp(0., 600.) * 50.).round() as usize {
            self.orbit(0.02);
            self.update(0.02);
        }
        self.seen = None;
    }

    /// Start the dice somewhere new, so no two evenings go the same way.
    pub fn seed(&mut self, n: u32) {
        self.weather.seed(n);
        self.rain.seed(n);
        self.rng = Rng(n | 1);
        self.next_visit = self.clock + self.rng.range(11.0, 26.0);
    }

    /// Testing aid: send the hiker past now, to the right (1) or the left (-1), or the raccoon (0).
    pub fn debug_visit(&mut self, dir: f32) {
        if dir == 0.0 { self.start_raid() } else { self.start_hike(dir.signum()) };
    }

    /// Testing aid (#snack in the URL): every flip sends `n` pieces to the flame hands.
    pub fn force_drops(&mut self, n: u32) {
        self.forced_drops = n.min(2) as usize;
    }

    /// Testing aid: empty the pan at once so the refill from the sky starts now.
    pub fn debug_refill(&mut self) {
        for f in &mut self.food {
            f.state = FState::Eaten;
        }
        self.snack_on = false;
        self.last_eat = self.clock - 2.0;
    }

    /// Debug readout of the choreography (arms, food, face) as JSON.
    pub fn debug_state(&self) -> String {
        let ph = |p: APhase| match p {
            APhase::Rest => "rest",
            APhase::Reach => "reach",
            APhase::Wait => "wait",
            APhase::Carry => "carry",
            APhase::Feed => "feed",
            APhase::Retract => "retract",
        };
        let fs = |s: FState| match s {
            FState::Pan => "pan",
            FState::Held => "held",
            FState::Eaten => "eaten",
            FState::Falling => "falling",
            FState::Taken => "taken",
        };
        let arms: Vec<String> = self.arms.iter().map(|a| format!("\"{}:{:?}\"", ph(a.phase), a.item)).collect();
        let food: Vec<String> = self.food.iter().map(|f| format!("\"{}\"", fs(f.state))).collect();
        format!(
            "{{\"t\":{:.2},\"flip\":{:.2},\"arms\":[{}],\"food\":[{}],\"mood\":\"{:?}\",\"snack\":{},\"chomp\":{:.2},\"chew_until\":{:.2},\"refill\":{},\"visit\":{:.2}}}",
            self.clock, self.saute_t, arms.join(","), food.join(","), self.mood, self.snack_on, self.chomp_t, self.chew_until.min(9999.0), self.refill_on, self.visit.as_ref().map_or(-1.0, |v| v.time())
        )
    }

    /// Testing aid: put the camera at an exact orbit position.
    pub fn debug_view(&mut self, theta: f32, phi: f32, radius: f32) {
        self.theta = theta;
        self.phi = phi.clamp(PHI.0, PHI.1);
        self.radius = radius.clamp(ZOOM.0, ZOOM.1);
        self.d_theta = 0.0;
        self.d_phi = 0.0;
        self.head = theta;
    }

    /// Testing aid: hold one expression, by its place in `Mood::ALL`.
    pub fn debug_mood(&mut self, k: usize) {
        self.set_mood(Mood::ALL[k % Mood::ALL.len()]);
        self.next_expr = self.clock + 1e6;
        self.after_flip = None;
    }

    pub fn wheel(&mut self, dy: f32) {
        self.radius = (self.radius * (1.0 + dy.clamp(-120.0, 120.0) * 0.0012)).clamp(ZOOM.0, ZOOM.1);
    }

    pub fn frame(&mut self, dt: f32) {
        let dt = dt.clamp(1e-4, 0.05);
        (self.dt, self.frames) = (dt, self.frames.wrapping_add(1));
        self.orbit(dt);
        self.update(dt);
        self.render();
    }
}

impl App {
    fn pinch_dist(&self) -> f32 {
        if self.pointers.len() < 2 {
            return 0.0;
        }
        let (a, b) = (&self.pointers[0], &self.pointers[1]);
        ((a.x - b.x).powi(2) + (a.y - b.y).powi(2)).sqrt()
    }

    fn note_pointer(&mut self, x: f32, y: f32) {
        self.pointer_ndc = Vec2::new(x / self.css_w * 2.0 - 1.0, -(y / self.css_h * 2.0 - 1.0));
        self.pointer_seen = self.clock;
    }

    fn tap(&mut self) {
        let t = self.clock;
        let busy = self.refill_on
            || self.snack_on
            || t - self.saute_t < self.toss_dur + 0.1
            || self.arms.iter().any(|a| a.phase != APhase::Rest)
            || !self.food.iter().any(|f| f.state == FState::Pan);
        if busy {
            return; // one thing at a time
        }
        if let Some(Guest::Thief(v)) = &mut self.visit {
            if v.startle() {
                self.pending_sounds |= sound::WHOOSH;
            }
        }
        self.saute_t = t;
        self.landing_due = true;
        self.burst_at = self.time;
        let across = self.face.r;
        let xs = self.food.each_ref().map(|f| self.nodes[f.node].world.w_axis.truncate().dot(across));
        let rng = &mut self.rng;
        self.toss_dur = rng.range(1.2, 1.5);
        self.toss_lift = rng.range(0.17, 0.3);
        self.toss_tilt = rng.range(0.16, 0.3);
        self.toss_push = rng.range(0.09, 0.2);

        // sometimes one or two pieces fly off the pan and a flame hand snatches each one
        let mut pool: Vec<usize> = (0..self.food.len()).filter(|&k| self.food[k].state == FState::Pan).collect();
        let roll = rng.next();
        let want = if self.visit.is_some() { 0 } else if self.forced_drops > 0 { self.forced_drops } else if roll < 0.5 { 0 } else if roll < 0.85 { 1 } else { 2 };
        let mut drops = Vec::new();
        while drops.len() < want && !pool.is_empty() {
            let i = (rng.next() * pool.len() as f32) as usize % pool.len();
            drops.push(pool.swap_remove(i));
        }
        drops.sort_by(|&a, &b| xs[a].partial_cmp(&xs[b]).unwrap_or(std::cmp::Ordering::Equal));

        for f in self.food.iter_mut().filter(|f| f.state == FState::Pan) {
            f.drop = false;
            f.delay = WINDUP * self.toss_dur + rng.range(0.04, 0.24);
            f.dur = rng.range(0.5, 0.78);
            f.height = if f.is_egg { rng.range(0.45, 0.85) } else { rng.range(0.6, 1.15) };
            let a = rng.range(0.0, TAU);
            f.axis = Vec3::new(a.cos(), rng.range(-0.3, 0.3), a.sin()).normalize();
            let roll = rng.next();
            let turns = if f.is_egg {
                if roll < 0.3 { 0.0 } else { TAU }
            } else if roll < 0.15 {
                0.0
            } else if roll < 0.75 {
                TAU
            } else {
                2.0 * TAU
            };
            f.turns = if rng.next() < 0.5 { turns } else { -turns };
            f.yaw = if rng.next() < 0.25 { if rng.next() < 0.5 { TAU } else { -TAU } } else { 0.0 };
            f.wobble = rng.range(-0.35, 0.35);
            let (da, dl) = (rng.range(0.0, TAU), rng.range(0.0, 0.18));
            f.drift = Vec3::new(da.cos() * dl, 0.0, da.sin() * dl);
        }
        for (i, &k) in drops.iter().enumerate() {
            let arm = if drops.len() == 2 { i } else if xs[k] < 0.15 { 0 } else { 1 };
            let side = if arm == 0 { -1.0 } else { 1.0 };
            let f = &mut self.food[k];
            f.drop = true;
            f.arm = arm;
            f.catch_pt = Vec3::new(side * rng.range(1.45, 1.6), rng.range(0.62, 0.78), rng.range(0.95, 1.12));
            f.delay = WINDUP * self.toss_dur + rng.range(0.05, 0.12);
            f.dur = rng.range(0.74, 0.9);
            f.height = rng.range(0.4, 0.7);
            self.arms[arm].item = Some(k);
            self.arms[arm].reach_at = t + f.delay + f.dur - REACH_T;
        }

        // he takes a breath and burns hot, gapes while it's in the air, then has an opinion about the landing
        self.set_mood(Mood::Effort);
        if drops.is_empty() {
            self.next_expr = t + self.toss_dur * 0.86;
            let choices: Vec<Mood> = [Mood::Smug, Mood::Dizzy, Mood::Confused, Mood::Ouch].into_iter().filter(|&m| m != self.last_reaction).collect();
            let reaction = choices[(self.rng.next() * choices.len() as f32) as usize % choices.len()];
            self.last_reaction = reaction;
            let stay = if reaction == Mood::Ouch { self.rng.range(1.3, 1.8) } else { self.rng.range(2.6, 3.8) };
            self.after_flip = Some((reaction, stay));
        } else {
            self.snack_on = true;
            self.chomp_t = -99.0;
            self.chew_until = f32::MAX;
            self.gulp_fired = false;
            self.after_flip = None;
            self.next_expr = t + 99.0;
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

    /// The food the eyes should follow (whatever a hand is going for or holding).
    fn tracked_food(&self) -> Option<Vec3> {
        self.arms.iter().filter_map(|a| a.item).map(|k| self.nodes[self.food[k].node].world.w_axis.truncate()).next()
    }

    /// Where the irises go to look at a point in the world.
    fn gaze_at(&self, p: Vec3) -> Vec2 {
        let d = p - self.face.o;
        Vec2::new(d.dot(self.face.r), d.dot(self.face.u)).normalize_or_zero() * Vec2::new(0.044, 0.056)
    }

    /// Advance both flame arms through reach -> grab -> carry -> feed -> retract.
    fn step_arms(&mut self, t: f32, mouth: Vec3, body_c: Vec3, squash: Vec3) {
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

    fn turned(&self) -> Quat {
        Quat::from_rotation_y(self.head)
    }

    /// Lay the face on the front of the body.
    fn place_face(&mut self) {
        let body = &self.nodes[self.i_body];
        let (c, squash) = (body.world.transform_point3(Vec3::ZERO), body.s / body.bs);
        let aim = Vec2::new(self.head.sin(), self.head.cos());
        let out = |tip: f32| Vec3::new(aim.x * tip.cos(), tip.sin(), aim.y * tip.cos());
        // the skin faces a little above level; the plane it's drawn on tips further, toward the eye
        const TIP: f32 = 0.255;
        let phi = self.angles().y;
        let tip = TIP + self.visit.as_ref().and_then(Guest::firewood).map_or(0., |v| v.lift(phi));
        let on = out(tip);
        let rad = BODY_RAD * squash;
        let local = Vec3::new(0.0, on.y, tip.cos()) / rad;
        let f = out((std::f32::consts::FRAC_PI_2 - phi).clamp(0.10, 0.80) * 0.85);
        let r = Vec3::new(aim.y, 0.0, -aim.x);
        self.face = FacePlane { r, u: f.cross(r), f, o: c + on / local.length(), aim };
    }

    /// Where the painted mouth sits on the flame body, in world space (the snack's target).
    fn mouth_world(&self) -> Vec3 {
        self.face.o + self.face.u * LIPS.y * FACE_SIZE + self.face.f * 0.02
    }

    /// Change expression. A comic face pops: the body jumps a little with it.
    fn set_mood(&mut self, mood: Mood) {
        if mood != self.mood {
            self.pop.1 += match mood {
                Mood::Surprised => 3.4,
                Mood::Ouch => -3.0,
                Mood::Effort => -2.6,
                Mood::Happy | Mood::Gobble => 1.8,
                Mood::Sleepy => -0.5,
                _ => 0.9,
            };
        }
        self.mood = mood;
        let s = if self.rng.next() < 0.5 { 1.0 } else { -1.0 };
        self.dart_side = s;
        self.expr_goal = Expr::of(mood, s, &mut self.rng);
    }

    fn local(&self, i: usize) -> Mat4 {
        let n = &self.nodes[i];
        Mat4::from_scale_rotation_translation(n.s, n.r, n.t)
    }

    fn update_world(&mut self) {
        for k in 0..self.order.len() {
            let i = self.order[k];
            let l = self.local(i);
            self.nodes[i].world = match self.nodes[i].parent {
                Some(p) => self.nodes[p].world * l,
                None => l,
            };
        }
    }

    /// Flames, steam, sparks, beads and the foam map — all laid out once from the loaded scene.
    fn build_effects(&mut self, asset: &assets::Asset, get: impl Fn(&str) -> Result<usize, JsValue>) -> Result<(), JsValue> {
        let pan_inv = self.nodes[self.i_pan].world.inverse();
        let mut rng = Rng(0x2545F491);

        // steam columns rising off the food
        for (i, (x, z, w, h)) in [(-0.34, -0.40, 1.1, 1.7), (0.42, -0.30, 1.0, 1.5)]
            .into_iter()
            .enumerate()
        {
            // start a little above the food so the puffs frame it rather than cover it
            self.plumes.push(Plume { pos: Vec3::new(x, 1.02, z), w, h, seed: i as f32 * 1.7 + 0.3 });
        }

        // bacon strips as boxes in the oil disc's space (for foam hugging the bacon), bead spots on top of them
        let oil_inv = self.nodes[get("PanOil")?].world.inverse();
        let mut beads_a = Vec::new();
        let mut beads_b = Vec::new();
        for (k, phase) in [0.4, 1.9, 3.3].into_iter().enumerate() {
            let bi = self.food[k].node;
            self.bacon_phase.insert(bi, phase);
            let to_oil = oil_inv * self.nodes[bi].world;
            let c = to_oil.transform_point3(Vec3::ZERO);
            let d = to_oil.transform_vector3(Vec3::X);
            let mi = self.nodes[bi].mesh.unwrap_or(0);
            let prim = &asset.meshes[mi][0];
            let hl = prim.pos.iter().fold(0f32, |a, v| a.max(v[0].abs())) * d.length();
            let hw = prim.pos.iter().fold(0f32, |a, v| a.max(v[2].abs())) * to_oil.transform_vector3(Vec3::Z).length();
            let dir = Vec2::new(d.x, d.z).normalize();
            self.strips[k] = Vec4::new(c.x, c.z, dir.x, dir.y);
            self.strip_hl[k] = hl;
            self.strip_hw[k] = hw;
            let to_pan = pan_inv * self.nodes[bi].world;
            let tops: Vec<usize> = (0..prim.pos.len()).filter(|&j| prim.nrm[j][1] > 0.6).collect();
            for _ in 0..16 {
                if tops.is_empty() {
                    break;
                }
                let j = tops[(rng.next() * tops.len() as f32) as usize % tops.len()];
                let pp = to_pan.transform_point3(Vec3::from(prim.pos[j])) + Vec3::Y * 0.01;
                beads_a.extend_from_slice(&[pp.x, pp.y, pp.z, rng.next()]);
                beads_b.extend_from_slice(&[rng.range(0.5, 1.3), rng.range(0.022, 0.04), k as f32, 0.0]);
            }
        }
        self.beads = Some(points_mesh(&self.gl, &beads_a, &beads_b));
        for k in 0..3 {
            let (e, y) = (self.food[3 + k].node, self.yolk_nodes[k]);
            let reach = |i: usize| self.nodes[i].mesh.map_or(0.3, |m| self.meshes[m][0].half.x.min(self.meshes[m][0].half.z));
            let c = oil_inv.transform_point3(self.nodes[e].world.w_axis.truncate());
            self.eggs[k] = Vec4::new(c.x, c.z, reach(e) * 0.97, 0.0);
            self.yolks[k] = Vec3::new(self.nodes[y].bt.x, self.nodes[y].bt.z, reach(y));
        }
        for k in 0..2 {
            let i = get(&format!("Log{}", k + 1))?;
            let half = self.nodes[i].mesh.map_or(Vec3::ONE, |m| self.meshes[m][0].half);
            let (a, b) = (self.nodes[i].world.transform_point3(-Vec3::X * half.x), self.nodes[i].world.transform_point3(Vec3::X * half.x));
            self.logs[k] = Vec4::new(a.x, a.z, b.x, b.z);
            self.log_r[k] = 0.36;
        }

        // chips settle on the logs, or on the earth past them
        self.fx.floor = [1.6, 0.95, -0.34, -0.66];

        // oil sparks hopping out of the pan (pan-local)
        let (mut a, mut b) = (Vec::new(), Vec::new());
        for _ in 0..40 {
            let ang = rng.range(0.0, TAU);
            let r = rng.range(0.1, 0.8);
            a.extend_from_slice(&[ang.cos() * r, rng.range(0.05, 0.1), ang.sin() * r, rng.next()]);
            b.extend_from_slice(&[rng.range(0.9, 2.6), rng.range(0.12, 0.4), rng.range(-0.3, 0.3), rng.range(-0.3, 0.3)]);
        }
        self.sparks = Some(points_mesh(&self.gl, &a, &b));

        // embers drifting off the flames (world)
        let (mut a, mut b) = (Vec::new(), Vec::new());
        for _ in 0..40 {
            let ang = rng.range(0.0, TAU);
            let r = rng.range(1.0, 1.3);
            a.extend_from_slice(&[ang.cos() * r, rng.range(0.4, 0.9), ang.sin() * r * 0.9, rng.next()]);
            b.extend_from_slice(&[rng.range(0.3, 0.6), rng.range(1.2, 2.4), rng.range(0.0, TAU), 0.0]);
        }
        self.embers = Some(points_mesh(&self.gl, &a, &b));

        // poke burst (world, from the spirit's face)
        let (mut a, mut b) = (Vec::new(), Vec::new());
        for _ in 0..54 {
            let ang = rng.range(0.0, TAU);
            a.extend_from_slice(&[ang.cos() * 0.9, 0.45 + rng.range(-0.1, 0.25), 0.35 + ang.sin() * 0.7, 0.0]);
            b.extend_from_slice(&[rng.next(), rng.range(0.5, 2.8), rng.range(0.0, TAU), 0.0]);
        }
        self.burst = Some(points_mesh(&self.gl, &a, &b));
        Ok(())
    }

    fn angles(&self) -> Vec2 {
        let offset = match &self.visit {
            Some(Guest::Firewood(v)) => v.camera(),
            Some(Guest::Owl(v)) => v.camera(),
            _ => Vec2::ZERO,
        };
        let pitch = match &self.visit {
            Some(Guest::Toast(v)) => v.pitch(),
            Some(Guest::Pets(v)) => v.pitch(),
            _ => 0.,
        };
        Vec2::new(self.theta + offset.x, (self.phi + offset.y + pitch).clamp(PHI.0, PHI.1))
    }

    fn visit_framing(&self) -> (Vec3, f32) {
        let aspect = self.size.w as f32 / self.size.h as f32;
        let view = self.angles();
        let Some(v) = &self.visit else {
            return tarp::Pull::framing(&self.weather, aspect, self.target, self.radius, view);
        };
        let k = v.wide();
        if let Guest::Owl(owl) = v {
            return owl.framing(aspect, self.target, self.radius, view);
        }
        if let Guest::Pets(nap) = v {
            return nap.framing(Vec2::new(self.css_w, self.css_h), self.target, self.radius, view);
        }
        if let Guest::Toast(toast) = v {
            return toast.framing(aspect, self.target, self.radius, view);
        }
        if let Guest::Firewood(gift) = v {
            return gift.framing(aspect, self.target, self.radius, view);
        }
        if let Guest::Firefly(reply) = v {
            // A small push in for the two lights. Don't pull someone out of a close-up.
            let room = aspect.min(1.0);
            let closer = (self.radius - 7.2).clamp(0.0, 3.1) * room;
            return (self.target + reply.focus() * k, self.radius - closer * k);
        }
        let tall = 1.0 - smooth(0.75, 1.25, aspect);
        let right = Vec3::new(self.theta.cos(), 0.0, -self.theta.sin());
        // toward the stone, whichever side of him that is from here
        let side = right.dot(Vec3::X * v.side());
        let target = self.target + right * side * k * (0.34 + 0.52 * tall) + Vec3::Y * 0.10 * k;
        let radius = self.radius * (1.0 + k * (0.17 + 0.27 * tall));
        if let Guest::Hiker(walk) = v {
            return walk.framing(aspect, target, radius, view);
        }
        if let Guest::Thief(raid) = v {
            return raid.framing(aspect, target, radius, view);
        }
        (target, radius)
    }

    fn framing(&self) -> (Vec3, f32) {
        let (target, radius) = self.visit_framing();
        if !self.tossing {
            return (target, radius);
        }
        // Catch arcs are lower. Only frame the rashers launched back into the pan.
        let peak = self.food.iter()
            .filter(|f| !f.is_egg && !f.drop && f.state == FState::Pan && f.land_t <= self.saute_t)
            .map(|f| f.height)
            .fold(0.0, f32::max);
        toss_framing(target, radius, self.fov, (self.clock - self.saute_t) / self.toss_dur, self.toss_lift + peak)
    }

    /// Coast the camera to rest.
    fn orbit(&mut self, dt: f32) {
        let damp = 1.0 - (1.0f32 - 0.12).powf(dt * 60.0);
        if self.d_theta.abs() + self.d_phi.abs() < 1e-4 {
            (self.d_theta, self.d_phi) = (0.0, 0.0); // settled
        }
        self.theta += self.d_theta * damp;
        self.phi = (self.phi + self.d_phi * damp).clamp(PHI.0, PHI.1);
        self.d_theta *= 1.0 - damp;
        self.d_phi *= 1.0 - damp;
    }

    fn update(&mut self, dt: f32) {
        self.daylight.step(dt);
        let previous_toss_time = self.clock - self.saute_t;
        self.clock += dt;
        self.time += if self.reduced { dt * 0.35 } else { dt };
        let (t, tt) = (self.clock, self.time);

        self.step_visit(dt);
        let free = self.visit.is_none() && !self.snack_on && !self.refill_on && self.after_flip.is_none()
            && t - self.saute_t > self.toss_dur + 2. && self.pointers.is_empty();
        let camper_free = !self.camper.is_empty() && self.visit.is_none();
        self.pending_sounds |= self.weather.step(dt, self.theta, free, camper_free);
        self.pending_sounds |= self.rain.step(dt, &mut self.weather, &self.nodes, free);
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
        let theta = self.angles().x;

        // he follows you round the fire, a beat late, and turns toward whatever is going on
        let reply = self.visit.as_ref().and_then(Guest::firefly);
        let toast = self.visit.as_ref().and_then(Guest::toast);
        let owl = self.visit.as_ref().and_then(Guest::owl);
        let aside = self.visit.as_ref().map_or(0.0, |v| {
            let side = reply.map_or(theta.cos(), |r| r.focus().normalize().dot(self.face.r));
            let side = v.owl().map_or(side, |v| v.right().dot(self.face.r));
            let side = v.pets().map_or(side, |v| v.right().dot(self.face.r));
            0.30 * v.turn() * toast.map_or(side, |v| v.right().dot(self.face.r))
        });
        let away = theta + aside - self.head;
        self.head += away * (1.0 - (-3.2 * dt).exp());
        self.head = self.head.clamp(theta - 0.55, theta + 0.55);

        // The tap starts the flare and the toss together.
        let tf = t - self.saute_t;
        self.flare = if (0.0..1.6).contains(&tf) { (tf / 1.6 * PI).sin() * (1.0 - tf / 1.6 * 0.4) } else { 0.0 };

        // snack choreography that drives the body: CHOMP, big chews, a gulp
        let ct = t - self.chomp_t;
        let snack_active = self.snack_on && self.chomp_t > self.saute_t;
        let jaw = if snack_active && ct > 0.14 && ct < CHEW_T - 0.5 { ((ct - 0.14) * TAU * 1.9).sin().max(0.0).powf(0.7) } else { 0.0 };
        let chomp_imp = if snack_active && ct < 0.25 { 1.0 - ct / 0.25 } else { 0.0 };
        let gulp = if snack_active && ct > CHEW_T - 0.5 && ct < CHEW_T { ((ct - (CHEW_T - 0.5)) / 0.5 * PI).sin() } else { 0.0 };
        let blast = self.visit.as_ref().and_then(|v| v.thief()).map_or(0.0, |v| v.blast());
        self.flare = self.flare.max(blast).max(0.22 * jaw).max(0.7 * chomp_imp).max(gulp).max(0.75 * self.expr.heat);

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
                1.0 - 0.012 * br + 0.02 * self.flare + 0.030 * wob + 0.05 * jaw + 0.07 * chomp_imp - 0.03 * gulp - 0.55 * y,
                1.0 + 0.030 * br + 0.04 * self.flare - 0.030 * wob - 0.07 * jaw - 0.11 * chomp_imp + 0.08 * gulp + y,
                1.0 - 0.010 * br - 0.30 * y,
            );
        if let Some(v) = gift {
            self.nodes[bb].s *= v.scale();
        }
        self.burn = (self.burn + dt / 70.0).min(1.0);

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
        if let Some(v) = owl {
            self.lid *= 1. - v.rest();
            self.mumble = 0.;
        }
        self.mumble_phase += dt * (1.2 + 9.0 * self.mumble + 4.0 * self.expr.wave);

        self.place_face();
        // ---- faces: snack sequence first, then the random idle moods
        let mouth = self.mouth_world();
        if self.snack_on {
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
            goal.heat *= 0.45 + 0.55 * blast;               // a stone is heavy, but it isn't a flip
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
            let roll = (ct * TAU * 0.95).sin();
            self.expr.gape = 0.03 + 0.55 * jaw;
            self.expr.wide = 0.62 + 0.24 * jaw;
            self.expr.skew = 0.8 * roll;
            self.expr.puff = Vec2::new(0.55 - 0.45 * roll, 0.55 + 0.45 * roll) * (1.0 - 0.35 * jaw);
        }
        self.dizzy_amt += (self.expr.spiral - self.dizzy_amt) * k;
        self.spin += dt * 7.0 * (0.3 + self.dizzy_amt);
        // the features slide a little the way he looks, as if the head turned
        self.face_off = Vec2::new(0.025 * (t * 2.3 + 1.2).sin(), 0.012 * (t * 4.6).sin()) * self.dizzy_amt + self.expr.gaze * Vec2::new(0.75, 0.55) + Vec2::new(0.0, -0.016 * jaw);
        if jaw >= 0.85 && self.last_jaw < 0.85 {
            self.fx.crumbs(mouth + self.face.f * 0.06, self.face.f, 6);
        }
        self.last_jaw = jaw;
        if gulp > 0.0 && !self.gulp_fired {
            self.gulp_fired = true;
            self.pending_sounds |= sound::GULP;
            let top = self.nodes[self.i_body].world.transform_point3(Vec3::ZERO) + self.face.f * 0.7 + Vec3::Y * 0.30;
            self.fx.sparks(top, 18, 1.6);
        }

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

        // ---- sauté toss (every flip rolls its own strength, timing and item flights)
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
        }
        let pan_w = Mat4::from_scale_rotation_translation(self.nodes[pan].s, self.nodes[pan].r, self.nodes[pan].t);
        let pan_inv = pan_w.inverse();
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
        let pan_r = self.nodes[pan].r;
        let body_c = self.nodes[self.i_body].world.transform_point3(Vec3::ZERO);
        let squash = self.nodes[self.i_body].s / self.nodes[self.i_body].bs;
        self.step_arms(t, mouth, body_c, squash);
        self.fx.update(dt);
        self.dust.update(dt);
        let strength = if matches!(self.visit, Some(Guest::Firefly(_))) { 0.23 } else { 0.85 };
        self.hand_light = if let Some(v) = self.visit.as_ref().and_then(Guest::firewood) {
            self.arms[0].hand.lerp(self.arms[1].hand, 0.5).extend(v.warmth() * 0.53)
        } else {
            self.mender.map_or(Vec4::ZERO, |a| self.arms[a].hand.extend(strength * self.arms[a].ext * self.flicker.clamp(0.8, 1.3)))
        };

        // ---- every piece of food: in the pan, flying to a hand, held, eaten, or falling from the sky
        self.shells.clear();
        for k in 0..self.food.len() {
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
                    if let Some(s) = self.visit.as_ref().and_then(|v| v.thief()).and_then(|v| v.rasher()) {
                        world = Some((s.at, s.rot, bs * s.size));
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
                let (ls, lr, lt) = (pan_inv * Mat4::from_scale_rotation_translation(sc, r, p)).to_scale_rotation_translation();
                let n = &mut self.nodes[ni];
                n.t = lt;
                n.r = lr;
                n.s = ls;
            }
        }

        // ---- he ate everything: after a beat, breakfast rains down from above
        // or there's a thief waiting for bacon, and none left to steal
        let no_bacon = self.sent_for == Some(1) && self.visit.is_none() && self.food.iter().all(|f| f.is_egg || f.state == FState::Eaten);
        if !self.refill_on
            && !self.snack_on
            && (no_bacon || self.food.iter().all(|f| f.state == FState::Eaten))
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

    fn start_hike(&mut self, dir: f32) -> bool {
        if self.visitors.is_none() || self.camper.is_empty() || self.visit.is_some() {
            return false;
        }
        let i = self.loose[if dir > 0.0 { 1 } else { 0 }];
        let n = &self.nodes[i];
        let stone = hiker::Stone { node: i, home: n.bt, rot: n.br, shape: self.shapes[&i].clone() };
        self.begin(Guest::Hiker(Visit::new(stone, dir, self.visits[0])));
        self.flop = [(Vec3::ZERO, Vec3::ZERO, Vec3::ZERO); 2];
        true
    }

    /// The raccoon comes for the nearest rasher. With none in the pan it stays at home.
    fn start_raid(&mut self) -> bool {
        let Some(f) = self.food.iter().find(|f| !f.is_egg && f.state == FState::Pan) else { return false };
        if self.visitors.is_none() || self.visit.is_some() {
            return false;
        }
        let (pan, n) = (&self.nodes[self.i_pan], &self.nodes[f.node]);
        let rest = Mat4::from_scale_rotation_translation(pan.bs, pan.br, pan.bt) * Mat4::from_scale_rotation_translation(n.bs, n.br, n.bt);
        let half = n.mesh.map_or(0.5, |m| self.meshes[m][0].half.x);
        self.begin(Guest::Thief(Raid::new(f.node, &rest, half, self.visits[1])));
        true
    }

    fn begin(&mut self, who: Guest) {
        let kind = who.kind();
        self.visits[kind] += 1;
        self.last_two = [self.last_two[1], Some(kind)];
        self.visit = Some(who);
    }

    /// Whoever has been sent for, or else anybody, some time, though never the same one three times running.
    fn next_guest(&mut self) {
        let t = self.clock;
        let free = !self.snack_on && !self.refill_on && t - self.saute_t > self.toss_dur + 0.4;
        if self.visitors.is_none() || !free || (self.weather.setup() && self.weather.sleeve) {
            return;
        }
        let quiet = t - self.saute_t > self.toss_dur + 3.0 && self.pointers.is_empty() && !self.reduced;
        let kind = match self.sent_for {
            Some(k) => k,
            None if t > self.next_visit && quiet && !self.weather.opening() => {
                // Give automatic gifts time to burn. An explicit request can always feed the fire early.
                let ready = !self.camper.is_empty() && self.beds.iter().all(|b| b.split.is_none_or(|s| s.age >= firewood::LIFE));
                guest::choose(self.rng.next(), self.last_two, ready, !self.camper.is_empty() && self.toast.is_some(),
                    self.pets.is_some(), self.owl.is_some())
            }
            None => return,
        };
        let came = match kind {
            0 => {
                let dir = if self.rng.next() < 0.5 { 1.0 } else { -1.0 };
                self.start_hike(dir)
            }
            1 => self.start_raid(),
            2 => {
                self.begin(Guest::Firefly(firefly::Reply::new(&self.perches, self.theta, self.visits[2], self.reduced)));
                true
            }
            owl::KIND if self.owl.is_some() => {
                self.begin(Guest::Owl(owl::Shelter::new(
                    &self.perches, self.theta, self.phi, self.reduced, self.weather.raining(),
                )));
                true
            }
            pets::KIND => {
                let Some(pets) = &mut self.pets else { return };
                let guests = pets.choose(&mut self.rng);
                self.begin(Guest::Pets(pets::Nap::new(self.theta, self.phi, self.radius, self.reduced, guests)));
                true
            }
            toast::KIND if self.toast.is_some() && !self.camper.is_empty() => {
                let seed = self.rng.range(-1., 1.);
                let pause = self.rng.range(-0.29, 0.29);
                let aspect = self.size.w as f32 / self.size.h as f32;
                self.begin(Guest::Toast(toast::Toast::new(self.theta, self.phi, self.radius, aspect, seed, pause, self.reduced)));
                true
            }
            firewood::KIND if !self.camper.is_empty() => {
                let seed = self.rng.range(-1., 1.);
                let pause = self.rng.range(-0.21, 0.21);
                let aspect = self.size.w as f32 / self.size.h as f32;
                self.begin(Guest::Firewood(firewood::Gift::new(self.theta, self.phi, self.radius, aspect, seed, pause, self.reduced)));
                true
            }
            _ => return,
        };
        if came {
            self.sent_for = None;
        } else if self.sent_for.is_none() {
            self.next_visit = t + 6.0;                    // nothing to steal just now
        }
    }

    /// Run whatever is going on round the fire, or see whether it's time something did.
    fn step_visit(&mut self, dt: f32) {
        let t = self.clock;
        self.prints.retain(|(_, born)| t - born < PRINT_LIFE);
        let Some(mut v) = self.visit.take() else {
            self.next_guest();
            return;
        };
        for cue in v.step(dt) {
            match cue {
                Cue::Foley(bit) => self.pending_sounds |= bit,
                Cue::Crumbs(at) => self.fx.crust(at),
                Cue::Dust { at, along } => {
                    if !self.reduced {
                        self.dust.fling(at, along, 8, 0.68);
                    }
                }
                Cue::Cinders { at, landing } => {
                    if !self.reduced {
                        if landing {
                            self.dust.fling(at, Vec3::Y * 0.44, 5, 0.61);
                        } else {
                            self.fx.grit(at, Vec3::Y * 0.18, 5, 0.43);
                        }
                        self.fx.sparks(at + Vec3::Y * 0.092, if landing { 6 } else { 3 }, 1.16);
                    }
                }
                Cue::Breath => self.pending_sounds |= sound::BREATH,
                Cue::Whisper => self.pending_sounds |= sound::WHISPER,
                Cue::Step { at, along, weight, side } => {
                    let sole = |z: f32| at + along * (z * hiker::SCALE);
                    self.dust.stamp(sole(-0.6), sole(1.25), weight);
                    self.fx.grit(sole(0.4), along, (weight * 12.0) as usize, weight);
                    self.quake = (t, weight.min(1.3));
                    self.pop.1 -= 0.9 * weight;
                    if at.length() < 6.0 {
                        self.pending_sounds |= sound::STEP;
                        if self.prints.len() == PRINTS.len() {
                            self.prints.remove(0);
                        }
                        self.prints.push((Vec4::new(at.x, at.z, along.x.atan2(along.z), side), t));
                    }
                    if weight > 0.5 {
                        // sparks jump off the logs
                        for x in [-0.9, 0.2, 1.0] {
                            self.fx.sparks(Vec3::new(x, -0.25, 0.75), (3.0 * weight) as usize, 0.8);
                        }
                    }
                }
                Cue::Push { at, along } => {
                    self.dust.fling(at, -along * 0.8, 4, 0.8);
                    self.fx.grit(at, -along * 1.5, 5, 0.6);
                }
                Cue::Kick { at, along } => {
                    self.pending_sounds |= sound::KICK;
                    self.dust.fling(at, along * 1.3, 13, 1.25);
                    self.fx.grit(at + Vec3::Y * 0.1, along * 2.4, 26, 1.2);
                    self.quake = (t, 0.6);
                }
                Cue::Knock { at, weight } => {
                    self.pending_sounds |= sound::KNOCK;
                    self.dust.stamp(at - Vec3::X * 0.12, at + Vec3::X * 0.12, 0.42 * weight);
                    self.fx.grit(at, Vec3::ZERO, (9.0 * weight) as usize, 0.7);
                    self.quake = (t, 0.35 * weight);
                }
                Cue::Patter { at, along, weight } => {
                    self.pending_sounds |= sound::PATTER;
                    self.dust.fling(at, -along * 0.7, (6.0 * weight).ceil() as usize, 0.75 * weight);
                    self.fx.grit(at, -along * 1.2, (8.0 * weight) as usize, 0.6 * weight);
                }
                Cue::Splash { at, n } => self.fx.splash(at, n),
                Cue::Jolt { weight } => {
                    self.pending_sounds |= sound::TUG;
                    self.quake = (t, weight);
                }
                Cue::Scorch { from, to, ignited } => {
                    if ignited {
                        self.pending_sounds |= sound::WHOOSH;
                    }
                    self.fx.sparks(from.lerp(to, self.rng.next()), 2, 0.9);
                    self.fx.sparks(to, 3, 1.2);
                }
            }
        }
        match &v {
            Guest::Hiker(v) => self.follow_hiker(v, dt),
            Guest::Firefly(_) | Guest::Firewood(_) | Guest::Toast(_) | Guest::Pets(_) | Guest::Owl(_) => {}
            Guest::Thief(v) => {
                // the rasher is theirs from when a hand closes on it until it's back in the pan
                let held = v.rasher().is_some();
                if let Some(f) = self.food.iter_mut().find(|f| f.node == v.node) {
                    if held && f.state == FState::Pan {
                        f.state = FState::Taken;
                        self.pending_sounds |= sound::TUG;
                    } else if !held && f.state == FState::Taken {
                        f.state = FState::Pan;
                        f.land_t = t;
                        self.pending_sounds |= sound::BACON;
                    }
                }
            }
        }
        // the arm on that side, as he stands when he starts to reach
        if v.hand(Vec3::ZERO).is_none() {
            self.mender = None;
        } else if self.mender.is_none() {
            let to = v.prize() - self.nodes[self.i_body].world.w_axis.truncate();
            self.mender = Some(if to.dot(self.face.r) < 0.0 { 0 } else { 1 });
        }
        if v.over() {
            if let Guest::Hiker(v) = &v {
                let n = &mut self.nodes[v.stone.node];
                (n.t, n.r) = (n.bt, n.br);
            }
            self.next_visit = t + self.rng.range(18.0, 60.0);
            self.next_expr = t + if matches!(v, Guest::Firewood(_) | Guest::Toast(_)) { 2.35 } else { 0.4 };
            self.mender = None;
        } else {
            self.visit = Some(v);
        }
    }

    fn follow_hiker(&mut self, v: &Visit, dt: f32) {
        // the bows swing after the boots
        for (k, lace) in self.flop.iter_mut().enumerate() {
            let f = v.foot(k);
            let at = f.boot.transform_point3(Vec3::new(0.0, 1.2, 0.3));
            let (x, vel, was) = *lace;
            let push = if was == Vec3::ZERO { Vec3::ZERO } else { (f.boot.inverse().transform_vector3((at - was) / dt.max(1e-3))).clamp_length_max(9.0) };
            let vel = (vel + (-x * 190.0 - push * 9.0 + Vec3::Y * 2.0) * dt) * (-6.0 * dt).exp();
            *lace = ((x + vel * dt).clamp_length_max(0.17), vel, at);
        }
        let (p, r) = v.stone();
        let n = &mut self.nodes[v.stone.node];
        (n.t, n.r) = (p, r);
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

    fn lights(&self, u: &gfx::U, cam: Vec3, vp: &Mat4, walk: Option<&Mat4>, sky: &light::Sky) {
        u.m4("uViewProj", vp)
            .f("uDay", sky.day)
            .v3("uHorizon", sky.horizon)
            .v2("uWeather", Vec2::new(sky.wet, sky.mist))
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
            .v3("uCam", cam);
        if let Some(matrix) = walk {
            u.m4("uShadowM2", matrix);
        }
    }

    /// Every piece of whoever is here, with its place and its bend.
    fn cast(&self, walker: Option<&hiker::Walker>, figure: Option<&thief::Figure>) -> Vec<(&Piece, Pose)> {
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
        } else if let Some(f) = figure {
            let r = &who.raccoon;
            let fur = Vec4::new(6.0, 0.030 * f.puff, 0.0, 0.0);
            let of = |p: &Piece| if p.part < 1.5 { fur } else { Vec4::ZERO };
            out.extend(r.body.iter().map(|p| (p, rigid(if p.part == 3. { f.feet } else { f.body }, of(p)))));
            out.extend(r.head.iter().map(|p| (p, rigid(f.head, of(p)))));
            for k in 0..2 {
                out.extend(r.ears[k].iter().map(|p| (p, rigid(f.ears[k], Vec4::ZERO))));
                out.extend(r.hands[k].iter().map(|p| (p, rigid(f.hands[k].0, Vec4::new(5.0, f.hands[k].1, 0.0, 0.0)))));
                out.extend(r.arm.iter().map(|p| (p, Pose { limb: f.arms[k], ..rigid(Mat4::IDENTITY, Vec4::new(4.0, thief::SIZE * (1.0 + 0.25 * f.puff), 0.0, 0.0)) })));
            }
            out.extend(r.tail.iter().map(|p| (p, Pose { limb: f.tail, ..rigid(Mat4::IDENTITY, Vec4::new(4.0, thief::SIZE * (1.0 + 0.75 * f.puff), 0.0, 0.0)) })));
        } else if let (Some(v), Some(owl)) = (self.visit.as_ref().and_then(Guest::owl), &self.owl) {
            owl.cast(v, &mut out);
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
                let hold = self.visit.as_ref().and_then(|v| v.thief()).filter(|v| v.node == ni).and_then(|v| v.rasher());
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

    fn render(&mut self) {
        if self.gl.is_context_lost() { return; }
        let Some(rt) = &self.rt else { return };
        let gl = &self.gl;
        let (view, proj, cam, target) = self.camera();
        let vp = proj * view;
        let right = Vec3::new(view.x_axis.x, view.y_axis.x, view.z_axis.x);
        let (w, h) = (self.size.w, self.size.h);
        let res = Vec2::new(w as f32, h as f32);
        let dpr = w as f32 / self.css_w;
        let tt = self.time;

        // Use the same six contacts for the sizzle, oil, bacon beads and hot-fat sparks.
        let [b0, b1, b2, e0, e1, e2] = self.food.each_ref().map(|f| {
            let n = &self.nodes[f.node];
            f.contact(self.clock, n.t.y - n.bt.y)
        });
        let bacon = Vec3::new(b0, b1, b2);
        let eggs = Vec3::new(e0, e1, e2);
        let heat = (bacon + eggs).element_sum() / 6.0;
        self.sizzle = heat;

        // ---- the key light's shadow map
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
        });
        // Pose the visitor once. The shadows, paint and ink all use the same pose.
        let mut pitch = tarp::Pitch::new(&self.weather);
        let pulling = pitch.camper(&self.weather).filter(|_| self.visit.is_none());
        let walker = self.visit.as_ref().and_then(Guest::hiker).and_then(Visit::walker);
        let figure = self.visit.as_ref().and_then(Guest::thief).map(Raid::figure).filter(|f| f.dim < 1.);
        let square = figure.as_ref().map_or(Vec3::X, |f| f.square);
        let mut cast = self.cast(walker.as_ref(), figure.as_ref());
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
        let walk = if let Some(v) = shelter {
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
            figure.as_ref().map(|f| light::walk_matrix(f.body.w_axis.truncate() + Vec3::new(0.8, 1.0, 0.0)))
        };
        if let Some(matrix) = &walk {
            self.light.cast_walk(gl, matrix, |u| {
                u.v3("uLimbUp", square);
                for (p, pose) in &cast {
                    pose.send(u);
                    p.mesh.draw(gl, GL::TRIANGLES);
                }
            });
        }
        self.light.bind(gl);

        gl.bind_framebuffer(GL::FRAMEBUFFER, Some(&rt.msaa.fb));
        gl.viewport(0, 0, w, h);
        let sky = self.daylight.sky(&self.weather);
        let (day, bg) = (sky.day, sky.horizon);
        let cutaway = seated.map_or(0., |v| v.cutaway(cam));
        gl.depth_mask(true);
        gl.clear_bufferfv_with_f32_array(GL::COLOR, 0, &[bg.x, bg.y, bg.z, 1.0]);
        gl.clear_bufferfv_with_f32_array(GL::COLOR, 1, &[0.0, 0.0, 0.0, 0.0]);
        gl.clear(GL::DEPTH_BUFFER_BIT);
        gl.enable(GL::DEPTH_TEST);
        gl.depth_func(GL::LEQUAL);
        gl.disable(GL::BLEND);
        gl.enable(GL::CULL_FACE);
        gl.cull_face(GL::BACK);

        // WebGL retains uniforms per program. Set the shared values once per
        // frame, even when dozens of stones and coals share the same shader.
        let p = &self.p;
        for prog in [&p.iron, &p.oil, &p.bacon, &p.white, &p.yolk, &p.ground, &p.wood] {
            self.lights(&prog.bind(gl), cam, &vp, walk.as_ref(), &sky);
        }

        let reply = self.visit.as_ref().and_then(Guest::firefly);
        let green = reply.map_or(Vec4::ZERO, |v| v.lantern());
        let gold = reply.map_or(Vec4::ZERO, |v| v.ember());
        let (tail, puff) = reply.map_or((Vec4::ZERO, Vec4::ZERO), |v| v.breath(self.mouth_world()));
        let kindling = gift.map_or(Vec4::ZERO, |v| v.light());
        for prog in [&p.iron, &p.wood, &p.ground] {
            prog.bind(gl).v4("uKindling", kindling).v4("uGreen", green).v4("uGold", gold).v4("uBreath", puff);
        }

        // ---- opaque cels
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
                        u.v3("uOnS", bacon).v3("uOnE", eggs).f("uHeat", heat);
                        u.v4("uS0", self.strips[0]).v4("uS1", self.strips[1]).v4("uS2", self.strips[2]).v3("uHL", self.strip_hl).v3("uHW", self.strip_hw)
                            .v4("uE0", egg(0)).v4("uE1", egg(1)).v4("uE2", egg(2)).f("uBoost", self.boost);
                    }
                    Kind::Bacon(seed) => {
                        u.f("uSeed", seed).v2("uHalf", Vec2::new(prim.half.x, prim.half.z));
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
                        if let Some(v) = nap {
                            v.shadows(&u);
                        } else {
                            u.i("uPetCount", 0);
                        }
                        if let Some(w) = &walker {
                            let [a, b] = &w.feet;
                            u.f("uWalk", w.opacity);
                            u.v4("uSole0", a.sole).v4("uSole1", b.sole).v2("uLift", Vec2::new(a.lift, b.lift));
                        } else if let Some(v) = shelter {
                            let (a, b) = (v.feet(), v.right() * 0.33);
                            let shadow = Vec4::new(a.x - b.x, a.z - b.z, a.x + b.x, a.z + b.z);
                            u.v4("uSole0", shadow).v4("uSole1", shadow).v2("uLift", Vec2::ZERO).f("uWalk", 1. - v.dusk());
                        } else if camper {
                            u.v2("uLift", Vec2::splat(1.));
                        } else if let Some(f) = &figure {
                            let (at, side) = (f.feet.w_axis.truncate(), f.square * 0.42);
                            let (a, b) = (at - side, at + side);
                            let shadow = Vec4::new(a.x, a.z, b.x, b.z);
                            u.v4("uSole0", shadow).v4("uSole1", shadow).v2("uLift", Vec2::ZERO).f("uWalk", 1. - f.dim);
                        }
                    }
                    Kind::Shell => {}
                }
                prim.mesh.draw(gl, GL::TRIANGLES);
            }
        }

        // Draw the trees behind visitors before fading them into the clearing.
        if sky.mist > 0. || day > 0. {
            gl.disable(GL::CULL_FACE);
            gl.enable(GL::BLEND);
            gl.blend_func_separate(GL::SRC_ALPHA, GL::ONE_MINUS_SRC_ALPHA, GL::ZERO, GL::ONE);
            gl.depth_mask(false);
            self.grove.draw(gl, &vp, cam, &sky);
            gl.depth_mask(true);
            gl.enable(GL::CULL_FACE);
            gl.disable(GL::BLEND);
        }

        // ---- whoever is passing
        let opacity = walker.as_ref().map(|w| w.opacity)
            .or_else(|| pulling.as_ref().map(|p| p.opacity))
            .or_else(|| seated.map(|v| v.seated()))
            .or_else(|| toast.map(|v| v.opacity()))
            .unwrap_or(-1.);
        let fading = opacity > 0. && opacity < 1.;
        if !cast.is_empty() {
            if day > 0. || fading {
                gl.enable(GL::BLEND);
                gl.blend_func_separate(GL::SRC_ALPHA, GL::ONE_MINUS_SRC_ALPHA, GL::ZERO, GL::ONE);
            }
            let u = if let (Some(owl), Some(v)) = (&self.owl, shelter) {
                owl.paint(gl, v)
            } else if let (Some(pets), Some(_)) = (&self.pets, nap) {
                pets.paint(gl)
            } else if camper {
                let u = self.p.camper.bind(gl);
                u.f("uWarmth", gift.map_or(0., |v| v.warmth()))
                    .f("uOpacity", opacity).f("uCutaway", cutaway);
                u
            } else { self.p.fur.bind(gl) };
            self.lights(&u, cam, &vp, walk.as_ref(), &sky);
            u.v3("uSmear", Vec3::ZERO).v3("uLimbUp", square);
            if let Some(f) = &figure {
                u.v4("uEye", f.eyes).v4("uMien", f.mien).f("uDim", f.dim);
            }
            // Only blend the frontmost surface while a visitor fades.
            // Otherwise the jacket and scarf show through her face.
            if fading {
                gl.color_mask(false, false, false, false);
                for (p, pose) in &cast {
                    gl.front_face(pose.winding());
                    pose.send(&u);
                    p.mesh.draw(gl, GL::TRIANGLES);
                }
                gl.color_mask(true, true, true, true);
            }
            for (p, pose) in &cast[boots..] {
                if toast.is_some() && p.part >= toast::FIRST_PROP as f32 { continue; }
                if camper || nap.is_some() || shelter.is_some() { gl.front_face(pose.winding()); }
                pose.send(&u);
                let normal = Mat3::from_mat4(pose.model);
                let normal = if shelter.is_some() || (figure.is_some() && p.part == 1.) { normal.inverse().transpose() } else { normal };
                u.m3("uNrmMat", &normal).f("uPart", p.part);
                p.mesh.draw(gl, GL::TRIANGLES);
            }
            gl.front_face(GL::CCW);
        }

        if boots > 0 {
            let u = self.p.boot.bind(gl);
            self.lights(&u, cam, &vp, walk.as_ref(), &sky);
            u.v3("uSmear", Vec3::ZERO).f("uOpacity", opacity);
            for (p, pose) in &cast[..boots] {
                pose.send(&u);
                u.m3("uNrmMat", &Mat3::from_mat4(pose.model)).f("uPart", p.part);
                p.mesh.draw(gl, GL::TRIANGLES);
            }
        }

        if let (Some(v), Some((_, prog))) = (toast, &self.toast) {
            let u = prog.bind(gl);
            self.lights(&u, cam, &vp, walk.as_ref(), &sky);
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
        // ---- raw eggs falling in their shells (during a refill)
        if let (false, Some(mi)) = (self.shells.is_empty(), self.shell_mesh) {
            let u = self.p.shell.bind(gl);
            self.lights(&u, cam, &vp, walk.as_ref(), &sky);
            u.v3("uSmear", Vec3::ZERO).v4("uDeform", Vec4::ZERO).v2("uWob", Vec2::ZERO);
            for m in &self.shells {
                u.m4("uModel", m).m3("uNrmMat", &Mat3::from_mat4(*m).inverse().transpose());
                for prim in &self.meshes[mi] {
                    prim.mesh.draw(gl, GL::TRIANGLES);
                }
            }
            gl.cull_face(GL::FRONT);
            let h = self.p.hull.bind(gl);
            h.m4("uView", &view).m4("uProj", &proj).v2("uRes", res).f("uTime", tt).v4("uDeform", Vec4::ZERO).v2("uWob", Vec2::ZERO).f("uWidth", 1.8 * dpr).v3("uCol", srgb(0x4a2018)).f("uDusk", 0.).v3("uSmear", Vec3::ZERO).i("uPaint", 5);
            for m in &self.shells {
                h.m4("uModel", m).m3("uNrmMV", &Mat3::from_mat4(view * *m).inverse().transpose());
                for prim in &self.meshes[mi] {
                    prim.mesh.draw(gl, GL::TRIANGLES);
                }
            }
            gl.cull_face(GL::BACK);
        }

        // ---- ink: a darker mix of each thing's own colour, swelling and thinning like a pen
        gl.cull_face(GL::FRONT);
        let u = self.p.hull.bind(gl);
        u.m4("uView", &view).m4("uProj", &proj).v2("uRes", res).f("uTime", tt).f("uDusk", 0.).i("uPaint", 5);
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
                u.v4("uDeform", deform).v2("uWob", wob).f("uWidth", w * dpr).v3("uCol", srgb(col));
                prim.mesh.draw(gl, GL::TRIANGLES);
            }
        }
        u.v3("uSmear", Vec3::ZERO).v3("uLimbUp", square);
        let raid = figure.as_ref().map(|f| f.dim);
        if (day > 0. || fading) && !cast.is_empty() { gl.enable(GL::BLEND); }
        u.v3("uHorizon", bg).f("uDay", day);
        u.f("uCutaway", cutaway).f("uOpacity", opacity);
        for (i, (p, pose)) in cast.iter().enumerate() {
            // the pen each part is drawn with, and where it fades into the distance
            let (w, col) = if toast.is_some() && p.part >= toast::FIRST_PROP as f32 {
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
            } else if nap.is_some() {
                gl.front_face(pose.winding());
                pets::INK[p.part as usize % pets::INK.len()]
            } else if raid.is_some() {
                [(1.9, 0x1c1220), (2.1, 0x1c1220), (1.9, 0x1c1220), (1.7, 0x0c070e), (1.9, 0x1c1220), (1.9, 0x1c1220), (1.4, 0x0c070e), (1.3, 0x0c070e), (0.5, 0x6a5a60)][p.part as usize]
            } else {
                [(2.3, 0x1a0c10), (2.3, 0x0b070f), (1.1, 0x4a0f10), (1.0, 0x4a2a10), (1.7, 0x3a2430), (2.1, 0x141414)][p.part as usize]
            };
            let far = nap.map_or_else(|| shelter.map_or(raid.unwrap_or(0.), |v| v.dusk()), |_| pose.flop.x);
            pose.send(&u);
            u.m3("uNrmMV", &Mat3::from_mat4(view * pose.model).inverse().transpose());
            u.f("uWidth", w * dpr).v3("uCol", srgb(col)).f("uDusk", far);
            p.mesh.draw(gl, GL::TRIANGLES);
        }
        u.f("uCutaway", 0.).f("uOpacity", 0.);
        gl.front_face(GL::CCW);
        gl.cull_face(GL::BACK);
        gl.disable(GL::BLEND);

        if let Some(v) = reply {
            gl.disable(GL::CULL_FACE);
            let (model, wing) = v.insect(green.truncate());
            self.p.beetle.bind(gl).m4("uViewProj", &vp).m4("uModel", &model)
                .v3("uCam", cam).v3("uHorizon", bg).f("uWing", wing).f("uLight", green.w).f("uFade", v.fade());
            self.beetle.draw(gl, GL::TRIANGLES);

            gl.enable(GL::BLEND);
            gl.blend_func(GL::ONE, GL::ONE);
            gl.depth_mask(false);
            let glow = self.p.glow.bind(gl);
            glow.m4("uView", &view).m4("uProj", &proj);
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

        // The sheet, wet spots, beads and streaks use the scene's own depth
        // and antialiasing. Draw before the flame so his face stays legible.
        gl.disable(GL::CULL_FACE);
        gl.enable(GL::BLEND);
        gl.blend_func_separate(GL::SRC_ALPHA, GL::ONE_MINUS_SRC_ALPHA, GL::ZERO, GL::ONE);
        gl.depth_mask(false);
        pitch.cutaway(opacity);
        if let Some(v) = shelter { pitch.leak = v.leak(); }
        self.tarp.draw(gl, &vp, cam, &self.weather, &pitch, day);
        gl.depth_mask(false);
        self.spray.draw(gl, &self.rain, &sky, &vp, cam, right, shelter);
        gl.enable(GL::CULL_FACE);
        gl.disable(GL::BLEND);

        // ---- resolve, so the fire can see how far away everything is
        gl.bind_framebuffer(GL::READ_FRAMEBUFFER, Some(&rt.msaa.fb));
        let blit = |from: u32, to: &WebGlFramebuffer, mask: u32| {
            gl.read_buffer(from);
            gl.bind_framebuffer(GL::DRAW_FRAMEBUFFER, Some(to));
            gl.blit_framebuffer(0, 0, w, h, 0, 0, w, h, mask, GL::NEAREST);
        };
        blit(GL::COLOR_ATTACHMENT1, &rt.glow.fb, GL::COLOR_BUFFER_BIT);
        blit(GL::COLOR_ATTACHMENT0, &rt.scene.fb, GL::COLOR_BUFFER_BIT);
        blit(GL::COLOR_ATTACHMENT0, &rt.deep, GL::DEPTH_BUFFER_BIT);

        // ---- the fire: marched small, then laid over the scene with his face on it
        {
            let body = &self.nodes[self.i_body];
            let squash = body.s / body.bs;
            let fwd = (target - cam).normalize();
            gl.disable(GL::DEPTH_TEST);
            gl.depth_mask(false);
            gl.cull_face(GL::FRONT);
            gl.active_texture(GL::TEXTURE1);
            gl.bind_texture(GL::TEXTURE_2D, Some(&rt.depth));
            gl.bind_framebuffer(GL::FRAMEBUFFER, Some(&rt.flat));
            gl.enable(GL::BLEND);
            gl.disable(GL::CULL_FACE);
            self.p.dust.bind(gl).v3("uHorizon", bg).f("uDay", day);
            self.dust.draw(gl, &self.p.dust, &view, &proj, true, self.fire_level(), tt);
            gl.enable(GL::CULL_FACE);
            gl.active_texture(GL::TEXTURE3);
            gl.bind_texture(GL::TEXTURE_3D, Some(&self.noise));
            let shared = |p: &Prog| {
                p.bind(gl)
                    .m4("uViewProj", &vp)
                    .i("uDepth", 1)
                    .i("uNoise", 3)
                    .v3("uCam", cam)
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
            let seen = (cam, target);
            // a slow drift moves the picture by less than a pixel or two a frame, and may carry the mix along
            let moved = match self.seen {
                Some((c, t)) => c.distance(cam) + t.distance(seen.1),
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
            let far = self.mender.is_some() || puff.w > 0.0 || gift.is_some();
            let gentle = gift.map_or_else(|| toast.map_or(0., |v| v.gentle()), |v| v.gentle());
            u.v4("uKindling", kindling).v2("uWicks", Vec2::new(self.beds[0].wick, self.beds[1].wick))
                .f("uGentle", shelter.map_or(gentle, |v| v.warmth()));
            u.v4("uBreath", puff).v4("uTail", tail).f("uPinch", if reply.is_some() { 1.0 } else { 0.0 });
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
            self.dust.draw(gl, &self.p.dust, &view, &proj, false, self.fire_level(), tt);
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

        // ---- transparent pass
        gl.enable(GL::BLEND);
        gl.depth_mask(false);
        gl.disable(GL::CULL_FACE);

        // grease beads on the bacon (ride with the pan)
        gl.blend_func_separate(GL::SRC_ALPHA, GL::ONE_MINUS_SRC_ALPHA, GL::ZERO, GL::ONE);
        let scale = h as f32 / (2.0 * (self.fov * 0.5).tan());
        let pan_w = self.nodes[self.i_pan].world;
        let u = self.p.points.bind(gl);
        u.m4("uView", &view).m4("uProj", &proj).f("uTime", tt).f("uScale", scale).f("uHeat", heat).v3("uOnS", bacon).f("uBurst", self.burst_at);
        u.m4("uModel", &pan_w).f("uMode", 3.0);
        if let Some(m) = &self.beads { m.draw(gl, GL::POINTS); }

        // steam
        let u = self.p.steam.bind(gl);
        let cam_up = Vec3::new(view.x_axis.y, view.y_axis.y, view.z_axis.y);
        u.m4("uViewProj", &vp).v3("uRight", right).v3("uUp", (cam_up + Vec3::Y * 0.35).normalize()).f("uTime", tt);
        let wind = self.weather.wind;
        let breeze = Vec3::new(wind.x, 0., wind.y) * 0.36;
        u.v3("uBreeze", breeze - shelter.map_or(Vec3::ZERO, |v| v.right() * v.wind() * 0.72));
        let steam_op = 0.20 * (1.0 + 1.1 * self.boost);
        for pl in &self.plumes {
            u.v3("uCenter", pl.pos).v2("uSize", Vec2::new(pl.w, pl.h)).f("uSeed", pl.seed).f("uAspect", pl.w / pl.h).f("uOpacity", steam_op);
            self.quad.draw(gl, GL::TRIANGLES);
        }

        if let Some((centres, opacity)) = toast.and_then(toast::Toast::plumes) {
            for (i, at) in centres.into_iter().enumerate() {
                u.v3("uCenter", at).v2("uSize", Vec2::new(0.65, 0.97)).f("uSeed", 1.5 + 0.83*i as f32)
                    .f("uAspect", 0.67).f("uOpacity", opacity);
                self.quad.draw(gl, GL::TRIANGLES);
            }
        }

        // splashes, shell chips, crumbs and sparks
        self.fx.draw(gl, &self.p.fx, &view, &proj, scale);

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

        // ---- bloom + composite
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
        u.i("uScene", 0).i("uB1", 1).i("uB2", 2).f("uStrength", 0.50 - 0.18 * day + 0.14 * self.flare).f("uTime", tt).v2("uRes", res).f("uDpr", dpr);
        gl.draw_arrays(GL::TRIANGLES, 0, 3);
        for unit in [GL::TEXTURE2, GL::TEXTURE1, GL::TEXTURE0] {
            gl.active_texture(unit);
            gl.bind_texture(GL::TEXTURE_2D, None);
        }
    }
}
