// Faces are painted on the sculpt, so a blink turns with the cheek and
// disappears behind the muzzle in profile. IDs follow Fur in pets.rs.
const int GINGER=0, SILVER=1, TUXEDO=2, CALICO=3, SEAL=4, SNOW=5,
          TORTIE=6, BLUE=7, BENGAL=8, RAGDOLL=9, VAN=10;
const int PIED=11, GOLDEN=12, BEAGLE=13, DALMATIAN=14, SHIBA=15, HUSKY=16;
uniform float uPart;
uniform vec2 uWob; // coat ID and lid opening on each rigid pose
uniform vec3 uFlop; // how far this pet has faded into the trees
uniform sampler2D uPaint;
in vec3 vW, vN, vL;
in vec2 vUv;

void main() {
  int coat = int(uWob.x);
  bool dog = coat >= PIED;
  float dusk = uFlop.x;
  if (dusk >= 1.) discard;
  float part = mod(uPart, 5.);
  vec3 n = normalize(vN), v = normalize(uCam-vW);
  vec3 L = uFirePos + vec3(0.,0.54,0.) - vW;
  float d = length(L);
  L /= d;
  vec3 q = vec3(abs(vL.x),vL.yz);
  vec2 lay = part < 0.5 ? vec2(atan(length(q.xy),q.z),atan(q.x,q.y)) * 0.50 : vUv;
  // Keep strokes from pinching together at the rounded ends of the back.
  if (part > 3.5 && vUv.x < 1.) lay.y *= smoothstep(0.,0.2,min(vUv.x,1.-vUv.x));
  vec3 stroke = texture(uPaint,lay).rgb - 0.5;
  float fine = texture(uPaint,lay*vec2(2.3,2.)+0.37).r - 0.5;
  float torn = stroke.r*0.75 + fine*0.55;
  vec3 cream = mix(rgb(0xffe5c2),rgb(0xfff4df),cut(0.01,stroke.r));
  vec3 honey = mix(rgb(0xe48039),rgb(0xffad50),cut(0.01,stroke.r));
  vec3 rust = mix(rgb(0xa84523),rgb(0xbf5323),cut(-0.02,stroke.r));
  vec3 cocoa = mix(rgb(0x733332),rgb(0x904638),cut(0.01,stroke.r));
  vec3 saddle = mix(rgb(0xb96030),rgb(0xd67e3d),cut(0.04,stroke.r));
  vec3 white = mix(rgb(0xe3e6f8),rgb(0xfffcf4),cut(0.01,stroke.r));
  vec3 black = mix(rgb(0x383243),rgb(0x504957),cut(0.01,stroke.r));
  vec3 slate = mix(rgb(0x657195),rgb(0x8596ba),cut(0.01,stroke.r));
  vec3 silver = mix(rgb(0xb3bacd),rgb(0xd6d8e1),cut(0.01,stroke.r));
  vec3 gold = mix(rgb(0xf2ad54),rgb(0xffce7a),cut(0.01,stroke.r));
  vec3 coatColor = cream, marking = cocoa;
  if (coat == GINGER || coat == BENGAL) {
    coatColor = coat == GINGER ? honey : gold;
    marking = coat == GINGER ? rust : cocoa;
  } else if (coat == SILVER) {
    coatColor = silver;
    marking = black;
  } else if (coat == TUXEDO || coat == TORTIE) {
    coatColor = black;
    marking = honey;
  } else if (coat == CALICO || coat == SNOW || coat == VAN || coat == DALMATIAN) {
    coatColor = white;
    marking = coat == VAN ? honey : black;
  } else if (coat == SEAL || coat == RAGDOLL) {
    marking = coat == SEAL ? mix(cocoa,black,0.56) : slate;
  } else if (coat == BLUE) {
    coatColor = slate;
  } else if (coat == GOLDEN || coat == BEAGLE || coat == SHIBA) {
    coatColor = coat == GOLDEN ? gold : (coat == SHIBA ? honey : saddle);
    marking = coat == GOLDEN ? honey : (coat == SHIBA ? rust : black);
  } else if (coat == HUSKY) {
    coatColor = slate;
    marking = black;
  }
  vec3 base = coatColor;
  bool tabby = coat == GINGER || coat == SILVER || coat == BENGAL;
  bool pointed = coat == SEAL || coat == RAGDOLL;
  bool upright = coat == SHIBA || coat == HUSKY;
  float ink = 0., shine = 0., eye = 0., fur = 1.;
  if (part < 0.5) {
    float j = torn*0.045;
    float bib = max(-q.y-0.076+0.18*q.x,0.037-q.x-q.y*0.62);
    float muzzle = cut(0.,bib+j)*cut(0.045,q.z);
    if (coat == PIED) {
      // One chocolate eye patch, a smaller spot under the other ear.
      float marking = length((vL.xy - vec2(0.214,0.10))*vec2(1.,0.74));
      base = mix(cream,saddle,cut(0.,max(0.165-marking,-vL.x-0.23+vL.y*0.28)+j));
      base = mix(base,cocoa,cut(0.,0.142-marking+j)*cut(0.07,q.z));
      base = mix(base,cream,cut(0.,0.06-length((vL.xy-vec2(0.162,0.134))*vec2(1.15,2.3))+j)*cut(0.16,q.z));
    } else if (tabby) {
      // Split blaze, three tapered forehead stripes and two swept cheeks.
      float ridge = min(q.x+0.017,q.x-0.128+0.18*q.y);
      float bars = min(abs(ridge),q.x);
      float brow = cut(0.,0.027+0.12*(q.y-0.20)-bars+j*0.6)*cut(0.,q.y-0.115+j);
      float cheek = abs(abs(q.y+0.042-0.32*(q.x-0.25))-0.043);
      base = mix(base,marking,max(brow,cut(0.,0.015-cheek+j)*cut(0.21,q.x+j)));
      base = mix(base,cream,muzzle);
    } else if (coat == TUXEDO) {
      base = mix(base,white,muzzle);
    } else if (coat == CALICO || coat == VAN) {
      // A split cap with a white lightning bolt down the forehead.
      float cap = min(q.x - 0.052 + q.y*0.18 + 0.022*sin(vL.x*13.+q.y*27.),
                      q.y + (coat == VAN ? -0.127 : 0.057) - 0.16*vL.x);
      base = mix(base,coat == CALICO && vL.x < 0. ? black : honey,cut(0.,cap+j));
    } else if (coat == TORTIE) {
      float flare = 0.065-abs(vL.x+0.021-q.y*0.47)+0.044*sin(28.*q.y);
      base = mix(base,marking,cut(0.,max(flare,vL.x*0.37-q.y-0.11)+j*1.6));
    } else if (pointed) {
      float mask = length(vec2(q.x,q.y+0.033)*vec2(0.79,1.)) - 0.215;
      base = mix(base,marking,cut(0.,-mask+j)*cut(0.11,q.z));
      if (coat == RAGDOLL) base = mix(base,white,cut(0.,0.068-q.x-q.y*0.72+j)*cut(0.07,q.z));
    } else if (coat == DALMATIAN) {
      float spots = min(length(vL.xy-vec2(-0.151,0.064))-0.115,
                        length(vL.xy-vec2(0.075,0.218))-0.055);
      spots = min(spots,length(vL.xy-vec2(0.247,-0.069))-0.049);
      base = mix(base,black,cut(0.,-spots+j));
    } else if (upright || coat == BEAGLE || coat == GOLDEN) {
      float pale = -q.y-0.105+0.34*q.x;
      if (coat == BEAGLE) pale = max(pale,0.056-q.x+0.018*sin(17.*q.y));
      if (coat == HUSKY) {
        base = mix(base,marking,cut(0.,q.y+0.35*q.x-0.12+j));
        pale = max(pale,0.109-length((q.xy-vec2(0.134,0.025))*vec2(0.83,1.)));
      }
      if (upright) pale = max(pale,0.044-length((q.xy-vec2(0.138,0.129))*vec2(0.73,1.3)));
      base = mix(base,coat == HUSKY ? white : cream,cut(0.,pale+j)*cut(0.02,q.z));
    }
    if (q.z > (dog ? 0.37 : 0.29)) {
      float width = dog ? 0.125 : 0.089;
      float lip = (dog ? -0.161 : -0.136) - 0.014*sin(3.14159*q.x/width) + 0.01*q.x/width;
      ink = max(hair(q.y,lip,0.0055)*step(q.x,width), hair(q.x,0.,0.0045)*step(lip,q.y)*step(q.y,-0.085));
      vec2 spots = vec2(q.x-width*0.7,q.y-lip-0.027);
      float dot_ = min(length(spots),length(spots-vec2(0.022,0.013)));
      ink = max(ink,0.7*(1.-cut(0.006,dot_)));
    }
    if (q.z > 0.12 && (!dog || q.z < 0.316)) {
      float open = uWob.y;
      vec2 e = (q.xy - (dog ? vec2(0.153,0.033) : vec2(0.143,0.015))) / (dog ? 0.064 : 0.069);
      // The lower lid rises into a smile. One curved ink stroke stays
      // behind when the upper eyelid reaches it.
      float arch = -0.17 + 0.47*e.x*e.x;
      float top = mix(arch,1.02-0.55*e.x*e.x,open);
      float low = mix(arch,-0.97+0.45*e.x*e.x,open);
      float rim = min(min(top-e.y,e.y-low),1.-length(e));
      eye = cut(0.,rim)*smoothstep(0.,0.16,open);
      vec3 iris = dog ? mix(rgb(0x4b1f24),rgb(0xc7782b),cut(0.30,-e.y))
                      : mix(rgb(0x1b4d44),rgb(0x8ec570),cut(0.30,-e.y));
      if (pointed || coat == HUSKY || (coat == SNOW && vL.x > 0.))
        iris = mix(rgb(0x235682),rgb(0x83edff),cut(0.30,-e.y));
      if (coat == BLUE || coat == TORTIE || coat == BENGAL)
        iris = mix(rgb(0x975021),rgb(0xffcc48),cut(0.30,-e.y));
      float pupil = length((e-vec2(0.,0.065))*vec2(dog ? 1. : 1.24,0.91));
      iris = mix(rgb(0x170e1e),iris,cut(0.64,pupil));
      float glint = min(length(e-vec2(-0.29*sign(vL.x),0.36))-0.214,
                        length(e-vec2(0.29*sign(vL.x),-0.28))-0.092);
      iris = mix(iris,rgb(0xfff6df),1.-cut(0.,glint));
      base = mix(base,iris,eye);
      ink = max(ink,max(hair(rim,0.,0.086)*open,hair(e.y,top,0.106)*(1.-cut(0.97,abs(e.x)))));
    }
  } else if (part < 1.5) {
    float inner = step(5.,vUv.x)*cut(0.,0.75-abs(vUv.x-10.)+torn*0.14)*cut(0.,0.85-vUv.y);
    if (pointed || coat == PIED || coat == GOLDEN || coat == DALMATIAN || coat == HUSKY) base = marking;
    if (coat == BEAGLE) base = cocoa;
    if (coat == CALICO || coat == VAN) base = honey;
    if (coat == TORTIE) base = mix(base,honey,cut(0.63,vUv.y+torn*0.15));
    if (!dog || upright) base = mix(base,mix(rgb(0xb45250),rgb(0xf68b77),cut(0.23,vUv.y)),inner);
  } else if (part < 2.5) {
    base = dog || coat == SEAL || coat == BLUE ? rgb(0x281928) : rgb(0xd06861);
    ink = 1.-cut(0.19,length(vec2(abs(vUv.x)-0.52,vUv.y+0.05)));
    shine = 1.;
    fur = 0.;
  } else if (part < 3.5) {
    base = cream;
    fur = 0.;
  } else {
    float run = floor(vUv.x), t = fract(vUv.x), h = vUv.y;
    float j = torn*0.26;
    if (run < 0.5) {
      if (coat == PIED || coat == BEAGLE) {
        base = mix(base,coat == PIED ? saddle : black,cut(0.,h+0.25-t+0.22*sin(11.*t)+j));
      } else if (coat == BENGAL || coat == DALMATIAN) {
        // Stagger the spots down the flanks and break their edges with
        // the same brush grain as the face. Bengals have hollow rosettes.
        vec2 grid = vec2(5.1*t,1.65*h+0.67);
        grid.x += 0.46*floor(grid.y);
        float spot = length(fract(grid)-0.5) + 0.35*j;
        float radius = 0.29+0.072*sin(dot(floor(grid),vec2(3.1,5.)));
        base = mix(base,marking,1.-cut(0.,spot-radius));
        if (coat == BENGAL) base = mix(base,saddle,1.-cut(0.,spot-radius*0.48));
      } else if (tabby) {
        float stripe = abs(fract(t*4.6 + 0.21*h + 0.05*sin(t*15.+6.*h) + j*0.45)-0.5);
        base = mix(base,marking,cut(0.,0.10+0.14*h-stripe+j*0.3)*cut(-0.28,h+j)*cut(0.11,t));
      } else if (coat == CALICO || coat == TORTIE) {
        float patches = sin(12.*t+2.1*h) + 0.66*cos(17.*t-4.8*h) + 2.*j;
        base = mix(base,honey,cut(0.32,patches));
        if (coat == CALICO) base = mix(base,black,cut(0.38,-patches));
      } else if (upright) {
        base = mix(base,marking,cut(0.,h-0.55+0.23*cos(t*8.)+j));
      }
      if (tabby || dog || coat == TUXEDO) base = mix(base,cream,cut(0.,-0.58-h+j));
    } else if (run < 3.5) {
      if (pointed && run >= 2.) {
        base = mix(base,marking,run == 2. ? cut(0.47,t+j) : 1.);
        if (coat == RAGDOLL && run == 3.) base = white;
      } else if (tabby || dog || coat == TUXEDO) {
        base = mix(base,cream,run == 2. ? cut(0.56,t+j) : 1.);
      }
    } else {
      if (tabby || coat == VAN || coat == TORTIE) {
        base = mix(coat == VAN ? honey : base,coat == VAN ? rust : marking,cut(0.53,fract(t*5.2+j)));
      } else if (pointed || coat == CALICO || coat == BEAGLE) base = marking;
      else if (coat == PIED) base = saddle;
      else if (coat == DALMATIAN) base = mix(base,black,cut(0.72,fract(3.*t+j)));
      else if (upright) base = mix(base,cream,cut(0.,h+j));
      if (tabby || dog || coat == CALICO || coat == TUXEDO) base = mix(base,cream,cut(0.82,t+j*0.42));
    }
  }

  base *= 1. + (cut(0.23,-fine)*0.15 - cut(0.21,fine)*0.22)*fur*(1.-eye);
  float moon = walkShadow(vW,n)*castShadow(vW,n);
  float key = cut(0.31,dot(n,uKeyDir)+0.10*torn)*moon;
  vec3 col = base*mix(vec3(0.12,0.095,0.185),vec3(0.31,0.28,0.43),key);
  float reach = clamp(1.76 - d/4.4,0.,1.);
  float g = reach*(0.12+0.8*max(dot(n,L),0.))*uFire + 0.085*torn;
  col = daylight(warmed(col,base,g),base,key);
  col = mix(col,base*vec3(1.,0.88,0.76),eye);
  col = mix(col,rgb(0x1a0b17),ink);
  col = mix(col,rgb(0xffc07c),shine*cut(0.94,dot(n,normalize(L+v)))*reach);
  float rim = cut(0.64,1.-max(dot(n,v),0.)+0.12*torn)*smoothstep(0.,0.48,dot(n,L));
  col = mix(col,rgb(0xff9839)*uFire,0.76*rim*reach*(1.-eye));
  o = fadeGuest(col,dusk);
  oG = vec4(0.);
}
