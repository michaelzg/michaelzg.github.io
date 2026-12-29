// Golden Brown. UV on the slice runs from centre to crust, and down into each air cell.
uniform float uPart, uSeed, uBoard, uMelt, uOpacity;
uniform vec3 uToast, uSpread;
uniform vec4 uFirst, uSecond, uThird, uBlade;
uniform sampler2D uPaint;
in vec3 vW, vN, vL;
in vec2 vUv;

// Distance to the track actually travelled by the knife. The tip deposits
// more butter than the heel. A little rolls up at each change of direction.
float scrape(vec2 q, vec4 path, float amount){
    vec2 d = path.zw - path.xy;
    float t = clamp(dot(q - path.xy,d)/max(0.00001,dot(d,d)),0.,1.);
    vec2 off = q - path.xy - t*d;
    return (0.137 - 0.046*t + 0.029*cos(7.1*t) + 0.023*uMelt)*amount - length(off);
}

vec3 crumb(vec3 n, vec3 eye, float fire, float moon){
    vec2 q = vL.xz;
    float s = uSeed + 2.1*sign(vL.y);
    float oven = snoise(vec3(q*4.2,s)), fleck = snoise(vec3(q*16.,s));
    float flake = snoise(vec3(q*48.,s));
    float tooth = texture(uPaint, q*1.47).b - 0.5;
    float rim = vUv.x + 0.022*fleck + 0.022*oven;
    float pocket = vUv.y;
    float edge = smoothstep(0.67,0.99,rim);
    float top = smoothstep(-0.08,0.075,vL.y);
    float heat = mix(uToast.y,uToast.x,top);
    // Heat falls off from the fingertips. The cooler edge catches up when
    // the last flame reaches out. Raised ridges go golden first.
    float hot = 1. - smoothstep(0.,0.91,length(q - vec2(0.03,0.)));
    float corner = 1. - smoothstep(0.,0.51,length(q - vec2(0.40,0.22)));
    float high = clamp((abs(vL.y)-0.123)*56.,-0.8,0.45);
    float roast = heat*(0.73 + 0.24*hot + 0.20*edge + 0.18*oven + 0.087*fleck + 0.24*high)
                + (1.-top)*uToast.z*0.23*corner;
    float textureMix = 0.10*flake + 0.08*fleck + 0.14*tooth;
    vec3 pale = mix(rgb(0xffefbf),rgb(0xf8ca80),smoothstep(0.0,0.45,roast));
    vec3 col = mix(pale,rgb(0xf5a544),smoothstep(0.27,0.78,roast));
    col = mix(col,rgb(0x983515),smoothstep(0.72,1.20,roast + textureMix));
    col = mix(col,rgb(0x5c1218),smoothstep(1.06,1.29,roast+textureMix)*0.75);
    col *= 1. + textureMix;
    col += vec3(0.16,0.085,0.027)*cut(0.53,flake+0.32*fleck);

    // Fine crumb, shadows in the pits and the raked upper lip of each hole.
    vec2 cellUV = q + 0.018*vec2(fleck,flake);
    vec4 pore = cell(cellUV,14.1,s,0.07,0.33);
    float px = max(0.001,fwidth(q.x)*0.65);
    float dotInk = disc(pore.x,px);
    col *= 1. - 0.31*dotInk - 0.23*cut(0.49,pocket) - 0.28*pocket;
    col += vec3(0.18,0.10,0.044)*loop(pore.x-0.004,0.003,px)*cut(0.,pore.w);
    col *= 1. - 0.23*cut(0.20,pocket)*(1. - cut(0.53,pocket));
    col = mix(col, mix(rgb(0x964d21),rgb(0x732211),heat), smoothstep(0.26,0.91,pocket)*0.59);

    // A torn golden seam, a russet crust and patches of flour.
    float band = snoise(vL*vec3(7.,27.,8.));
    vec3 crust = mix(rgb(0x9c3517),rgb(0xdd7021),smoothstep(-0.53,0.54,band + 0.25*oven));
    crust = mix(crust,rgb(0x611921),cut(0.55,-band+0.41*oven + 0.26*heat)*0.8);
    crust += vec3(0.26,0.13,0.026)*cut(0.45,band+0.25*fleck);
    float sugar = snoise(vL*54.)*0.48 + 0.71*snoise(vL*12.) + 0.12*band;
    crust = mix(crust,rgb(0xffe1a4),cut(0.54,sugar)*0.64);
    crust *= 1. - 0.22*smoothstep(0.077,0.13,abs(vL.y));
    col = mix(col,rgb(0xe78c24),cut(0.881,rim));
    col = mix(col,crust,cut(0.919,rim));

    float light = 0.70 + 0.23*moon + fire*0.36 + textureMix*0.39;
    col *= light;
    col += vec3(0.12,0.042,0.01)*fire;
    col *= 1. - 0.32*smoothstep(0.012,0.079,-vL.y)*uBoard;
    if (top > 0.55 && uSpread.x > 0.){
        float swath = max(max(scrape(q,uFirst,uSpread.x),scrape(q,uSecond,uSpread.y)),scrape(q,uThird,uSpread.z));
        float comb = snoise(vec3(q.x*6.,(q.y - 0.16*q.x - 0.09*q.x*q.x)*39.,s));
        float marrow = snoise(vec3(q*10.,s));
        float d = swath + 0.043*marrow + 0.022*comb + 0.012*flake + 0.063*pocket;
        float wet = smoothstep(-0.032,0.014,d)*(1. - edge)*uSpread.x;
        wet *= 1. - smoothstep(0.56,0.96,pocket)*smoothstep(-0.38,0.13,marrow)*0.65;
        // Clear, honey-coloured melted butter runs down the walls of the
        // holes first. An opaque curl remains on the ridges a little longer.
        float pool = smoothstep(0.08,0.69,max(pocket,dotInk*0.81));
        float liquid = clamp(uMelt + 0.62*pool + 0.17*comb,0.,1.);
        float body = smoothstep(0.005,0.102,d + 0.035*comb);
        float opaque = clamp(0.96 - 0.78*liquid + 0.16*comb - 0.24*marrow,0.04,1.);
        vec3 fat = mix(col*vec3(1.19,0.88,0.49),rgb(0xffd650),0.35 + 0.44*pool);
        fat = mix(fat,rgb(0xfff4a4),opaque*body);
        float glaze = cut(0.58,comb + 0.19*fleck + 0.11*dot(n,eye));
        float lustre = pow(max(0.,dot(n,normalize(eye+uKeyDir))),11.);
        float shine = glaze*(0.23 + 0.53*lustre)
                    + hair(d,0.018,0.005)*cut(0.21,marrow)*0.47
                    + pool*cut(0.25,flake+0.16*comb)*0.48;
        fat += vec3(0.68,0.56,0.39)*shine;
        col = mix(col,fat,wet);
        col *= 1. - 0.066*smoothstep(-0.051,0.,d)*(1.-wet)*uSpread.x;
    }
    // Soft blade contact below the harder cast shadow.
    float knife = 1. - smoothstep(0.12,0.47,distance(vW,uBlade.xyz));
    return col * (1. - uBlade.w*knife*0.31);
}

vec3 timber(float grain, float moon, float fire){
    vec3 p = vL * vec3(2.,11.,15.);
    float k = snoise(p*0.44);
    float lines = sin(5.*p.z + k*4. + 27.*vL.y + 1.3*grain);
    vec3 wood = mix(rgb(0xa34622),rgb(0xe18a46),0.46 + 0.24*k + 0.16*grain);
    wood *= 1. - 0.33*cut(0.75,lines) - 0.18*cut(0.56,k);
    wood += vec3(0.11,0.06,0.019)*cut(0.92,-lines);
    if (uPart < 1.5) {
        // The rounded rim uses the same corner centres as the slab.
        vec2 q = abs(vL.xz - vec2(0.0535,-0.028)) - vec2(0.8175,0.630);
        float edge = 0.166 - (length(max(q,0.)) + min(max(q.x,q.y),0.));
        float top = smoothstep(-0.022,-0.003,vL.y);
        float bevel = hair(vL.y,-0.012,0.008);
        float groove = hair(edge,0.082,0.009);
        vec2 cutFace = vL.xz + vec2(0.01,0.047);
        vec2 radius = vec2(0.733,0.555)*vec2(1.+0.032*uSeed,1.-0.066*uSeed);
        vec2 footprint = pow(abs(cutFace/radius),vec2(3.4));
        // The utensil tray reuses the board below the level of the fire.
        float held = step(0.,vW.y);
        float contact = (1.-smoothstep(0.77,1.86,footprint.x + footprint.y))*uBoard*held;
        float thumb = (1.-smoothstep(0.04,0.19,length(vL.xz - vec2(0.805,0.701))))*held;
        wood *= mix(vec3(0.55,0.43,0.38),vec3(1.08,1.06,1.),top);
        wood += vec3(0.19,0.083,0.022) * (bevel + 0.53*hair(edge,0.066,0.006));
        wood *= (1.-0.46*groove)*(1.-0.68*contact)*(1.-0.53*thumb);
    } else {
        wood *= vec3(0.72,0.47,0.43);
    }
    return wood * (0.27 + 0.48*moon + 0.38*fire);
}

void main(){
    vec3 n = normalize(vN), eye = normalize(uCam - vW);
    vec3 fireDir = uFirePos - vW;
    float falloff = 1. - smoothstep(1.,5.44,length(fireDir));
    vec3 l = normalize(fireDir);
    float grain = texture(uPaint, vL.xz*vec2(0.46,1.04) + vL.y*0.23).g - 0.5;
    float fire = falloff*(0.16 + 0.84*max(dot(n,l),0.))*uFire + 0.34*handLight(vW);
    float moon = castShadow(vW,n)*walkShadow(vW,n)*smoothstep(0.07,0.36,dot(n,uKeyDir)+0.09*grain);
    vec3 col;
    if (uPart < 0.5){
        col = crumb(n,eye,fire,moon);
    } else if (uPart > 3.5) {
        col = mix(rgb(0xf09b27),rgb(0xffdb5e),cut(-0.2,dot(n,uKeyDir)));
        col = mix(col,rgb(0xfff7ad),cut(0.36,dot(n,uKeyDir)+0.36*fire));
        col += vec3(0.39,0.27,0.12)*cut(0.92,dot(n,normalize(eye+uKeyDir)));
        col *= 0.77 + 0.23*smoothstep(0.,0.048,vL.y);
    } else if (uPart < 1.5 || vUv.x < 0.5) {
        col = timber(grain,moon,fire);
    } else {
        bool brass = vUv.x < 1.5;
        float facing = dot(n,eye);
        vec3 silver = mix(rgb(0x454356),rgb(0xb2b2c1),cut(0.37,dot(n,uKeyDir)));
        silver = mix(silver, rgb(0xe6e9ff),cut(0.79,dot(n,uKeyDir) + 0.065*grain));
        col = mix(silver, rgb(0xffab52),cut(0.33,fire + 0.26*(1.-facing)));
        col += vec3(0.64,0.53,0.32)*max(cut(0.955,dot(n,normalize(eye+l))),cut(0.64,fire));
        if (uPart > 2.5 && !brass) {
            float band = vL.x - 1.42*vL.z + 0.041*grain;
            vec3 cool = mix(rgb(0x7c7693),rgb(0xb7bbd5),smoothstep(-0.24,0.31,band));
            vec3 warm = mix(rgb(0xffb067),rgb(0xffedc2),smoothstep(-0.17,0.14,band+0.09));
            col = mix(cool,warm,cut(-0.016,0.61*vL.x + vL.z + 0.02*grain));
            col += vec3(0.31,0.28,0.22)*(hair(band,0.15,0.047)+hair(band,0.225,0.014));
            col *= 0.63 + 0.37*moon;
        }
        if (brass) col *= vec3(1.52,0.73,0.26);
        col += vec3(0.23,0.19,0.17)*cut(0.87,1. - facing);
    }
    o = vec4(col,uOpacity);
    oG = vec4(0.);
}
