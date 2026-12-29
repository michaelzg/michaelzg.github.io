// Pepper. The eyes follow the two convex facial discs. Feather UVs run
// from shaft to edge on x and shoulder to tip on y, in bands four apart.
uniform float uPart, uLids, uDusk, uDry;
uniform vec2 uLook;
uniform sampler2D uPaint;
in vec3 vW, vN, vL;
in vec2 vUv;

void main() {
  if (uDusk >= 1.) discard;
  vec3 n = normalize(vN), v = normalize(uCam-vW);
  vec3 L = uFirePos + vec3(0.,0.54,0.) - vW;
  float d = length(L);
  L /= d;
  vec3 q = vec3(abs(vL.x),vL.yz);
  vec2 lay = vL.xy + 0.43*vL.z;
  if (uPart > 2.5) lay = vL.xz;
  float stroke = texture(uPaint,lay*1.28).r - 0.5;
  float fine = texture(uPaint,lay*vec2(2.7,2.1)+0.32).r - 0.5;
  float j = (stroke + fine*0.56)*0.044;
  vec3 cream = rgb(0xffecc8);
  vec3 wheat = rgb(0xf2b875);
  vec3 copper = rgb(0xbf6637);
  vec3 husk = rgb(0x8e462f);
  vec3 bark = rgb(0x512636);
  vec3 base = mix(husk,copper,cut(0.085,stroke)*0.52);
  float ink = 0., eye = 0., down = 1., gloss = 0.;

  if (uPart < 0.5) {
    // Small pale dashes among the darker crown feathers.
    vec2 dash = vec2(atan(q.x,q.z)*3.82, atan(q.y,length(q.xz))*3.62 + 0.58*q.z);
    dash.x += 0.5*mod(floor(dash.y),2.);
    float fleck = length((fract(dash)-0.5)*vec2(1.6,1.));
    base = mix(base,wheat,0.87*(1.-cut(0.21,fleck+j))*smoothstep(0.15,0.30,length(q.xz)));
    if (vUv.x > 2.) {
      float stripe = abs(vUv.x-4.+0.38-0.41*vUv.y);
      base = mix(bark,copper,cut(0.26,stripe+j));
      base = mix(base,wheat,1.-cut(0.13,stripe+j));
    } else if (q.z > 0.1) {
      // Two heart-shaped rims meet in a point between the eyes.
      vec2 disc = q.xy - vec2(0.246,-0.041);
      float radius = length(disc*vec2(1.,0.97))+j;
      float front = cut(0.16,q.z);
      base = mix(base,bark,front*(1.-cut(0.328,radius)));
      base = mix(base,wheat,front*(1.-cut(0.294,radius)));
      base = mix(base,cream,front*(1.-cut(0.265,radius)));
      float brow = q.y - 0.128 - 0.45*q.x + 0.35*q.x*q.x;
      base = mix(base,cream,front*cut(0.,0.079-abs(brow)+j-0.29*q.x*q.x));
      vec2 cheek = q.xy-vec2(0.356,-0.191);
      cheek.y -= 0.38*cheek.x;
      base = mix(base,rgb(0xff9667),0.75*(1.-cut(0.09,length(cheek*vec2(1.,2.6))+j)));

      vec2 e = (q.xy - vec2(0.242,-0.006)) / 0.175;
      // The lower lid rounds up when he's warm. Leave a single curved
      // brush stroke on the cream cheek when the eyes are shut.
      float arch = 0.016-0.34*e.x*e.x;
      float upper = mix(arch,1.03-0.44*e.x*e.x,uLids);
      float lower = mix(arch,-1.02+0.44*e.x*e.x,uLids);
      float rim = min(1.-length(e),min(upper-e.y,e.y-lower));
      eye = cut(0.,rim)*smoothstep(0.,0.15,uLids);
      e.x *= sign(vL.x);
      vec2 gaze = e-0.218*uLook;
      float r = length(gaze);
      vec3 iris = mix(rgb(0xb44b17),rgb(0xffab23),cut(-0.13,-e.y));
      iris = mix(iris,rgb(0xffea67),cut(0.55,-e.y));
      iris = mix(rgb(0x1a0d1e),iris,cut(0.657,r));
      float spark = min(length(gaze-vec2(-0.26,0.314))-0.205,length(gaze-vec2(0.31,-0.235))-0.085);
      iris = mix(iris,rgb(0xfffbec),1.-cut(0.,spark));
      base = mix(base,iris,eye);
      float lash = hair(e.y,upper,0.104)*(1.-cut(0.93,length(e*vec2(1.,uLids))));
      ink = max(hair(rim,0.,0.086)*uLids,lash);
    }
  } else if (uPart < 1.5 || uPart > 3.5) {
    base = mix(rgb(0xe16927),rgb(0xffc247),cut(0.,0.61-vUv.y));
    if (uPart > 3.5) base = mix(base,bark,cut(0.846,vUv.y));
    down = 0.;
    gloss = 0.86;
  } else if (uPart < 2.5 && vUv.x < 2.) {
    // Staggered, downward pointing chevrons on a soft cream bib.
    float bib = cut(0.,q.z-0.22+0.14*q.y+j);
    vec2 p = vec2(q.x*4.95,(q.y+0.05)*5.6-0.56*q.x);
    p.x += 0.5*mod(floor(p.y),2.);
    float wing = abs(fract(p.x)-0.5);
    float bar = 0.155-abs(fract(p.y)-0.35-wing*wing*1.17)-wing*wing*1.12;
    base = mix(base,mix(cream,copper,cut(0.,bar+j)*0.83),bib);
  } else if (vUv.x > 2.) {
    // The long flight feathers and tail have bars and honey-coloured
    // tips. Each smaller covert ends in a pale teardrop.
    float shortRow = step(6.,vUv.x);
    float shaft = abs(vUv.x-4.-4.*shortRow);
    float tip = vUv.y+0.103*shaft+j;
    float band = abs(fract(tip*3.)-0.5);
    base = mix(bark,husk,cut(0.18,band));
    base = mix(base,copper,shortRow);
    base = mix(base,wheat,cut(0.92,tip-0.23*shortRow*shaft));
    base = mix(base,bark,0.76*cut(0.905,shaft));
  } else {
    // Smaller mottled feathers around the leading edge of the wing.
    vec2 p = vec2(q.z*5.2,q.x*5.6);
    p.x += 0.5*mod(floor(p.y),2.);
    float fleck = length((fract(p)-0.5)*vec2(1.6,1.));
    base = mix(base,wheat,0.66*(1.-cut(0.235,fleck+j)));
  }

  // Soaked down darkens to a cool umber and catches small silver glints.
  float fur = down*(1.-eye);
  float wet = (1.-uDry)*fur;
  base *= 1. + (cut(0.21,-fine)*0.12-cut(0.21,fine)*0.16)*fur;
  base *= mix(vec3(1.),vec3(0.51,0.63,0.89),wet);
  float key = cut(0.34,dot(n,uKeyDir)+0.12*stroke)*walkShadow(vW,n)*castShadow(vW,n);
  vec3 col = base*mix(vec3(0.14,0.12,0.21),vec3(0.36,0.33,0.48),key);
  float reach = clamp(1.60-d/4.5,0.,1.);
  float g = reach*(0.165+0.86*max(dot(n,L),0.))*uFire + 0.54*handLight(vW) + 0.09*stroke;
  col = daylight(warmed(col,base,g),base,key);
  col = mix(col,base*vec3(1.,0.96,0.89),eye);
  col = mix(col,rgb(0x1d0c1d),ink);
  float glint = cut(0.952,dot(n,normalize(L+v))+stroke*0.13);
  col = mix(col,rgb(0xffdb8a),glint*gloss*reach);
  col = mix(col,rgb(0xcee5ff),0.66*wet*cut(0.24,fine)*cut(0.5,n.y));
  float rim = cut(0.64,1.-max(dot(n,v),0.)+0.12*stroke)*smoothstep(0.,0.48,dot(n,L));
  col = mix(col,rgb(0xffa953)*uFire,0.71*rim*reach*(1.-eye));
  o = fadeGuest(col,uDusk);
  oG = vec4(0.);
}
