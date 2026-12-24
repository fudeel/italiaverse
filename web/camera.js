// Shaders and helpers shared by the ground, the models and the effects.
// The camera looks along -Z. World X/Z are the game's east/south axes. View space
// is in CSS pixels on the ground plane, so the SVG hit paths share this projection.
export const SEA=-.5;

export const camera=`
uniform vec2 viewport;
uniform vec2 slope;      // sin and cos of elevation
uniform vec2 turn;       // cos and sin of bearing
uniform vec3 frame;      // projected top left and zoom
uniform float time;
const float SEA=${SEA.toFixed(1)};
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

export const noise=`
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

// Shadows are cast obliquely onto the visible ground. The map covers exactly the
// ground on screen, and stores the height of whatever the sun meets first.
export const light=`
uniform vec3 sun;        // towards the light, in view space
uniform vec3 sunlight;
uniform vec3 skylight;
uniform float night;
uniform vec4 reach;      // ground size on screen, margin and tallest caster in pixels
uniform highp sampler2DShadow shade;
vec4 umbra(vec3 p) {
    vec2 uv = (p.xz - sun.xz*p.y/sun.y + reach.z)/(reach.xy + 2.*reach.z);
    return vec4(uv*2.-1., .7 - 1.6*p.y/reach.w, 1.);
}
float sunlit(vec3 p, vec3 n) {
    vec3 at = umbra(p + n*1.6).xyz*.5+.5;
    if(any(lessThan(at.xy,vec2(0.))) || any(greaterThan(at.xy,vec2(1.)))) return 1.;
    at.z -= 1.4/reach.w;
    vec2 texel = 1.25/vec2(textureSize(shade,0));
    float sum = texture(shade,at)*2.;
    for(int i=0;i<4;i++) {
        vec2 side = vec2(i<2 ? -1. : 1., i%2==0 ? -1. : 1.);
        sum += texture(shade,vec3(at.xy+side*texel,at.z));
    }
    return sum/6.;
}
// Colors are squared for lighting and returned to display values at the end.
vec3 illuminate(vec3 paint, vec3 n, float open) {
    vec3 glow = skylight*(.70+.30*n.y) + sunlight*(max(0.,dot(n,sun))*open + .045);
    vec3 c = paint*paint*glow;
    c = c*(1.+c*.12)/(1.+c*.34);
    float grey = dot(c,vec3(.3,.55,.15));
    return sqrt(max(vec3(0.),mix(vec3(grey),c,1.10)));
}`;

// Land out of the player's sight in the Region view: 1 in the dark, 0 in sight. Rust draws
// it as SVG, and `territory` turns that into a texture over the same box as the owners.
export const veil=`
uniform sampler2D veil;
uniform vec4 veilFrame;
float dark(vec2 p) { return texture(veil,(p-veilFrame.xy)/veilFrame.zw).r; }
vec3 gloomy(vec3 rgb, float shade) {
    float grey = dot(rgb,vec3(.30,.55,.15));
    return mix(rgb,mix(vec3(grey),rgb,1.3)*vec3(.40,.42,.48),shade);
}`;

export function program(gl,vert,frag) {
  const id=gl.createProgram();
  for(const [type,source] of [[gl.VERTEX_SHADER,vert],[gl.FRAGMENT_SHADER,frag]]) {
    const shader=gl.createShader(type);
    gl.shaderSource(shader,"#version 300 es\nprecision highp float;\n"+source);
    gl.compileShader(shader);
    if(!gl.getShaderParameter(shader,gl.COMPILE_STATUS))throw Error(gl.getShaderInfoLog(shader));
    gl.attachShader(id,shader);
    gl.deleteShader(shader);
  }
  gl.linkProgram(id);
  if(!gl.getProgramParameter(id,gl.LINK_STATUS))throw Error(gl.getProgramInfoLog(id));
  const result={id};
  for(let i=0;i<gl.getProgramParameter(id,gl.ACTIVE_UNIFORMS);i++){
    const name=gl.getActiveUniform(id,i).name;
    result[name.split("[")[0]]=gl.getUniformLocation(id,name);
  }
  return result;
}

// Set a run of attributes: [location, count, type, normalized] from one buffer.
export function layout(gl,stride,offset,divisor,fields) {
  for(const [location,count,type=gl.FLOAT,normalized=false] of fields) {
    gl.enableVertexAttribArray(location);
    gl.vertexAttribPointer(location,count,type,normalized,stride,offset);
    gl.vertexAttribDivisor(location,divisor);
    offset+=count*(type===gl.FLOAT?4:type===gl.SHORT?2:1);
  }
}

export function hash(a,b=0) {
  let h=Math.imul(a|0,374761393)+Math.imul(b|0,668265263)|0;
  h=Math.imul(h^h>>>13,1274126177);
  return ((h^h>>>16)>>>0)/4294967296;
}
export function smooth(a,b,x) {
  const t=Math.max(0,Math.min(1,(x-a)/(b-a)));
  return t*t*(3-2*t);
}
export function value(x,z) {
  const i=Math.floor(x),j=Math.floor(z),u=smooth(0,1,x-i),v=smooth(0,1,z-j);
  return (hash(i,j)*(1-u)+hash(i+1,j)*u)*(1-v)+(hash(i,j+1)*(1-u)+hash(i+1,j+1)*u)*v;
}
