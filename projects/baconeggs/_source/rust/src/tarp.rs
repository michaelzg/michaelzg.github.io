//! A pitched flysheet. The front edge is tied high, the far edge hangs lower
//! so the water runs away from camp. The leading corner follows the camper's grip.

use glam::{Mat3, Mat4, Quat, Vec2, Vec3, Vec4};
use web_sys::WebGl2RenderingContext as GL;

use crate::camper::{self, Arm};
use crate::{gfx, Piece, shaders::HEAD, smooth, weather::Weather, Pose, TAU};

pub const HALF: Vec2 = Vec2::new(2.13, 1.73);

pub struct Tarp {
    mesh: gfx::Mesh,
    paint: gfx::Prog,
}

pub struct Pitch {
    open: f32,
    low: f32,
    sway: f32,
    show: f32,
    pub leak: Vec4,
}

impl Pitch {
    pub fn new(w: &Weather) -> Self {
        let t = w.age;
        let dip = if w.setup() { smooth(5.9, 8.1, t) * (1. - smooth(11.85, 13.8, t)) } else { 0. };
        let show = if w.setup() && w.sleeve { smooth(5.6, 6.8, t) } else { smooth(0., 0.36, w.cover) };
        let low = 3.035 - 0.55 * dip + 0.04 * (w.wind.x - 1.);
        Pitch { open: w.cover, low, sway: w.wind.x - 1., show, leak: Vec4::ZERO }
    }

    // The back hem can pass directly across the camper's head. Extend
    // the cutaway over the whole cloth while the figure is in view.
    pub fn cutaway(&mut self, opacity: f32) {
        self.show *= 1. - 0.79 * opacity.max(0.);
    }

    // Same corner and hem as in VS. The first bead always forms in the dip.
    pub fn hem(&self, u: f32) -> Vec3 {
        let sag = (0.31 + 0.045 * self.sway) * 4. * u * (1. - u);
        Vec3::new(
            -HALF.x + u * (0.91 + (2. * HALF.x - 0.91) * self.open),
            3.12 * (1. - u) + self.low * u - sag,
            -HALF.y,
        )
    }

    pub fn camper(&self, w: &Weather) -> Option<Pull> {
        if !w.setup() || !w.sleeve { return None; }
        let t = w.age;
        let opacity = smooth(6.42, 7.61, t) * (1. - smooth(14.37, 15.55, t));
        if opacity <= 0. { return None; }
        let reach = 1. - smooth(6.5, 8.25, t);
        let lift = smooth(13.92, 15., t);
        let open = 0.94 * (1. - smooth(7.64, 8.73, t)) + 0.92 * smooth(13.65, 14.5, t);
        // Face the back hem. The knees stay put while the shoulders follow
        // the corner from left to right. Orbiting must not move the wrist.
        let base = w.stage * Quat::from_rotation_y(crate::PI * 0.5);
        let seat = Mat4::from_rotation_translation(base, w.stage * SEAT);
        let coat = seat * Mat4::from_rotation_y(-0.42 + 0.65 * self.open)
            * Mat4::from_rotation_z(0.34 + 0.09 * (1. - reach) - 0.11 * lift);
        let head = coat * Mat4::from_translation(Vec3::new(-0.19, 3.22, 0.))
            * Mat4::from_rotation_y(-0.23 + 0.37 * self.open)
            * Mat4::from_rotation_z(0.13 - 0.15 * lift);
        let turn = base * Quat::from_rotation_y(-0.68 + 0.86 * self.open)
            * Quat::from_rotation_z(0.16 * reach - 0.08 * lift);
        let grip = self.hem(1.) + Vec3::new(0.14 + 0.91 * reach, -0.06 + 0.55 * reach + 0.46 * lift, 0.08 - 0.6 * reach - 0.54 * lift);
        let center = Vec3::new(1.08, 0.06, 0.);
        // Turn about the grip to follow the elbow as the corner crosses
        // her body. The knuckles stay on the cord through the whole pull.
        let aim = Arm::reach(coat, -1., w.stage * grip);
        let along = turn * Vec3::new(1., 0.48, 0.11).normalize();
        let rotation = Quat::from_rotation_arc(along, aim.forearm.x_axis.truncate().normalize());
        let turn = Quat::IDENTITY.slerp(rotation, 0.80) * turn;
        let hand = Mat4::from_scale_rotation_translation(
            Vec3::splat(camper::GRIP_SCALE), turn, w.stage * grip - turn * (center * camper::GRIP_SCALE),
        );
        let grasp = Arm::reach(coat, -1., hand.transform_point3(camper::WRIST.with_z(-camper::WRIST.z)));
        let rest = Arm::reach(coat, 1., seat.transform_point3(Vec3::new(-1.75, 0.24, 0.99)));
        let deform = Vec4::new(7., open, -1., 1. - smooth(0., 0.31, open));
        Some(Pull { seat, coat, head, hand, deform, grasp, rest, opacity })
    }
}

// The kneeling camper's ankle and knee pads are 1.18 below her hips.
const SEAT: Vec3 = Vec3::new(1.79, 0.51, -5.22);

pub struct Pull {
    seat: Mat4,
    coat: Mat4,
    head: Mat4,
    hand: Mat4,
    deform: Vec4,
    grasp: Arm,
    rest: Arm,
    pub opacity: f32,
}

impl Pull {
    pub fn framing(w: &Weather, aspect: f32, target: Vec3, radius: f32, view: Vec2) -> (Vec3, f32) {
        if !w.setup() || !w.sleeve { return (target, radius); }
        let k = smooth(5.2, 6.63, w.age) * (1. - smooth(15.34, 16.5, w.age));
        let center = w.stage * Vec3::new(0.52, 1.12, -1.8);
        let bounds = [-1., 1.].into_iter().flat_map(|s| [
            SEAT + Vec3::new(s * 1.45, 4.15, 0.4),
            SEAT + Vec3::new(s * 1.3, -1.18, -0.85),
            Vec3::new(s * 2.5, -0.67, 1.8),
            Vec3::new(s * 2.2, 3.9, -1.7),
        ].map(|p| w.stage * p));
        let wide = crate::frame_radius(view, aspect, center, bounds).max(radius);
        (target.lerp(center, k), radius + (wide - radius) * k)
    }

    pub fn shadow_center(&self) -> Vec3 {
        self.seat.w_axis.truncate() * 0.73
    }

    pub fn cast<'a>(&self, kit: &'a [Piece], out: &mut Vec<(&'a Piece, Pose)>) {
        camper::cast_body(kit, out, self.coat, self.head, Some(self.seat),
            camper::Expression { sway: 0., smile: 0.2, blink: 0. });
        self.grasp.cast_grip(self.hand, self.deform, kit, kit, out);
        self.rest.cast(1., kit, out);
    }
}

impl Tarp {
    pub fn new(gl: &GL) -> Result<Self, String> {
        let mut vertices = Vec::new();
        let mut indices = Vec::new();
        // Parametric surfaces: the canvas, a rolled leading corner, two
        // tensioned lines leading up into the branches on each side.
        for (surface, nx, ny) in [(0, 72, 24), (1, 16, 12), (2, 12, 8), (3, 12, 8), (4, 12, 8), (5, 12, 8)] {
            let start = (vertices.len() / 3) as u32;
            for j in 0..=ny {
                for i in 0..=nx {
                    vertices.extend([i as f32 / nx as f32, j as f32 / ny as f32, surface as f32]);
                    if i == nx || j == ny {
                        continue;
                    }
                    let a = start + i + j * (nx + 1);
                    let b = a + nx + 1;
                    indices.extend([a, b, a + 1, b, b + 1, a + 1]);
                }
            }
        }
        Ok(Tarp {
            mesh: gfx::mesh(gl, &[(0, 3, &vertices)], Some(&indices)),
            paint: gfx::program(gl, "tarp", &(HEAD.to_owned() + VS), &(HEAD.to_owned() + FS))?,
        })
    }

    pub fn draw(&self, gl: &GL, vp: &Mat4, cam: Vec3, weather: &Weather, pitch: &Pitch, day: f32) {
        if pitch.show <= 0. {
            return;
        }
        let eye = weather.stage.inverse() * (cam - crate::DEFAULT_TARGET).normalize();
        // The fly cuts away as the orbit goes overhead, as in a model tent.
        let front = smooth(-0.24, 0.13, eye.z);
        let alpha = pitch.show * smooth(0.84, 0.59, eye.y) * front.max(pitch.leak.w);
        if alpha <= 0. {
            return;
        }
        self.paint
            .bind(gl)
            .m4("uVP", vp)
            .m3("uStage", &Mat3::from_quat(weather.stage))
            .v4("uShape", Vec4::new(pitch.open, pitch.low, pitch.sway, alpha))
            .v3("uEye", eye)
            .v4("uLeak", (weather.stage.inverse() * pitch.leak.truncate()).extend(pitch.leak.w))
            .f("uDay", day)
            .v2("uHalf", HALF)
            .i("uPaint", 5)
            .f("uRoll", if weather.sleeve && weather.setup() { 1. } else { 0. })
            .f("uTau", TAU);
        // During the cutaway, avoid clipping the fire on transparent cloth.
        gl.depth_mask(alpha > 0.98);
        self.mesh.draw(gl, GL::TRIANGLES);
    }
}

const VS: &str = r#"
layout(location=0) in vec3 a;
uniform mat4 uVP;
uniform mat3 uStage;
uniform vec4 uShape, uLeak;
uniform vec2 uHalf;
uniform float uTau, uRoll;
out vec3 vLocal, vParam;
vec3 fabric(float x, float z) {
  float loose = 1.-uShape.x;
  float sag = (0.31 + 0.045*uShape.z)*4.*x*(1.-x);
  float y = mix(3.12,uShape.y,x) - sag;
  float roll = sin(42.*x + 3.25*z + uShape.z) + 0.6*sin(68.*x + 6.*z);
  y += (0.038 + 0.20*loose)*roll*min(1.,z*3.)*sin(uTau*0.5*x);
  float width = mix(0.91,2.*uHalf.x,uShape.x);
  vec3 point=vec3(-uHalf.x+x*width+z*(x-0.5)*2.4, y+z*(5.65+0.32*sin(z*3.14159)), (2.*z-1.)*uHalf.y);
  // The weight of the pool pulls the cloth down towards the leak.
  float d=length(point.xz-uLeak.xz);
  float pool=min(point.y,uLeak.y+.44*d+.15*d*d);
  point.y=mix(point.y,pool,uLeak.w);
  return point;
}
void main() {
  float u=a.x,v=a.y;
  vec3 p;
  if(a.z < 0.5) p=fabric(u,v);
  else {
    bool tie=a.z>1.5;
    float left=mod(a.z,2.);
    vec3 start=fabric(left,step(3.5,a.z));
    vec3 along=vec3(2.*left-1.,0.,0.);
    float radius;
    if(tie) {
      p=start+along*(7.5*u)+vec3(0.,u*(1.6-0.56*(1.-u)),(a.z>3.5?1.:-1.)*u*2.6);
      radius=0.013+0.016*step(u,0.02);
    } else {
      p=start+vec3(0.63*u-0.14,-0.01,0.012);
      radius=0.015+(0.019+0.20*uRoll*(1.-smoothstep(0.62,1.,uShape.x)))*sin(3.14159*u);
    }
    p.yz+=radius*vec2(cos(uTau*v),sin(uTau*v));
  }
  vLocal=p; vParam=a; gl_Position=uVP*vec4(uStage*p,1.);
}
"#;

const FS: &str = r#"
uniform sampler2D uPaint;
uniform vec4 uShape, uLeak;
uniform vec3 uEye;
uniform float uDay, uRoll;
in vec3 vLocal, vParam;
layout(location=0) out vec4 o;
layout(location=1) out vec4 oG;
void main() {
  vec2 p = vParam.xy;
  float grain = texture(uPaint, p*vec2(2.7,3.2)).g-0.5;
  float light = max(0.,dot(normalize(cross(dFdx(vLocal),dFdy(vLocal))),normalize(-vLocal)));
  vec3 c;
  if (vParam.z>1.5) {
    c = mix(vec3(0.032,0.022,0.035),vec3(0.43,0.23,0.082),step(0.35,sin(p.y*6.28)));
  } else {
    vec2 edge = min(p,1.-p);
    float seam = min(edge.x,edge.y);
    float stripe=abs(fract(p.x*3.+0.5)-0.5);
    float thread=step(0.27,fract(82.*(p.x+p.y)));
    vec3 night=vec3(0.013,0.029,0.045);
    c = mix(night,vec3(0.067,0.113,0.123),0.13+0.53*light+grain*0.34);
    c += vec3(0.052,0.037,0.012)*light*(1.+grain);
    c += uDay*vec3(0.09,0.21,0.17)*(0.58+light+0.48*grain);
    if(stripe<0.023 || seam < 0.046) c*=0.44;
    if(edge.x+edge.y < 0.126) c=vec3(0.042,0.022,0.021);
    if(abs(seam-0.036)<0.002 || abs(stripe-0.013)<0.004) c+=thread*vec3(0.19,0.119,0.057);
    if(seam<0.015 || vParam.z>0.5) c=mix(vec3(0.033,0.016,0.025),vec3(0.32,0.135,0.042),0.16+0.8*light);
    if(seam<0.004 || edge.x+edge.y<0.016) c*=0.18;
    float grommet=length(edge-0.045);
    if(grommet<0.024) c=grommet>0.013?vec3(0.6,0.28,0.088):night;
  }
  float sight = dot(uEye.xz,vLocal.xz);
  float alpha=uShape.w*(1.-smoothstep(0.09,1.6,sight)*(1.-smoothstep(3.65,4.75,vLocal.y)));
  alpha=max(alpha,uShape.w*uLeak.w*(1.-smoothstep(.18,1.2,distance(vLocal,uLeak.xyz))));
  // Leave the cord and hem legible during the cutaway.
  float hem=max(step(0.5,vParam.z),1.-smoothstep(0.018,0.045,p.y));
  alpha=mix(alpha,sqrt(alpha),hem*uRoll);
  if(alpha<0.005) discard;
  o=vec4(c,alpha);oG=vec4(0.);
}
"#;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{camera_fov, guest::GROUND, DEFAULT_RADIUS, DEFAULT_TARGET};

    #[test]
    fn both_arms_connect_to_the_same_grounded_camper_as_the_fly_opens() {
        for angle in [0., 2.81] {
            let mut w = Weather::new(false);
            w.select(2, angle);
            let mut seen = 0;
            let mut previous: Option<Vec3> = None;
            for _ in 0..(18 * 60) {
                w.step(1. / 60., angle, true, true);
                let pitch = Pitch::new(&w);
                let Some(pull) = pitch.camper(&w) else { continue };
                seen += 1;
                assert!((pull.seat.transform_point3(-1.18 * Vec3::Y).y - GROUND).abs() < 0.001);
                let wrist = pull.hand.transform_point3(camper::WRIST * Vec3::new(1., 1., -1.));
                assert!(pull.grasp.forearm.w_axis.truncate().distance(wrist) < 1e-5);
                if (8.8..13.6).contains(&w.age) {
                    let corner = w.stage * pitch.hem(1.);
                    assert!(pull.hand.transform_point3(Vec3::new(1.08, 0.06, 0.)).distance(corner) < 0.18);
                }
                for (arm, side) in [(&pull.grasp, -1.), (&pull.rest, 1.)] {
                    let elbow = arm.upper.w_axis.truncate();
                    let shoulder = pull.coat.transform_point3(Vec3::new(-0.06, 2.11, 0.94 * side));
                    assert!(elbow.distance(arm.forearm.transform_point3(Vec3::X * camper::FOREARM)) < 1e-5);
                    assert!(shoulder.distance(arm.upper.transform_point3(Vec3::X * camper::UPPER)) < 1e-5);
                    assert!((shoulder.distance(elbow) - camper::UPPER).abs() < 1e-4, "stretch at {} arm {side}", w.age);
                }
                let along = pull.hand.transform_vector3(Vec3::new(1., 0.48, 0.11)).normalize();
                let dot = pull.grasp.forearm.x_axis.truncate().dot(along);
                assert!(dot > 0.20, "bent wrist at {}s: {dot}", w.age);
                let elbow = pull.grasp.upper.w_axis.truncate();
                if let Some(prev) = previous { assert!(elbow.distance(prev) < 0.13, "jump at {}", w.age); }
                previous = Some(elbow);
                for aspect in [0.46, 1., 1.8] {
                    for yaw in [0., 1.5, 3.1, 4.7] {
                        let view = Vec2::new(yaw, 1.03);
                        let (target, radius) = Pull::framing(&w, aspect, DEFAULT_TARGET, DEFAULT_RADIUS, view);
                        let eye = Vec3::new(yaw.sin() * view.y.sin(), view.y.cos(), yaw.cos() * view.y.sin());
                        let vp = Mat4::perspective_rh_gl(camera_fov(aspect), aspect, crate::NEAR_FAR.x, crate::NEAR_FAR.y)
                            * Mat4::look_at_rh(target + radius * eye, target, Vec3::Y);
                        for p in [pull.head.transform_point3(Vec3::Y * 0.83), pull.seat.w_axis.truncate(), elbow, wrist] {
                            assert!(vp.project_point3(p).abs().max_element() < 1.);
                        }
                    }
                }
            }
            assert!(seen > 500);
        }
    }
}
