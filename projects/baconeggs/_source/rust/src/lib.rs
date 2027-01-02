//! Bacon and Eggs: a fire spirit keeping a skillet sizzling over a log campfire.
//! Blender-built models painted by a hand-written WebGL2 pipeline.

mod animate;
mod assets;
mod beetle;
mod camper;
mod charcoal;
mod dust;
mod face;
mod firefly;
mod firewood;
mod fish;
mod ants;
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
mod render;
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
use guest::{Cue, Guest};
use hiker::Visit;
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
    feet: [Vec<Piece>; 2],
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

/// Where to point, as far off as `target` is now, and how far back to stand to get all of these in and in the middle.
fn frame_fit(angles: Vec2, aspect: f32, target: Vec3, points: impl IntoIterator<Item = Vec3>) -> (Vec3, f32) {
    let (s, c) = angles.x.sin_cos();
    let (tilt, height) = angles.y.sin_cos();
    let eye = Vec3::new(s * tilt, height, c * tilt);
    let right = Vec3::new(c, 0., -s);
    let up = eye.cross(right);
    let tan = (camera_fov(aspect) * 0.5).tan();
    let (side, above, below) = (aspect * 0.86 * tan, 0.86 * tan, 0.76 * tan);
    // the most that each edge of the frame asks for, with the camera pointed at the origin
    let [r, l, a, b] = points.into_iter().fold([f32::MIN; 4], |m, p| {
        let (e, x, y) = (p.dot(eye), p.dot(right), p.dot(up));
        [m[0].max(e + x / side), m[1].max(e - x / side), m[2].max(e + y / above), m[3].max(e - y / below)]
    });
    // pointing further over asks less of one edge and more of the one across from it, until they're even
    let (x, y) = ((r - l) * 0.5 * side, (a - b) / (1. / above + 1. / below));
    let back = ((r + l) * 0.5).max(a - y / above);
    let d = target.dot(eye);
    (right * x + up * y + eye * d, back - d)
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
    pub const SLAP: u32 = 1 << 31;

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

    fn res(&self) -> Vec2 {
        Vec2::new(self.w as f32, self.h as f32)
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
    shoal: fish::Shoal,
    /// What the raccoons bring, and what they and he remember of it.
    swag: thief::swag::Swag,
    memory: thief::Memory,
    colony: ants::Colony,
    ants: ants::Ink,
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

/// Half extents of the smooth form the face is painted on.
const BODY_RAD: Vec3 = Vec3::new(1.12, 0.64, 1.00);
/// Where the mouth sits on the face plane.
const LIPS: Vec2 = Vec2::new(0.0, -0.245);
/// Size of the face on the body.
const FACE_SIZE: f32 = 1.17;

#[wasm_bindgen]
impl App {
    #[wasm_bindgen(constructor)]
    pub fn new(canvas: HtmlCanvasElement, model: &[u8], reduced: bool) -> Result<App, JsValue> {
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
        let prog = |name: &'static str, vs: String, fs: String| gfx::program(&gl, name, &vs, &fs).map_err(err);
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
        let asset = assets::load(model).map_err(err)?;
        let mut meshes = Vec::new();
        for prims in &asset.meshes {
            let mut out = Vec::new();
            for pr in prims {
                let mesh = pr.upload(&gl);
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
            ants: ants::Ink::new(&gl).map_err(err)?,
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
            shoal: fish::Shoal::new(),
            swag: Default::default(),
            memory: Default::default(),
            colony: ants::Colony::new(),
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
    pub fn add_visitors(&mut self, model: &[u8]) -> Result<(), JsValue> {
        let asset = assets::load(model).map_err(err)?;
        let gl = &self.gl;
        let piece = |pr: &assets::Prim, mirror: bool| {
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
            if mirror {
                let mut pr = pr.clone();
                pr.mirror();
                return Piece { mesh: pr.upload(gl), part };
            }
            Piece { mesh: pr.upload(gl), part }
        };
        let of = |start: &str, mirror: bool| -> Vec<Piece> {
            asset.nodes.iter().filter(|n| n.name.starts_with(start) && n.name != "RacBodyFeet").filter_map(|n| n.mesh).flat_map(|m| asset.meshes[m].iter().map(|p| piece(p, mirror)).collect::<Vec<_>>()).collect()
        };
        // its hind feet are one mesh, and go one at a time
        let foot = |side: f32| -> Vec<Piece> {
            let both = asset.nodes.iter().filter(|n| n.name == "RacBodyFeet").filter_map(|n| n.mesh).flat_map(|m| &asset.meshes[m]);
            both.map(|pr| {
                let mut pr = pr.clone();
                pr.idx = pr.idx.as_chunks::<3>().0.iter().filter(|t| t.iter().map(|&i| pr.pos[i as usize][0]).sum::<f32>() * side > 0.0).flatten().copied().collect();
                piece(&pr, false)
            }).collect()
        };
        let raccoon = Raccoon {
            head: of("RacHead", false),
            ears: [of("RacEar", false), of("RacEar", true)],
            body: of("RacBody", false),
            feet: [foot(1.0), foot(-1.0)],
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

    pub fn add_camper(&mut self, model: &[u8]) -> Result<(), JsValue> {
        self.camper = camper::load(&self.gl, model, &firewood::PARTS).map_err(err)?;
        Ok(())
    }

    pub fn camper_unavailable(&mut self) {
        if matches!(self.sent_for, Some(0 | firewood::KIND | toast::KIND)) { self.sent_for = None; }
    }

    pub fn add_toast(&mut self, model: &[u8]) -> Result<(), JsValue> {
        let mut kit = camper::load(&self.gl, model, &toast::PARTS).map_err(err)?;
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

    pub fn add_pets(&mut self, model: &[u8]) -> Result<(), JsValue> {
        self.pets = Some(pets::Pets::load(&self.gl, model).map_err(err)?);
        Ok(())
    }

    pub fn pets_unavailable(&mut self) {
        if self.sent_for == Some(pets::KIND) { self.sent_for = None; }
    }

    pub fn add_owl(&mut self, model: &[u8]) -> Result<(), JsValue> {
        self.owl = Some(owl::Pepper::load(&self.gl, model).map_err(err)?);
        Ok(())
    }

    pub fn owl_unavailable(&mut self) {
        if self.sent_for == Some(owl::KIND) { self.sent_for = None; }
    }

    /// Send for a visitor (0 hiker, 1 raccoon, 2 firefly, 3 firewood, 4 toast, 5 pets, 6 owl, 7 fish). They come at once, or as soon as the fire is free.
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

    /// Testing aid: the raccoons with a particular plan (0 tug, 1 decoy, 2 fishing, 3 trade) and ending (0 they win, 1 they lose, 2 he relents).
    pub fn debug_raid(&mut self, plan: usize, fate: usize, luck: u32) -> f32 {
        self.start_raid();
        let Some(Guest::Thief(v)) = &mut self.visit else { return 0.0 };
        v.rigged(plan, fate, luck);
        if let Err(e) = self.swag.unpack(&self.gl, v.packed()) { web_sys::console::error_1(&e.into()); }
        v.length()
    }

    /// Testing aid: one particular fish, by its place in `SPECIES`, right now.
    pub fn debug_fish(&mut self, kind: usize) {
        self.start_fish(kind % fish::KINDS);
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
            || matches!(self.visit, Some(Guest::Fish(_)))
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
        if let Guest::Fish(catch) = v {
            return catch.framing(aspect, self.target, self.radius, view);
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

    /// The raccoons come for the nearest rasher. With none in the pan they stay at home.
    fn start_raid(&mut self) -> bool {
        let Some(f) = self.food.iter().find(|f| !f.is_egg && f.state == FState::Pan) else { return false };
        if self.visitors.is_none() || self.visit.is_some() {
            return false;
        }
        let (pan, n) = (&self.nodes[self.i_pan], &self.nodes[f.node]);
        let rest = Mat4::from_scale_rotation_translation(pan.bs, pan.br, pan.bt) * Mat4::from_scale_rotation_translation(n.bs, n.br, n.bt);
        let half = n.mesh.map_or(0.5, |m| self.meshes[m][0].half.x);
        let raid = Raid::new(f.node, &rest, half, &mut self.rng, &mut self.memory);
        self.welcome(raid)
    }

    fn welcome(&mut self, raid: Raid) -> bool {
        if let Err(e) = self.swag.unpack(&self.gl, raid.packed()) {
            web_sys::console::error_1(&e.into());
            return false;
        }
        self.begin(Guest::Thief(raid));
        true
    }

    /// A fish, a different kind each time, for whatever is in the pan.
    /// Whether the pan holds two eggs and two rashers, which is what it takes to make a proper mess.
    fn worth_spoiling(&self) -> bool {
        [true, false].into_iter().all(|egg| self.food.iter().filter(|f| f.is_egg == egg && f.state == FState::Pan).count() >= 2)
    }

    fn start_fish(&mut self, kind: usize) -> bool {
        if let Err(e) = self.shoal.land(&self.gl, kind) {
            web_sys::console::error_1(&e.into());
            return false;
        }
        let pan = &self.nodes[self.i_pan];
        let rest = Mat4::from_scale_rotation_translation(pan.bs, pan.br, pan.bt);
        let plates: Vec<fish::Plate> = self.food.iter().filter(|f| f.state == FState::Pan).map(|f| {
            let n = &self.nodes[f.node];
            (f.node, f.is_egg, rest.transform_point3(n.bt), pan.br * n.br)
        }).collect();
        let visit = fish::Flop::new(kind, self.theta, self.reduced, &mut self.rng, &plates);
        self.begin(Guest::Fish(visit));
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
            fish::KIND => {
                // wait until there is enough in the pan
                let enough = self.worth_spoiling();
                enough && {
                    let kind = self.shoal.draw(&mut self.rng);
                    self.start_fish(kind)
                }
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
        self.colony.step(dt);
        let Some(mut v) = self.visit.take() else {
            self.next_guest();
            return;
        };
        if let Guest::Fish(v) = &mut v {
            v.mouth = self.mouth_world();
        }
        if let Guest::Thief(v) = &mut v {
            v.listen(self.mouth_world());
        }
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
                Cue::Slap { at, along, weight, pan } => {
                    self.pending_sounds |= sound::SLAP | if pan { sound::CLUNK } else { sound::PATTER };
                    let lively = if self.reduced { 0.3 } else { 1.0 };
                    self.quake = (t, if pan { 1.1 } else { 0.5 } * weight * lively);
                    let n = |most: f32| (most * weight * lively) as usize;
                    self.fx.water(at + Vec3::Y * 0.1, along * 0.9 * weight, n(if pan { 12.0 } else { 20.0 }));
                    if !pan { self.colony.startle(at); }
                    if pan {
                        self.pop.1 -= 2.2 * weight * lively;
                        self.fx.splash(at, n(26.0));
                        self.fx.mess(at, n(14.0));
                        self.fx.sparks(Vec3::new(at.x, 0.75, at.z + 0.6), n(10.0), 1.3);
                    } else if !self.reduced {
                        let flat = along.cross(Vec3::Y) * 0.4;
                        self.dust.stamp(at - flat, at + flat, 0.55 * weight);
                        self.fx.grit(at, along, n(16.0), 0.8 * weight);
                    }
                }
                Cue::Mess { at, n } => self.fx.mess(at, if self.reduced { n / 3 } else { n }),
                Cue::Spray { at, to } => {
                    self.pending_sounds |= sound::SLAP | sound::BREATH;
                    self.fx.water(at, (to - at) * 1.9 + Vec3::Y * 1.6, if self.reduced { 14 } else { 90 });
                }
                Cue::Litter { node, lie } => {
                    if let Some(k) = self.food.iter().position(|f| f.node == node) {
                        let n = &self.nodes[node];
                        let world = Mat4::from_scale_rotation_translation(n.bs * lie.size, lie.rot, lie.at);
                        let half = n.mesh.map_or(Vec3::splat(0.3), |m| self.meshes[m][0].half);
                        self.colony.leave(k, self.food[k].is_egg, world, half, self.theta);
                    }
                }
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
            Guest::Fish(v) => {
                // everything is in the air from the moment it lands
                if v.landed() {
                    for f in self.food.iter_mut().filter(|f| f.state == FState::Pan) {
                        f.state = FState::Taken;
                    }
                }
            }
            Guest::Thief(v) => {
                // the rasher is theirs from when a hand closes on it until it's back in the pan
                let held = !v.home();
                if let Some(f) = self.food.iter_mut().find(|f| f.node == v.node) {
                    if held && f.state == FState::Pan {
                        f.state = FState::Taken;
                        self.pending_sounds |= sound::TUG;
                    } else if v.eaten() && f.state == FState::Taken {
                        f.state = FState::Eaten;
                        self.last_eat = t;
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
            if let Guest::Fish(_) = &v {
                // There's nothing left. Breakfast falls from above again before anybody else can come.
                for f in self.food.iter_mut() {
                    f.state = FState::Eaten;
                }
                self.last_eat = t - 2.0;
            }
            if let Guest::Thief(v) = &v {
                v.leave(&mut self.memory);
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








}
