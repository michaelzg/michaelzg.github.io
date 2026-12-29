//! One bounded pool of world-space drops. Each trajectory ends in an actual
//! point on the ground or one of the Blender stones. The same point anchors
//! the wet spot, the crown, the ripple and the sound cue.

use glam::{Mat4, Vec2, Vec3, Vec3Swizzles};
use web_sys::{WebGl2RenderingContext as GL, WebGlBuffer, WebGlVertexArrayObject};

use crate::{assets, gfx, guest::GROUND, shaders::HEAD, smooth, sound, tarp, weather::Weather, Node, Rng, TAU};

const MAX: usize = 2100;
const STRIDE: usize = 10;
const STREAK: f32 = 0.;
const RING: f32 = 1.;
const CROWN: f32 = 2.;
const SPOT: f32 = 3.;
const BEAD: f32 = 4.;
const PEARL: f32 = 5.;
const CAPACITY: usize = MAX * 3;

struct Stone {
    index: usize,
    center: Vec3,
    faces: Vec<[Vec3; 3]>,
}

impl Stone {
    fn hit(&self, p: Vec2, mut y: f32) -> f32 {
        for &[a, b, c] in &self.faces {
            let (ab, ac, ap) = (b.xz() - a.xz(), c.xz() - a.xz(), p - a.xz());
            let det = ab.perp_dot(ac);
            if det >= -0.000001 {
                continue;
            }
            let (u, v) = (ap.perp_dot(ac) / det, ab.perp_dot(ap) / det);
            if u >= 0. && v >= 0. && u + v <= 1. {
                y = y.max(a.y + (b.y - a.y) * u + (c.y - a.y) * v);
            }
        }
        y
    }
}

struct Drop {
    at: Vec3, // impact
    wind: Vec3,
    speed: f32,
    size: f32,
    until: f32, // negative after impact
    span: f32,
    heavy: bool,
    noticed: bool,
    seed: f32,
}

impl Drop {
    fn pos(&self, t: f32) -> Vec3 {
        self.at + Vec3::Y * (self.speed * t - self.gravity() * t * t) - self.wind * t
    }

    fn gravity(&self) -> f32 {
        if self.heavy {
            6.4
        } else {
            0.78
        }
    }
}

pub struct Rain {
    stones: Vec<Stone>,
    drops: Vec<Drop>,
    rng: Rng,
    budget: f32,
    drip: f32,
    count: usize,
    small: bool,
    reduced: bool,
    slow: f32,
}

impl Rain {
    pub fn new(reduced: bool) -> Self {
        Self {
            stones: vec![],
            drops: Vec::with_capacity(MAX),
            rng: Rng(93),
            budget: 0.,
            drip: 0.,
            count: 0,
            small: false,
            reduced,
            slow: 1.,
        }
    }

    pub fn seed(&mut self, n: u32) {
        self.rng = Rng((n ^ 0x3c75_18ae) | 1);
    }

    pub fn size(&mut self, mobile: bool) {
        self.small = mobile;
    }

    pub fn stone(&mut self, index: usize, node: &Node, mesh: &[assets::Prim]) {
        let mut faces = vec![];
        for p in mesh {
            for i in p.idx.as_chunks::<3>().0 {
                faces.push(i.map(|j| node.world.transform_point3(p.pos[j as usize].into())));
            }
        }
        self.stones.push(Stone { index, center: node.t, faces });
    }

    fn land(&self, p: Vec2, nodes: &[Node]) -> Vec3 {
        let mut y = GROUND;
        if p.length_squared() < 10. {
            for s in &self.stones {
                if p.distance_squared(s.center.xz()) < 0.36 && s.center.distance_squared(nodes[s.index].t) < 0.0001 {
                    y = s.hit(p, y);
                }
            }
        }
        Vec3::new(p.x, y, p.y)
    }

    fn drop(&mut self, w: &Weather, nodes: &[Node], heavy: bool) {
        if self.drops.len() >= MAX {
            return;
        }
        let seed = self.rng.next();
        let sky = self.rng.range(6.4, 8.4);
        let wind = Vec3::new(w.wind.x, 0., w.wind.y) * self.rng.range(0.66, 1.23);
        let mut from = Vec3::Y * sky;
        let p;
        if heavy && self.rng.next() < 0.72 {
            from = w.stage * tarp::Pitch::new(w).hem(self.rng.range(0.145, 0.855));
            p = from.xz();
        } else {
            self.count = self.count.wrapping_add(1);
            let angle = self.rng.range(0., TAU);
            let radius = if heavy {
                self.rng.range(3.7, 6.)
            } else if self.count.is_multiple_of(4) {
                self.rng.range(6., 14.)
            } else {
                self.rng.range(2., 7.7)
            };
            let pos = Vec3::new(angle.sin(), 0., angle.cos()) * radius;
            if self.count == 1 {
                // An early glint near the front of the ring, from any orbit.
                p = (w.stage * Vec3::new(-1.34, 0., 2.22)).xz();
            } else if !heavy && self.count.is_multiple_of(25) && !self.stones.is_empty() {
                let stone = &self.stones[((self.rng.next() * self.stones.len() as f32) as usize) % self.stones.len()];
                p = stone.center.xz();
            } else {
                p = pos.xz();
            }
            let local = w.stage.inverse() * Vec3::new(p.x, 0., p.y);
            // Reject paths that would enter the fly at any point on the way
            // down. Before it opens, drops still stay out of the hot updraft.
            let path = w.stage.inverse() * wind;
            if local.xz().abs().cmplt(tarp::HALF).all() || (local - path * 0.44).xz().abs().cmplt(tarp::HALF).all() {
                return;
            }
        }
        let at = self.land(p, nodes);
        let h = from.y - at.y;
        let g = if heavy { 6.4 } else { 0.78 };
        let start = if heavy { 0. } else { self.rng.range(6.7, 10.1) };
        let speed = (start * start + 4. * g * h).sqrt();
        let span = 2. * h / (start + speed);
        let size = if heavy {
            1.9
        } else if self.count == 1 {
            1.24
        } else {
            self.rng.range(0.46, 1.18)
        };
        self.drops.push(Drop {
            at,
            speed,
            size,
            wind: if heavy { Vec3::ZERO } else { wind },
            until: span + if heavy { 1.05 } else { 0. },
            span,
            heavy,
            noticed: false,
            seed,
        });
    }

    pub fn step(&mut self, dt: f32, w: &mut Weather, nodes: &[Node], free: bool) -> u32 {
        let mut sounds = 0;
        if self.drops.is_empty() && w.rain <= 0. && w.cover <= 0. {
            return sounds;
        }
        let dt = if self.reduced { dt * 0.43 } else { dt };
        // Slowly adjust the number of new drops. Never cull existing ones.
        let target = if dt > 0.031 { 0.58 } else { 1. };
        self.slow += (target - self.slow) * dt * 0.4;
        let density = if self.reduced {
            145.
        } else if self.small {
            480.
        } else {
            805.
        };
        let rate = 36. * w.rain + density * w.rain * w.rain * self.slow;
        self.budget += rate * dt;
        while self.budget >= 1. {
            self.budget -= 1.;
            self.drop(w, nodes, false);
        }
        if w.cover >= 0.98 {
            self.drip -= dt * (0.24 + w.rain * 0.76);
            if self.drip <= 0. {
                self.drip = self.rng.range(2.25, 6.6);
                self.drop(w, nodes, true);
            }
        }
        for d in &mut self.drops {
            let before = d.until;
            d.until -= dt;
            if d.heavy && before > 0. {
                if before >= d.span && d.until < d.span {
                    d.noticed = w.notice(free);
                }
                if d.noticed {
                    w.watch(d.pos(d.until.max(0.)), free);
                }
                if d.until <= 0. {
                    sounds |= sound::DROP;
                }
            }
        }
        self.drops.retain(|d| {
            let life = if d.at.xz().length_squared() > 53. {
                0.
            } else if d.heavy || w.wet < 0.38 {
                2.65
            } else if d.seed < 0.11 && d.at.y == GROUND {
                0.97
            } else {
                0.16
            };
            d.until > -life
        });
        sounds
    }
}

pub struct Spray {
    vao: WebGlVertexArrayObject,
    buf: WebGlBuffer,
    data: Vec<f32>,
    paint: gfx::Prog,
}

impl Spray {
    pub fn new(gl: &GL) -> Result<Self, String> {
        let vao = gl.create_vertex_array().ok_or("rain vao")?;
        gl.bind_vertex_array(Some(&vao));
        let buf = gl.create_buffer().ok_or("rain buffer")?;
        gl.bind_buffer(GL::ARRAY_BUFFER, Some(&buf));
        gl.buffer_data_with_i32(GL::ARRAY_BUFFER, (CAPACITY * STRIDE * 4) as i32, GL::DYNAMIC_DRAW);
        for (i, n, offset) in [(0, 4, 0), (1, 4, 16), (2, 2, 32)] {
            gl.enable_vertex_attrib_array(i);
            gl.vertex_attrib_pointer_with_i32(i, n, GL::FLOAT, false, (STRIDE * 4) as i32, offset);
            gl.vertex_attrib_divisor(i, 1);
        }
        gl.bind_vertex_array(None);
        let paint = gfx::program(gl, "rain", &(HEAD.to_owned() + VS), &(HEAD.to_owned() + FS))?;
        Ok(Self { vao, buf, paint, data: Vec::with_capacity(CAPACITY * STRIDE) })
    }

    pub fn draw(&mut self, gl: &GL, rain: &Rain, sky: &crate::light::Sky, vp: &Mat4, cam: Vec3, right: Vec3, owl: Option<&crate::owl::Shelter>) {
        self.data.clear();
        for d in &rain.drops {
            let mut push = |p: Vec3, dir: Vec3, kind: f32, age: f32| {
                let ndc = *vp * p.extend(1.);
                if ndc.w < 0.7 || ndc.x.abs().max(ndc.y.abs()) > ndc.w * 1.19 {
                    return;
                }
                self.data.extend_from_slice(&[p.x, p.y, p.z, kind, dir.x, dir.y, dir.z, d.size, age, d.seed]);
            };
            let t = d.until;
            if t > d.span {
                push(d.pos(d.span), Vec3::ZERO, BEAD, 1. - (t - d.span) / 1.05);
            } else if t > 0. {
                let p = d.pos(t);
                let tail = d.pos((t + 0.027 * d.size.min(1.1)).min(d.span));
                push(p, tail - p, STREAK, if d.heavy { 1. } else { smooth(0., 0.22, d.span - t) });
            } else {
                let p = d.at + Vec3::Y * 0.008;
                if sky.wet < 0.38 || d.heavy {
                    push(p, Vec3::ZERO, SPOT, (-t / 2.65).min(1.));
                }
                if -t < 0.97 && p.y < GROUND + 0.009 && (d.seed < 0.11 || d.heavy) {
                    push(p, Vec3::ZERO, RING, -t / 0.97);
                }
                if -t < 0.16 && (d.seed < 0.24 || d.heavy || d.at.y > GROUND) {
                    push(p, Vec3::ZERO, CROWN, -t / 0.16);
                }
            }
        }
        if let Some(v) = owl {
            v.water(|p, size| {
                if self.data.len() < CAPACITY * STRIDE {
                    self.data.extend_from_slice(&[p.x, p.y, p.z, PEARL, 0., 0., 0., size, 1., 0.]);
                }
            });
        }
        if self.data.is_empty() {
            return;
        }
        gl.bind_vertex_array(Some(&self.vao));
        gl.bind_buffer(GL::ARRAY_BUFFER, Some(&self.buf));
        // Do not allocate between taking the view and submitting it.
        let arr = unsafe { js_sys::Float32Array::view(&self.data) };
        gl.buffer_sub_data_with_i32_and_array_buffer_view(GL::ARRAY_BUFFER, 0, &arr);
        self.paint
            .bind(gl)
            .m4("uVP", vp)
            .v3("uCam", cam)
            .v3("uRight", right)
            .f("uDay", sky.day)
            .f("uWet", sky.wet)
            .f("uScale", if rain.small { 1.3 } else { 1. });
        gl.draw_arrays_instanced(GL::TRIANGLE_STRIP, 0, 4, (self.data.len() / STRIDE) as i32);
    }
}

const VS: &str = r#"
layout(location=0) in vec4 aPos;
layout(location=1) in vec4 aDir;
layout(location=2) in vec2 aTime;
uniform mat4 uVP;
uniform vec3 uCam,uRight;
uniform float uScale, uDay;
out vec2 vUv;
flat out vec4 vPaint;
flat out vec4 vInfo;
void main(){
  vec2 uv=vec2(float(gl_VertexID&1),float(gl_VertexID>>1));
  vec2 q=uv*2.-1.;
  vec3 p=aPos.xyz;
  float kind=aPos.w, size=aDir.w, age=aTime.x, seed=aTime.y;
  vec3 toEye=normalize(uCam-p);
  float depth=length(uCam-p), r=length(p.xz);
  float warm=(1.-smoothstep(2.45,5.2,r))*(1.-smoothstep(0.96,3.8,p.y));
  vec3 sky=mix(vec3(0.48,0.76,1.),vec3(0.89,1.07,1.24),uDay);
  vec3 col=mix(sky,vec3(1.64,0.59,0.108),warm);
  float alpha=1.;
  if(kind<0.5) {
    vec3 axis=aDir.xyz;
    float width=(0.006+0.0045*seed)*size*uScale;
    bool bead=size>1.5;
    if(bead) { width=0.022; axis.y+=0.053; }
    p+=uv.y*axis+q.x*width*normalize(cross(axis,toEye)+vec3(0.0001));
    float face=dot(normalize(uCam),normalize(uCam-aPos.xyz));
    alpha=(bead?0.72:0.086+0.26*seed*seed)*age;
    alpha*=smoothstep(2.,5.8,depth)*(1.-smoothstep(13.,24.,depth)*0.81);
    if(!bead) alpha*=1.-smoothstep(0.969,0.994,face)*0.79;
    alpha*=1.-smoothstep(7.,13.,r);
    if(!bead) alpha*=1.+1.2*uDay;
  } else if(kind<1.5) {
    p.xz+=q*size*(0.036+0.295*age);
    alpha=(1.-age)*(0.35+warm*0.15);
  } else if(kind<2.5) {
    p+=uRight*q.x*(0.046+0.087*age)*size;
    p.y+=uv.y*size*0.114;
    alpha=(1.-age*age)*0.74;
  } else if(kind<3.5) {
    p.xz+=q*size*(0.048+0.041*smoothstep(0.,0.21,age));
    col=vec3(0.003,0.007,0.014);
    alpha=(p.y>-0.65?0.27:0.42)*(1.-smoothstep(0.31,1.,age));
  } else if(kind<4.5) {
    p+=uRight*q.x*0.024*age;
    p.y-=uv.y*0.072*age;
    alpha=age;
  } else {
    // A deep blue rim, a spot of sky and an orange reflection below.
    p+=size*(q.x*uRight+1.32*q.y*cross(toEye,uRight));
    col=mix(vec3(.25,.67,1.18),vec3(.64,1.,1.31),uDay);
  }
  vUv=q;vInfo=vec4(kind,age,seed,size);
  vPaint=vec4(col,alpha);
  gl_Position=uVP*vec4(p,1.);
}
"#;

const FS: &str = r#"
in vec2 vUv;
flat in vec4 vPaint;
flat in vec4 vInfo;
uniform float uWet;
layout(location=0) out vec4 o;
layout(location=1) out vec4 oG;
void main(){
  float kind=vInfo.x, age=vInfo.y, seed=vInfo.z, a=vPaint.a;
  vec2 q=vUv;
  float r=length(q), y=q.y*0.5+0.5;
  if(kind<0.5){
    if(vInfo.w>1.5) a*=1.-smoothstep(0.18,0.77,r);
    else a*=(1.-smoothstep(0.,1.,abs(q.x)))*(1.-y*y)*smoothstep(0.,0.19,y);
  }else if(kind<1.5){
    float px=clamp(fwidth(r),0.021,0.12);
    float edge=1.-smoothstep(0.,px*1.64,abs(r-0.82));
    float inner=(1.-smoothstep(0.,px,abs(r-0.5)))*0.61;
    float broken=0.29+0.71*smoothstep(-0.34,0.62,q.y*sin(25.*seed)+sin(q.x*7.+10.*seed)*0.52);
    a*=max(edge,inner)*smoothstep(0.02,0.4,uWet)*broken;
  }else if(kind<2.5){
    float tip=4.*age*(1.-age);
    float teeth=0.52+0.37*sin(q.x*11.+14.*seed)+0.08*cos(q.x*32.+seed);
    float lip=smoothstep(0.,0.49,abs(q.x))*(1.-smoothstep(0.5,0.9,abs(q.x)));
    float h=tip*(0.19*(1.-q.x*q.x)+teeth*lip);
    float crown=step(y,h)*(1.-smoothstep(0.4,0.9,age))*smoothstep(0.,0.11,h-y+0.08);
    float dots=1.-smoothstep(0.055,0.15,length(vec2((abs(q.x)-0.78)*2., y-tip*(q.x>0.?0.96:0.62))));
    a*=max(crown,dots)*(1.-smoothstep(0.8,1.,abs(q.x)));
  }else if(kind<3.5){
    a*=(1.-smoothstep(0.49,0.97,r+0.067*sin(q.x*12.+seed)))*(1.-smoothstep(0.15,0.38,uWet));
  }else if(kind<4.5){
    a*=1.-smoothstep(0.48,0.84,length(q*vec2(1.1-0.38*y,1.)));
  }
  if(kind>4.5){
    float scale=smoothstep(.05,.14,vInfo.w);
    float d=length(vec2(q.x*(1.+scale*(.28+q.y*.45)),q.y+.10*scale));
    float edge=smoothstep(.55,.85,d);
    vec3 col=mix(vPaint.rgb,vec3(0.032,0.126,0.30),edge*scale);
    col=mix(col,vec3(1.9,.74,.19),smoothstep(.41,.88,-q.y)*scale);
    float spot=length((q-vec2(-.24,.28))*vec2(1.,.70));
    col+=vec3(1.32)*(1.-smoothstep(.14,.24,spot));
    float cover=1.-smoothstep(.81,.95,d);
    o=vec4(col,cover*mix(.78,.99,edge));oG=vec4(0.);
  }else{
    o=vec4(vPaint.rgb,a);oG=vec4(0.);
  }
}
"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stone_impact_uses_the_upper_surface() {
        let top = [Vec3::new(-0.12, 0.04, -0.11), Vec3::new(0., 0.04, 0.19), Vec3::new(0.13, 0.04, -0.1)];
        let s = Stone { index: 0, center: Vec3::ZERO, faces: vec![top, top.map(|p| p - Vec3::Y * 0.1)] };
        assert_eq!(s.hit(Vec2::ZERO, GROUND), 0.04);
        assert_eq!(s.hit(Vec2::ONE, GROUND), GROUND);
    }

    #[test]
    fn ground_and_tarp_impacts_match_the_fall_and_retire() {
        let mut w = Weather::new(false);
        let mut rain = Rain::new(false);
        let mut cues = 0;
        let mut peak = 0;
        w.select(2, 0.81);
        for _ in 0..9000 {
            w.step(0.02, 0., true, true);
            cues |= rain.step(0.02, &mut w, &[], true);
            peak = peak.max(rain.drops.len());
            for d in rain.drops.iter().rev().take(12) {
                let p = (w.stage.inverse() * d.at).xz().abs();
                if !d.heavy {
                    assert!(!p.cmplt(tarp::HALF).all());
                }
                assert!(d.pos(d.span).y > 2.);
                assert_eq!(d.pos(0.), d.at);
            }
        }
        assert_ne!(cues & sound::DROP, 0);
        assert!(peak > 400 && peak < MAX);
        w.select(0, 0.);
        for _ in 0..3500 {
            w.step(0.02, 0., true, true);
            rain.step(0.02, &mut w, &[], true);
        }
        assert!(rain.drops.is_empty());
        assert_eq!(rain.drops.capacity(), MAX);
    }
}
