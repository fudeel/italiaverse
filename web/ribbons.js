// Roads, rivers, frontiers and routes: flat strips laid over the ground. Their lines
// come from the same SVG paths the player points at.
import {camera,light,noise,veil,program,layout,hash} from "./camera.js";

export function polylines(d) {
  return (d||"").split("M").filter(Boolean).map(run=>{
    const n=run.match(/-?\d+(?:\.\d+)?(?:e-?\d+)?/g)?.map(Number)||[];
    const points=[];
    for(let i=0;i+1<n.length;i+=2)
      if(!points.length||Math.hypot(n[i]-points.at(-1)[0],n[i+1]-points.at(-1)[1])>.02)points.push([n[i],n[i+1]]);
    if(/Z\s*$/.test(run)&&points.length>2)points.push([...points[0]]);
    return points;
  }).filter(p=>p.length>1);
}
// Drop the small wiggles of a border and round its corners, for a broad and even line.
export function ease(points,slack) {
  const keep=new Set([0,points.length-1]),spans=[[0,points.length-1]];
  while(spans.length) {
    const [a,b]=spans.pop(),[x,z]=points[a],u=points[b][0]-x,v=points[b][1]-z,l=Math.hypot(u,v);
    let worst=slack,at=0;
    for(let i=a+1;i<b;i++) {
      const p=points[i][0]-x,q=points[i][1]-z,d=l>.01?Math.abs(p*v-q*u)/l:Math.hypot(p,q);
      if(d>worst){worst=d;at=i}
    }
    if(at){keep.add(at);spans.push([a,at],[at,b])}
  }
  let line=points.filter((_,i)=>keep.has(i));
  for(let n=0;n<2;n++)line=line.flatMap((p,i)=>{
    const q=line[i+1];
    if(!q)return [p];
    const at=f=>[p[0]+(q[0]-p[0])*f,p[1]+(q[1]-p[1])*f];
    return [...i?[]:[p],at(.25),at(.75)];
  });
  return line;
}
// Split long straight runs so a strip can follow the land.
export function divide(points,step) {
  const out=[points[0]];
  for(let i=1;i<points.length;i++) {
    const [x,z]=points[i-1],[u,v]=points[i],n=Math.max(1,Math.ceil(Math.hypot(u-x,v-z)/step));
    for(let k=1;k<=n;k++)out.push([x+(u-x)*k/n,z+(v-z)*k/n]);
  }
  return out;
}

// Vertices: position, sideways direction with mitre, side, distance, half width.
function strip(out,points,height,width,seed,level=0) {
  const closed=Math.hypot(points[0][0]-points.at(-1)[0],points[0][1]-points.at(-1)[1])<.01;
  const dir=(a,b)=>{const l=Math.hypot(b[0]-a[0],b[1]-a[1])||1;return [(b[0]-a[0])/l,(b[1]-a[1])/l]};
  let along=seed*40;
  // A broad border passes evenly over sharp peaks instead of jumping up and down with them.
  const tops=points.map(p=>height(p[0],p[1]));
  const top=i=>{
    if(!level)return tops[i];
    let sum=0,n=0;
    for(let k=Math.max(0,i-level);k<=Math.min(tops.length-1,i+level);k++){const w=level+1-Math.abs(k-i);sum+=w*tops[k];n+=w}
    return sum/n;
  };
  const rows=points.map((p,i)=>{
    const last=points.length-1;
    const before=i?dir(points[i-1],p):closed?dir(points[last-1],p):null;
    const after=i<last?dir(p,points[i+1]):closed?dir(p,points[1]):null;
    const [a,b]=[before||after,after||before];
    let nx=-(a[1]+b[1]),nz=a[0]+b[0];
    const l=Math.hypot(nx,nz)||1;
    nx/=l;nz/=l;
    const mitre=Math.min(1.8,1/Math.max(.3,-nx*b[1]+nz*b[0]));
    if(i)along+=Math.hypot(p[0]-points[i-1][0],p[1]-points[i-1][1]);
    return [p[0],top(i),p[1],nx*mitre,nz*mitre,along,typeof width==="function"?width(i):width];
  });
  for(let i=1;i<rows.length;i++) {
    const [a,b]=[rows[i-1],rows[i]];
    for(const [r,side] of [[a,-1],[b,-1],[a,1],[b,-1],[b,1],[a,1]])
      out.push(r[0],r[1],r[2],r[3],r[4],side,r[5],r[6]);
  }
}

export const STYLE={river:0,road:1,frontier:2,own:3,selected:4,cargo:5,region:6,lane:7,province:8,march:9};

export function ribbons(gl) {
  const shader=program(gl,`${camera}${light}
    layout(location=0) in vec3 place;
    layout(location=1) in vec3 across;
    layout(location=2) in vec2 track;
    uniform vec2 width;     // half width: map units times the strip's own, and pixels
    out vec3 at;
    out vec2 spot;
    out vec2 uv;
    out float broad;
    void main() {
      float half_width = max(width.x*track.y,width.y/frame.z);
      vec2 p = place.xz+across.xy*across.z*half_width;
      spot = p;
      broad = half_width;
      uv = vec2(across.z,track.x);
      at = world(vec3(p.x,place.y,p.y));
      gl_Position = project(at);
      // Lie just above the facets underneath without floating over nearer hills.
      gl_Position.z -= min(1.3*frame.z,9.)/16384.;
    }`,`${camera}${light}${noise}${veil}
    in vec3 at;
    in vec2 spot;
    in vec2 uv;
    in float broad;
    uniform int style;
    uniform vec4 ink;
    out vec4 color;
    void main() {
      float u = abs(uv.x);
      vec3 up = vec3(0.,1.,0.);
      float soft = fwidth(uv.x)+.001;
      float open = sunlit(at,up);
      if(style==0) {
        float wob = (noise(spot*.9)-.5)*.16;
        float bank = 1.-smoothstep(.93-soft,.93,u+wob);
        float flow = noise(vec2(uv.x*broad*1.6,uv.y*.34-time*.5));
        vec3 rgb = mix(vec3(.18,.62,.72),vec3(.36,.80,.82),smoothstep(.45,.80,u+wob));
        rgb = mix(rgb,vec3(.86,.98,1.),smoothstep(.70,.74,flow)*.55+smoothstep(.80,.84,flow)*.2);
        rgb = mix(rgb,vec3(.86,.79,.60),smoothstep(.76-soft,.76,u+wob));
        color = vec4(gloomy(illuminate(rgb,up,open),dark(spot)),bank);
      } else if(style==1) {
        float rough = (noise(spot*1.5)-.5)*.42;
        float body = 1.-smoothstep(.86-soft,.86+soft,u+rough);
        float rut = smoothstep(.17,.09,abs(u-.40+rough*.25));
        vec3 rgb = mix(vec3(.74,.67,.49),vec3(.82,.75,.57),noise(spot*2.4));
        rgb = mix(rgb,vec3(.62,.54,.40),rut*.45);
        rgb = mix(rgb,vec3(.56,.60,.36),smoothstep(.58,.80,u+rough)*.45);
        // Roads out of sight are not on the map.
        color = vec4(illuminate(rgb,up,open),body*ink.a*(1.-smoothstep(.2,.8,dark(spot))));
      } else if(style==5) {
        float beat = fract(uv.y*.16-time*.55);
        float dash = smoothstep(.08,.14,beat)*(1.-smoothstep(.55,.62,beat));
        color = vec4(ink.rgb,ink.a*dash*(1.-smoothstep(.55,1.,u)));
      } else if(style==9) {
        // The way of troops: dashes that run ahead on a dark bed and keep their size on screen.
        float beat = fract(uv.y*.055*exp2(floor(log2(frame.z)+.5))-time*.4);
        float dash = smoothstep(.0,.07,beat)*(1.-smoothstep(.56,.63,beat));
        float core = dash*(1.-smoothstep(.52,.52+soft*1.4,u));
        color = vec4(mix(vec3(.04,.11,.17),ink.rgb,core),ink.a*max(core,.62*(1.-smoothstep(.72,1.,u))));
      } else if(style==6 || style==8) {
        // Solid strokes for the borders of the Region view, by day and by night, and the
        // thin borders between provinces, which hills may hide.
        color = vec4(ink.rgb,ink.a*(1.-smoothstep(.90-soft,.90,u)));
      } else if(style==7) {
        // Sea lanes are a dotted course on the chart. The dots keep their size on screen.
        float beat = fract(uv.y*.055*exp2(floor(log2(frame.z)+.5)));
        float dash = smoothstep(.0,.10,beat)*(1.-smoothstep(.46,.56,beat));
        color = vec4(ink.rgb*mix(1.,.72,night),ink.a*smoothstep(.45,1.3,frame.z)*dash*(1.-smoothstep(.5,1.,u)));
      } else {
        float core = 1.-smoothstep(.42,.42+soft*1.4,u);
        float rim = 1.-smoothstep(.55,1.,u);
        float sheen = style==4 ? .72+.28*sin(uv.y*.32-time*3.2) : 1.;
        vec3 rgb = mix(vec3(.05,.10,.12),ink.rgb*sheen,core);
        color = vec4(rgb*mix(1.,.80,night),max(core,rim*.45)*ink.a);
      }
    }`);
  const sets=new Map();
  return {shader,
    set(name,runs,height,{style,width,pixels=0,ink=[1,1,1,1],widths,step=3}) {
      const vertices=[];
      runs.forEach((points,i)=>strip(vertices,widths?points:divide(points,step),height,widths?k=>widths[i][k]:1,hash(i,3),style===STYLE.region?5:0));
      let set=sets.get(name);
      if(!set) {
        set={vao:gl.createVertexArray(),buffer:gl.createBuffer()};
        gl.bindVertexArray(set.vao);
        gl.bindBuffer(gl.ARRAY_BUFFER,set.buffer);
        layout(gl,32,0,0,[[0,3],[1,3],[2,2]]);
        gl.bindVertexArray(null);
        sets.set(name,set);
      }
      gl.bindBuffer(gl.ARRAY_BUFFER,set.buffer);
      gl.bufferData(gl.ARRAY_BUFFER,new Float32Array(vertices),gl.STATIC_DRAW);
      Object.assign(set,{style,width,pixels,ink,count:vertices.length/8});
    },
    draw(names) {
      for(const name of names) {
        const set=sets.get(name);
        if(!set?.count)continue;
        gl.bindVertexArray(set.vao);
        gl.uniform1i(shader.style,set.style);
        gl.uniform2f(shader.width,set.width,set.pixels);
        gl.uniform4f(shader.ink,...set.ink);
        // No hill hides the border of a region or the way of troops.
        if(set.style===STYLE.region||set.style===STYLE.march)gl.disable(gl.DEPTH_TEST);
        gl.drawArrays(gl.TRIANGLES,0,set.count);
        gl.enable(gl.DEPTH_TEST);
      }
    }
  };
}
