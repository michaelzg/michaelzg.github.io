// The tabby and the pied pup. Faces are painted on the sculpt, so a blink
// turns with the cheek and disappears behind the muzzle in profile.
uniform float uPart;
uniform vec2 uLids, uDusk;
uniform sampler2D uPaint;
in vec3 vW, vN, vL;
in vec2 vUv;

void main() {
  bool dog = uPart >= 5.;
  float dusk = dog ? uDusk.y : uDusk.x;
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
  vec3 base = dog ? cream : honey;
  float ink = 0., shine = 0., eye = 0., fur = 1.;
  if (part < 0.5) {
    float j = torn*0.045;
    if (dog) {
      // One chocolate eye patch, a smaller spot under the other ear.
      float marking = length((vL.xy - vec2(0.214,0.10))*vec2(1.,0.74));
      base = mix(cream,saddle,cut(0.,max(0.165-marking,-vL.x-0.23+vL.y*0.28)+j));
      base = mix(base,cocoa,cut(0.,0.142-marking+j)*cut(0.07,q.z));
      base = mix(base,cream,cut(0.,0.06-length((vL.xy-vec2(0.162,0.134))*vec2(1.15,2.3))+j)*cut(0.16,q.z));
    } else {
      // Split blaze, three tapered forehead stripes and two swept cheeks.
      float ridge = min(q.x+0.017,q.x-0.128+0.18*q.y);
      float bars = min(abs(ridge),q.x);
      float brow = cut(0.,0.027+0.12*(q.y-0.20)-bars+j*0.6)*cut(0.,q.y-0.115+j);
      float cheek = abs(abs(q.y+0.042-0.32*(q.x-0.25))-0.043);
      base = mix(honey,rust,max(brow,cut(0.,0.015-cheek+j)*cut(0.21,q.x+j)));
      float bib = max(-q.y-0.076+0.18*q.x,0.037-q.x-q.y*0.62);
      base = mix(base,cream,cut(0.,bib+j)*cut(0.045,q.z));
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
      float open = dog ? uLids.y : uLids.x;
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
    base = dog ? cocoa : mix(honey,mix(rgb(0xb45250),rgb(0xf68b77),cut(0.23,vUv.y)),inner);
  } else if (part < 2.5) {
    base = dog ? rgb(0x281928) : rgb(0xd06861);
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
      float stripe = abs(fract(t*4.6 + 0.21*h + 0.05*sin(t*15.+6.*h) + j*0.45)-0.5);
      base = dog ? mix(cream,saddle,cut(0.,h+0.25-t+0.22*sin(11.*t)+j))
                 : mix(honey,rust,cut(0.,0.10+0.14*h-stripe+j*0.3)*cut(-0.28,h+j)*cut(0.11,t));
      base = mix(base,cream,cut(0.,-0.58-h+j));
    } else if (run < 3.5) {
      base = mix(base,cream,run == 2. ? cut(0.56,t+j) : 1.);
    } else {
      base = dog ? saddle : mix(honey,rust,cut(0.53,fract(t*5.2+j)));
      base = mix(base,cream,cut(0.82,t+j*0.42));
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
