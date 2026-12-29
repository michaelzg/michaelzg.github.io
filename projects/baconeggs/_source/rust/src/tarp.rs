//! A pitched flysheet. The front edge is tied high, the far edge hangs lower
//! so the water runs away from camp. The leading corner follows the camper's grip.

use glam::{Mat3, Mat4, Quat, Vec2, Vec3, Vec4};
use web_sys::WebGl2RenderingContext as GL;

use crate::{gfx, shaders::HEAD, smooth, weather::Weather, Pose, TAU};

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
}

impl Pitch {
    pub fn new(w: &Weather) -> Self {
        let t = w.age;
        let dip = if w.setup() { smooth(5.9, 8.1, t) * (1. - smooth(11.85, 13.8, t)) } else { 0. };
        let show = if w.setup() { smooth(5.6, 6.8, t) } else { smooth(0., 0.36, w.cover) };
        let low = 3.035 - 0.55 * dip + 0.04 * (w.wind.x - 1.);
        Pitch { open: w.cover, low, sway: w.wind.x - 1., show }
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

    pub fn hand(&self, w: &Weather, cam: Vec3) -> Option<Pose> {
        if !w.setup() || !w.sleeve {
            return None;
        }
        let t = w.age;
        let reach = 1. - smooth(5.2, 8.25, t);
        let lift = smooth(13.92, 15., t);
        let back = smooth(14.18, 16.5, t);
        let open = 0.94 * (1. - smooth(7.64, 8.73, t)) + 0.92 * smooth(13.65, 14.5, t);
        // When the orbit comes around to the camper's side, the elbow
        // lifts above the viewer while the fingers stay on the same corner.
        let eye = w.stage.inverse() * (cam - crate::DEFAULT_TARGET).normalize();
        if eye.z < -0.10 || eye.y > 0.83 {
            return None;
        }
        let elbow = smooth(0.32, 0.73, eye.x) * (0.33 + 0.31 * eye.y);
        let turn = w.stage
            * Quat::from_rotation_z(0.16 * reach - 0.08 * lift + elbow)
            * Quat::from_rotation_y(-0.25 * self.open)
            * Quat::from_rotation_x(0.21 + 0.32 * self.open);
        let grip = self.hem(1.)
            + Vec3::new(
                0.14 + 9. * reach + 7. * back,
                -0.06 + 1.35 * reach + 0.46 * lift + 1.6 * back,
                0.08 + 0.44 * reach,
            );
        let center = Vec3::new(1.08, 0.06, 0.0);
        let model = Mat4::from_rotation_translation(turn, w.stage * grip - turn * center);
        Some(Pose {
            model,
            deform: Vec4::new(7., open, -1., 1. - smooth(0., 0.31, open)),
            wob: Vec2::ZERO,
            flop: Vec3::ZERO,
            limb: Mat3::IDENTITY,
        })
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
        let alpha = pitch.show * smooth(0.84, 0.59, eye.y) * smooth(-0.24, 0.13, eye.z);
        if alpha <= 0. {
            return;
        }
        self.paint
            .bind(gl)
            .m4("uVP", vp)
            .m3("uStage", &Mat3::from_quat(weather.stage))
            .v4("uShape", Vec4::new(pitch.open, pitch.low, pitch.sway, alpha))
            .v3("uEye", eye)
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
uniform vec4 uShape;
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
  return vec3(-uHalf.x+x*width+z*(x-0.5)*2.4, y+z*(5.65+0.32*sin(z*3.14159)), (2.*z-1.)*uHalf.y);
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
uniform vec4 uShape;
uniform vec3 uEye;
uniform float uDay;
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
  if(alpha<0.005) discard;
  o=vec4(c,alpha);oG=vec4(0.);
}
"#;
