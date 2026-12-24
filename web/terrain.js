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
float height(vec2 p) {
    vec3 land = sampleMap(p);
    return land.g==0. ? -min(3.2,land.b*220.) : land.r*18.;
}
// Heights blend bilinearly between texels, so close-ups stay smooth.
float relief(vec2 p) {
    vec2 b = floor(p), f = p-b;
    return mix(mix(height(b),height(b+vec2(1,0)),f.x),mix(height(b+vec2(0,1)),height(b+1.),f.x),f.y);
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
uniform float lift; // relief kept at the screen height of a middle zoom
out vec3 pos;
void main(){
    vec2 p = grid.xy + grid.z*vec2(gl_VertexID%columns,gl_VertexID/columns);
    float h = relief(p);
    if (local) h = 2.7*noise(p*.035)+4.*noise(p*.011);
    pos = vec3(p.x,h,p.y);
    gl_Position = project(world(vec3(p.x,h*lift,p.y)));
}`;

export const groundFragment = `#version 300 es
precision highp float;
${camera}
${surface}
uniform vec3 palette[112];
uniform bool natural;
in vec3 pos;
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
    vec2 p = pos.xz;
    // Close up, the slope of the blended heights replaces the facets of the grid.
    float close = local ? 0. : smoothstep(4.,9.,frame.z);
    if(close > 0.) {
        vec2 e = vec2(.5,0.);
        vec3 field = normalize(vec3(relief(p-e.xy)-relief(p+e.xy),1.,relief(p-e.yx)-relief(p+e.yx)));
        normal = normalize(mix(normal,field,close));
    }
    // Of the four texels around p, the province holding most of the bilinear weight wins, so
    // borders and coasts trace smooth curves however close the camera comes.
    vec2 b = floor(p), f = p-b;
    vec3 texel[4] = vec3[4](sampleMap(b),sampleMap(b+vec2(1,0)),sampleMap(b+vec2(0,1)),sampleMap(b+1.));
    float weight[4] = float[4]((1.-f.x)*(1.-f.y),f.x*(1.-f.y),(1.-f.x)*f.y,f.x*f.y);
    vec3 data = texel[0];
    float most = -1.;
    for(int i=0;i<4;i++){
        float sum = 0., paper = 0.;
        for(int j=0;j<4;j++) if(texel[j].g==texel[i].g) {sum += weight[j]; paper += weight[j]*texel[j].b;}
        // Grain and soundings blend within the winning province only.
        if(sum>most){most=sum;data=vec3(texel[i].rg,paper/sum);}
    }
    // The paper grain keeps to a few screen pixels at every zoom.
    float grain = random2d(floor(p*2.*exp2(floor(log2(max(1.,frame.z*.25))))))-.5;
    float diffuse = max(0.,dot(normal,vec3(-.58,.72,-.38)));
    vec3 rgb;
    if(local) {
        float grass = noise(p*.041)*.17+noise(p*.014)*.26+noise(p*.004)*.57;
        rgb = mix(vec3(.245,.408,.27),vec3(.64,.742,.435),grass);
        rgb *= .69+.43*diffuse+.065*grain;
    } else if(data.g == 0.) {
        // Interpolate the sea floor separately from the discrete province IDs.
        float depth = texture(atlas,(p+vec2(1000.5,850.5))/vec2(2000.,1700.)).b;
        rgb = sea(p, data.b < .04 ? data.b : depth);
    } else {
        int id = int(data.g*255.+.5);
        vec3 base = palette[clamp(id,0,111)];
        float ridge = smoothstep(2.,11.,pos.y);
        float mottling = noise(p*.075);
        vec3 soil = mix(vec3(.40,.58,.32),vec3(.98,.82,.47),mottling);
        if(natural) {
            float forest = smoothstep(.12,.85,noise(p*.023)+pos.y*.028);
            base = mix(vec3(.78,.76,.44),vec3(.18,.44,.28),forest);
            base += (mottling-.5)*vec3(.15,.16,.054);
            if(id==1) base*=.69;
        }
        else if(id==1) base = vec3(.23,.35,.36);
        else base = mix(base, soil, .12 + .14*mottling);
        base = mix(base,vec3(.38,.47,.48),.17);
        base = mix(base,vec3(.83,.82,.69),ridge*(natural ? .94 : .45));
        base = mix(base,vec3(.96,.99,1.),smoothstep(8.5,13.,pos.y));
        float clouds = smoothstep(.44,.9,noise(p*.011+vec2(.023,.011)*time));
        float shade = .62+.50*diffuse+grain*.055+(data.b-.5)*.18-.078*clouds;
        rgb = base*shade + vec3(.01,.025,.052)*(1.-diffuse);
        if (pos.y < -.2) rgb *= .76;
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
    const {w,h,zoom,pitch,c,s,left,top,local,lift} = view;
    const dx=w/zoom, dy=h/(zoom*pitch), cx=left+dx/2, cy=top/pitch+dy/2;
    const width=Math.abs(dx*c)+Math.abs(dy*s)+80;
    const height=Math.abs(dx*s)+Math.abs(dy*c)+80;
    // Close up the grid divides texels in halves or quarters, so vertices stay on a nested grid.
    const ideal=Math.sqrt(width*height/120000);
    const spacing=local ? 16 : ideal>=1 ? Math.ceil(ideal) : Math.max(.25,2**Math.ceil(Math.log2(ideal)));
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
    gl.uniform1f(shader.lift,lift);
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
  return result;
}
