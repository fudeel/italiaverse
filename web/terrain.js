// The camera looks along -Z. World X/Z are the game's east/south axes.
// All clipping uses CSS pixels so the SVG hit paths share this projection.
export const camera = `
uniform vec2 viewport;
uniform vec2 slope;      // sin and cos of elevation
uniform vec2 turn;       // cos and sin of bearing
uniform vec3 frame;      // projected top left and zoom
uniform bool local;
uniform float time;
uniform float night;
uniform float relief;    // share of the terrain height drawn: hills flatten as the camera closes in
uniform sampler2D veil;  // R: land of the player and allies, G: in sight
uniform float veiling;   // how dark the fog of war is
vec2 rotateXZ(vec2 p, vec2 t) {
    return mat2(t.x,t.y,-t.y,t.x)*p;
}
vec4 project(vec3 p) {
    vec2 px = vec2(p.x, p.z*slope.x - p.y*slope.y);
    float depth = dot(p.zy, slope.yx);
    return vec4((px / viewport - .5)*vec2(2.,-2.), -depth/16384., 1.);
}
vec3 world(vec3 p) {
    vec2 d = rotateXZ(p.xz, turn) - frame.xy/vec2(1., slope.x);
    return vec3(d.x, p.y, d.y)*frame.z;
}
// The map point under a point in view space.
vec2 ground(vec3 v) {
    vec2 r = v.xz/frame.z + frame.xy/vec2(1., slope.x);
    return rotateXZ(r, vec2(turn.x, -turn.y));
}
// 0 where the player sees, 1 deep in the fog of war.
float fogAt(vec2 p) {
    vec2 v = textureLod(veil, (p+vec2(1000.,850.))/vec2(2000.,1700.), 0.).rg;
    return (1.-smoothstep(.1,.9,max(v.r,v.g)))*veiling;
}`;

const surface = `
uniform highp sampler2D atlas;
vec3 sampleMap(vec2 p) {
    if (any(greaterThanEqual(abs(p),vec2(999.,849.)))) return vec3(0.,0.,1.);
    return texelFetch(atlas, ivec2(floor(p+.5))+ivec2(1000,850), 0).rgb;
}
float random2d(vec2 p) {
    vec3 a = fract(p.xyx*vec3(.1031,.1030,.0973));
    a += dot(a,a.yzx+33.33);
    return fract((a.x+a.y)*a.z);
}
float noise(vec2 p) {
    vec2 i = floor(p), f = fract(p);
    f = f*f*(3.-2.*f);
    return mix(mix(random2d(i),random2d(i+vec2(1,0)),f.x),
               mix(random2d(i+vec2(0,1)),random2d(i+1.),f.x),f.y);
}`;

export const groundVertex = `#version 300 es
precision highp float;
${camera}
${surface}
uniform vec3 grid; // first corner and spacing of a camera-sized patch
uniform int columns;
out vec3 pos;
out vec3 smoothNormal;
float height(vec2 p) {
    vec3 land = sampleMap(p);
    return land.g==0. ? -min(3.2,land.b*220.) : land.r*18.;
}
void main(){
    vec2 p = grid.xy + grid.z*vec2(gl_VertexID%columns,gl_VertexID/columns);
    float h = height(p);
    if (local) h = 2.7*noise(p*.035)+4.*noise(p*.011);
    pos = vec3(p.x,h,p.y);
    // Close up, light follows the slope between squares rather than each triangle.
    float d = grid.z;
    smoothNormal = vec3(height(p-vec2(d,0.))-height(p+vec2(d,0.)), 2.*d,
                        height(p-vec2(0.,d))-height(p+vec2(0.,d)));
    gl_Position = project(world(vec3(p.x, local ? h : h*relief, p.y)));
}`;

export const groundFragment = `#version 300 es
precision highp float;
${camera}
${surface}
uniform vec3 palette[112];
uniform bool natural;
uniform float cells;     // strength of the build grid, one line per map unit
in vec3 pos;
in vec3 smoothNormal;
out vec4 color;

vec3 sea(vec2 p,float d) {
    // Layered wind ripples, inshore breakers and a narrow sun reflection.
    vec2 uv = rotateXZ(p,turn)*vec2(.11,.54);
    float swell = noise(uv*.38 + vec2(-time*.22,time*.16));
    float wave = noise(uv+vec2(time*.31,swell*2.+time*.35));
    float shimmer = noise(uv*2.35-vec2(time*.52,time*.29));
    vec3 deep = vec3(.042,.195,.305);
    vec3 shoal = vec3(.065,.52,.57);
    vec3 water = mix(deep,shoal,exp(-d*5.));
    water += (swell-.5)*vec3(.025,.065,.09);
    water += (wave-.5)*vec3(.015,.038,.045);
    float glint = smoothstep(.76,.97,.56*wave+.44*shimmer);
    float foam = 1.-smoothstep(.0,.055,abs(d+.02*wave-.035-.012*sin(time*1.6+swell*6.)));
    return water+vec3(.71,.95,1.)*(glint*.34+foam*.135);
}
void main() {
    vec3 normal = normalize(cross(dFdx(pos),dFdy(pos)));
    if(normal.y < 0.) normal *= -1.;
    float close = local ? 0. : smoothstep(4.,12.,frame.z);
    normal = normalize(mix(normal, normalize(smoothNormal), local ? 0. : smoothstep(3.,8.,frame.z)));
    vec2 p = pos.xz;
    vec3 data = sampleMap(p);
    bool water = data.g == 0.;
    if (!local && frame.z > 6.) {
        // Close up, the shore follows the slope between squares instead of their edges.
        bool below = pos.y < -.002;
        if (water && !below) {
            for (int k = 0; k < 4; k++) {
                vec3 side = sampleMap(p + vec2(k==0 ? 1. : k==1 ? -1. : 0., k==2 ? 1. : k==3 ? -1. : 0.));
                if (side.g > 0.) { data = side; break; }
            }
            water = data.g == 0.;
        } else if (!water && below) water = true;
    }
    float grain = random2d(floor(p*2.))-.5;
    float diffuse = max(0.,dot(normal,vec3(-.58,.72,-.38)));
    vec3 rgb;
    if(local) {
        float grass = noise(p*.041)*.17+noise(p*.014)*.26+noise(p*.004)*.57;
        rgb = mix(vec3(.245,.408,.27),vec3(.64,.742,.435),grass);
        rgb *= .69+.43*diffuse+.065*grain;
    } else if(water) {
        // Interpolate the sea floor separately from the discrete province IDs.
        float depth = texture(atlas,(p+vec2(1000.5,850.5))/vec2(2000.,1700.)).b;
        // Close up the shallows follow the interpolated depth, not the texture's squares.
        rgb = sea(p, data.g == 0. && frame.z <= 6. && data.b < .04 ? data.b : depth);
    } else {
        int id = int(data.g*255.+.5);
        vec3 base = palette[clamp(id,0,111)];
        float ridge = smoothstep(2.,11.,pos.y);
        float mottling = noise(p*.075);
        vec3 soil = mix(vec3(.40,.58,.32),vec3(.98,.82,.47),mottling);
        float forest = smoothstep(.12,.85,noise(p*.023)+pos.y*.028);
        vec3 wild = mix(vec3(.78,.76,.44),vec3(.18,.44,.28),forest);
        wild += (mottling-.5)*vec3(.15,.16,.054);
        // Close up, meadows, fields and copses break up the ground under the grid.
        float grass = noise(p*.31)*.5+noise(p*1.3)*.3+noise(p*4.7)*.2;
        float field = step(.62,noise(floor(p*.5)*.37+3.1));
        wild = mix(wild, mix(wild*vec3(.9,1.02,.82), vec3(.80,.72,.42), field*.55), close*grass);
        if(id==1) wild*=.69;
        if(natural) base = wild;
        else if(id==1) base = vec3(.23,.35,.36);
        else base = mix(mix(base, soil, .12 + .14*mottling), mix(wild, base, .3), close*.85);
        base = mix(base,vec3(.38,.47,.48),.17);
        base = mix(base,vec3(.83,.82,.69),ridge*(natural ? .94 : .45));
        base = mix(base,vec3(.96,.99,1.),smoothstep(8.5,13.,pos.y));
        float clouds = smoothstep(.44,.9,noise(p*.011+vec2(.023,.011)*time));
        float shade = .62+.50*diffuse+grain*.055+(data.b-.5)*.18-.078*clouds;
        rgb = base*shade + vec3(.01,.025,.052)*(1.-diffuse);
        if (pos.y < -.2) rgb *= .76;
        if (cells > 0. && !water) {
            vec2 edge = (.5-abs(fract(p)-.5))/fwidth(p);
            float line = 1.-smoothstep(.2,1.,min(edge.x,edge.y));
            float own = texture(veil,(p+vec2(1000.,850.))/vec2(2000.,1700.)).r;
            rgb = mix(rgb, vec3(.9,.97,1.), line*cells*(.16+.36*own));
        }
    }
    if (!local && veiling > 0.) {
        // Out of sight the land turns dark and grey under drifting mist.
        vec2 v = texture(veil,(p+vec2(1000.,850.))/vec2(2000.,1700.)).rg;
        float fogged = (1.-smoothstep(.1,.9,max(v.r,v.g)))*veiling*(water ? .35 : 1.);
        float mist = noise(p*.05+vec2(time*.018,-time*.011))*.65+noise(p*.17-vec2(time*.026,time*.009))*.35;
        float gray = dot(rgb,vec3(.3,.59,.11));
        vec3 dim = mix(vec3(gray),rgb,.3)*.42 + vec3(.12,.15,.19)*(.2+.6*mist);
        rgb = mix(rgb, dim, fogged*.9);
        rgb *= 1.-.08*veiling*(1.-v.r)*(1.-fogged)*(water ? 0. : 1.);
    }
    float haze = smoothstep(.60,1.,gl_FragCoord.y/viewport.y);
    rgb = mix(rgb, vec3(.40,.68,.78), .045*haze);
    color = vec4(rgb * mix(vec3(1.), vec3(.54,.65,.82), night),1.);
}`;

// The grid is anchored to world coordinates. Panning only changes the
// uniforms, and triangles retain exactly the same shape between frames.
export function patch(gl, shader) {
  const vao = gl.createVertexArray();
  gl.bindVertexArray(vao);
  const buffer = gl.createBuffer();
  gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER,buffer);
  let columns=0,rows=0;
  return view => {
    const {w,h,zoom,pitch,c,s,left,top,local} = view;
    const dx=w/zoom, dy=h/(zoom*pitch), cx=left+dx/2, cy=top/pitch+dy/2;
    const width=Math.abs(dx*c)+Math.abs(dy*s)+80;
    const height=Math.abs(dx*s)+Math.abs(dy*c)+80;
    const spacing=local ? 16 : Math.max(1,Math.ceil(Math.sqrt(width*height/120000)));
    const nx=Math.ceil(width/spacing)+3, ny=Math.ceil(height/spacing)+3;
    gl.bindVertexArray(vao);
    if (nx>columns || ny>rows || nx*ny<columns*rows/2) {
      columns=nx+12;
      rows=ny+12;
      const indices=new Uint32Array(6*(columns-1)*(rows-1));
      let n=0;
      for(let y=0;y<rows-1;y++) for(let x=0;x<columns-1;x++){
        const a=y*columns+x,b=a+columns;
        indices[n++]=a; indices[n++]=b; indices[n++]=a+1;
        indices[n++]=b; indices[n++]=b+1; indices[n++]=a+1;
      }
      gl.bufferData(gl.ELEMENT_ARRAY_BUFFER,indices,gl.STATIC_DRAW);
    }
    gl.uniform1i(shader.columns,columns);
    gl.uniform3f(shader.grid,
      Math.floor((cx*c+cy*s)/spacing-columns/2)*spacing,
      Math.floor((cy*c-cx*s)/spacing-rows/2)*spacing,spacing);
    gl.drawElements(gl.TRIANGLES,6*(columns-1)*(rows-1),gl.UNSIGNED_INT,0);
  };
}

// A fixed scatter keeps trees, vineyards and rooflines anchored when the
// player changes mode. Respect road clearances encoded in the elevation map.
export function scenery(image) {
  const canvas=document.createElement("canvas");
  canvas.width=image.width;
  canvas.height=image.height;
  const ctx=canvas.getContext("2d");
  ctx.drawImage(image,0,0);
  const data=ctx.getImageData(0,0,canvas.width,canvas.height).data;
  const result=[];
  let seed=18713;
  const next=()=>((seed=Math.imul(seed,1664525)+1013904223>>>0)/4294967296);
  for(let i=0;i<22200;i++){
    const x=Math.floor(next()*1040)-520,z=Math.floor(next()*1220)-560;
    const at=4*((z+850)*canvas.width+x+1000);
    const h=data[at]*18/255;
    if(data[at+1]<2||h<.34||h>8.5)continue;
    const rural=h<1.55 && next()<.28;
    const type=rural?(next()<.55?"hamlet":"crops"):"grove";
    result.push({type,x,z,h,angle:next()*1.7-.85,size:.56+next()*.54});
  }
  // Keep the landscape for the copses placed square by square close up.
  result.land=data;
  return result;
}
