// The low-poly ground and the sea. Rust bakes elevation, province index and distance
// to the shore into landscape.png. The mesh is cut from it once, facet by facet.
import {SEA,camera,light,noise,veil,program,layout,hash,smooth,value} from "./camera.js";

const WIDTH=2000,HEIGHT=1700,PEAK=16;
const CHUNK=28; // cells per side of one culling block

export function landscape(image) {
  // The flight over the home page runs in a worker, which has no document.
  const canvas=self.document?Object.assign(document.createElement("canvas"),{width:WIDTH,height:HEIGHT}):new OffscreenCanvas(WIDTH,HEIGHT);
  const ctx=canvas.getContext("2d",{willReadFrequently:true});
  ctx.drawImage(image,0,0);
  const data=ctx.getImageData(0,0,WIDTH,HEIGHT).data;
  const texel=(x,z,c)=>data[4*(Math.max(0,Math.min(HEIGHT-1,z))*WIDTH+Math.max(0,Math.min(WIDTH-1,x)))+c];
  const sample=(x,z,c)=>{
    x+=1000;z+=850;
    const i=Math.floor(x),j=Math.floor(z),u=x-i,v=z-j;
    return (texel(i,j,c)*(1-u)+texel(i+1,j,c)*u)*(1-v)+(texel(i,j+1,c)*(1-u)+texel(i+1,j+1,c)*u)*v;
  };
  return {
    height:(x,z)=>sample(x,z,0)*PEAK/255,
    id:(x,z)=>texel(Math.round(x)+1000,Math.round(z)+850,1),
    // Signed map units to the coast, positive on land. Reverses encode_shore in Rust.
    shore(x,z) {
      const m=sample(x,z,2)-128,d=Math.abs(m);
      return Math.sign(m)*(d<64?d/16:4-40*Math.log(Math.max(.002,1-(d-64)/63)));
    }
  };
}

const mix=(a,b,t)=>[a[0]+(b[0]-a[0])*t,a[1]+(b[1]-a[1])*t,a[2]+(b[2]-a[2])*t];
const FIELDS=[[228,199,98],[151,182,82],[193,150,98],[238,212,120],[118,158,72],[176,196,96]];

// The color of one facet from its middle, height, steepness and climate.
function soil(map,x,z,y,up,id,shore,seed) {
  const south=smooth(-60,520,z), patch=value(x/46+9,z/46), fine=value(x/11,z/11+40);
  let c=mix([126,172,72],[92,146,66],patch);
  c=mix(c,mix([190,186,86],[214,190,108],fine),south*.62+.22*smooth(.55,.95,value(x/70,z/70+7)));
  if(id>1 && y<.9) {
    // Strips of farmland lie across the plains in quilts of a few fields.
    const farm=smooth(.42,.62,value(x/38+3,z/38+70))*smooth(3,7,shore);
    const angle=hash(Math.floor(x/38),Math.floor(z/38))*1.6;
    const u=x*Math.cos(angle)-z*Math.sin(angle),v=x*Math.sin(angle)+z*Math.cos(angle);
    const field=hash(Math.floor(u/8.5),Math.floor(v/5.5));
    if(farm*.9>hash(Math.floor(u/8.5)+31,Math.floor(v/5.5)))c=mix(c,FIELDS[Math.floor(field*6)],.72);
  }
  c=mix(c,mix([104,142,66],[134,146,74],south),smooth(.8,4,y));
  const pale=smooth(-360,-430,z)*smooth(-160,-60,x);
  const rock=mix(mix([146,133,116],[122,116,112],fine),[206,186,168],pale*.8);
  c=mix(c,rock,Math.max(smooth(5,9,y),smooth(.80,.62,up)*smooth(1.5,4,y))*(id===1?.72:1));
  c=mix(c,[222,196,132],smooth(2.6,1.2,shore)*(id===1?.7:1));
  if(id===1) {
    if(z>560)c=mix(c,[222,192,132],smooth(560,640,z));
    c=mix(c,[142,152,138],.42);
  }
  const shade=.955+.09*seed;
  return c.map(v=>Math.max(0,Math.min(255,v*shade)));
}

function mesh(map,step) {
  const nx=Math.ceil(WIDTH/step),nz=Math.ceil(HEIGHT/step);
  const points=new Float32Array((nx+1)*(nz+1)*4);
  for(let j=0;j<=nz;j++)for(let i=0;i<=nx;i++) {
    let x=(i+(hash(i,j)-.5)*.62)*step-1000,z=(j+(hash(j+977,i)-.5)*.62)*step-850;
    let d=map.shore(x,z);
    // Pull nearby corners onto the water line for a clean coast.
    if(Math.abs(d)<step*.72) {
      const u=map.shore(x+1,z)-map.shore(x-1,z),v=map.shore(x,z+1)-map.shore(x,z-1);
      const slope=Math.hypot(u,v);
      if(slope>.4){x-=u*d/slope;z-=v*d/slope;d=0}
    }
    const y=d>0?map.height(x,z)*smooth(0,step*2,d)+.02:d===0?SEA-.12:SEA-2;
    points.set([x,y,z,d],4*(j*(nx+1)+i));
  }
  const chunks=[],faces=[];
  for(let cz=0;cz<nz;cz+=CHUNK)for(let cx=0;cx<nx;cx+=CHUNK) {
    const first=faces.length;
    let top=0;
    for(let j=cz;j<Math.min(nz,cz+CHUNK);j++)for(let i=cx;i<Math.min(nx,cx+CHUNK);i++) {
      const a=j*(nx+1)+i,b=a+1,c=a+nx+1,d=c+1;
      for(const face of hash(i+5,j+3)<.5?[[a,c,b],[b,c,d]]:[[a,c,d],[a,d,b]]) {
        if(face.every(k=>points[4*k+3]<=0))continue;
        faces.push(face);
        for(const k of face)top=Math.max(top,points[4*k+1]);
      }
    }
    if(faces.length>first)chunks.push({first:first*3,count:3*(faces.length-first),top,
      x:(cx+CHUNK/2)*step-1000,z:(cz+CHUNK/2)*step-850,r:(CHUNK/2+1)*step});
  }
  const bytes=new ArrayBuffer(faces.length*48),place=new Int16Array(bytes),color=new Uint8Array(bytes),turn=new Int8Array(bytes);
  faces.forEach((face,f)=>{
    const [a,b,c]=face.map(k=>points.subarray(4*k,4*k+4));
    const u=[b[0]-a[0],b[1]-a[1],b[2]-a[2]],v=[c[0]-a[0],c[1]-a[1],c[2]-a[2]];
    let n=[u[1]*v[2]-u[2]*v[1],u[2]*v[0]-u[0]*v[2],u[0]*v[1]-u[1]*v[0]];
    const size=Math.hypot(...n)||1;
    n=n.map(q=>q/size);
    const x=(a[0]+b[0]+c[0])/3,y=(a[1]+b[1]+c[1])/3,z=(a[2]+b[2]+c[2])/3,id=map.id(x,z);
    const paint=soil(map,x,z,y,n[1],id,Math.max(0,map.shore(x,z)),hash(f,7));
    // Snow settles lower in the north. The shader compares this with the season.
    const cold=Math.max(0,Math.min(255,12*(y+smooth(420,-460,z)*5.5+(n[1]-.7)*3)));
    [a,b,c].forEach((p,k)=>{
      const at=f*48+k*16;
      for(let q=0;q<3;q++)place[at/2+q]=Math.round(p[q]*32);
      color.set([...paint,cold],at+8);
      turn.set(n.map(q=>Math.round(q*127)),at+12);
      color[at+15]=id===1?255:0;
    });
  });
  return {bytes,chunks};
}

// The corners of the screen on the ground, for culling in world space.
export function visible(view,{x,z,r,top=0}) {
  const {w,h,zoom,pitch,c,s,left,top:above}=view;
  const px=(x*c-z*s-left)*zoom,py=((x*s+z*c)*pitch-above)*zoom,q=r*1.42*zoom;
  return px>-q && px<w+q && py>-q && py<h+q+top*zoom;
}

export function ground(gl,map) {
  const shader=program(gl,`${camera}${light}
    layout(location=0) in vec3 place;
    layout(location=1) in vec4 color;
    layout(location=2) in vec4 facing;
    uniform bool shadow;
    out vec3 at;
    out vec2 spot;
    flat out vec4 paint;
    flat out vec3 normal;
    flat out float foreign;
    void main() {
      vec3 p = place/32.;
      spot = p.xz;
      at = world(p);
      paint = color;
      normal = vec3(rotateXZ(facing.xz,turn),facing.y).xzy;
      foreign = facing.w < 0. ? 1. : 0.;
      gl_Position = shadow ? umbra(at) : project(at);
    }`,`${camera}${light}${noise}${veil}
    in vec3 at;
    in vec2 spot;
    flat in vec4 paint;
    flat in vec3 normal;
    flat in float foreign;
    uniform bool shadow;
    uniform sampler2D tint;     // who holds the land
    uniform sampler2D frontier; // a glow that fades inland from each border
    uniform vec4 tintFrame;
    uniform float politics;
    uniform float calm;         // lets neutral colors rest in the views that compare values
    uniform float bold;         // the Region view colors the land up to its borders
    uniform float dusk;         // land abroad is never brighter than Italy out of sight
    uniform float winter;
    uniform float overcast;     // shadows of passing clouds, unless the player turned them off
    out vec4 color;
    void main() {
      if(shadow) return;
      vec3 base = paint.rgb*(.965+.07*noise(spot*1.7));
      vec2 uv = (spot-tintFrame.xy)/tintFrame.zw;
      vec3 claim = texture(tint,uv).rgb;
      float vivid = max(claim.r,max(claim.g,claim.b))-min(claim.r,min(claim.g,claim.b));
      float edge = texture(frontier,uv).r;
      float hold = min(1.,mix(.41+.80*edge,.46+.95*edge,bold))*politics*(1.-foreign);
      hold *= mix(1.,mix(.22,1.,smoothstep(.20,.42,vivid)),calm);
      // Keep the light and dark of the land under the color of its owner.
      float grey = dot(base,vec3(.35,.5,.15));
      base = mix(base,claim*(.36+.98*grey),hold);
      float line = mix(150.,108.,winter)+22.*(noise(spot*.05)-.5);
      base = mix(base,vec3(.93,.955,1.)*mix(1.,.80,foreign),step(line+55.*foreign,paint.a*255.)*(1.-.35*hold));
      float clouds = overcast<.5 ? 0. : smoothstep(.50,.72,noise(spot*.013+vec2(.021,.012)*time)*.7+.3*noise(spot*.04+vec2(.03,.01)*time));
      // Ranges abroad keep softer facets: they are the backdrop.
      vec3 facet = normalize(mix(normal,vec3(0.,1.,0.),.3*foreign));
      float open = sunlit(at,facet)*(1.-.42*clouds);
      vec3 rgb = illuminate(base,facet,open);
      // Land beyond the borders rests under a blue haze, so Italy stands out.
      rgb = mix(rgb,vec3(.40,.55,.62)*mix(1.,.42,night),foreign*.46);
      color = vec4(gloomy(rgb,max(dark(spot),.55*dusk*foreign)),1.);
    }`);
  const levels=[3.4,5.4,8.5].map(step=>{
    const {bytes,chunks}=mesh(map,step);
    const vao=gl.createVertexArray();
    gl.bindVertexArray(vao);
    gl.bindBuffer(gl.ARRAY_BUFFER,gl.createBuffer());
    gl.bufferData(gl.ARRAY_BUFFER,bytes,gl.STATIC_DRAW);
    layout(gl,16,0,0,[[0,3,gl.SHORT]]);
    layout(gl,16,8,0,[[1,4,gl.UNSIGNED_BYTE,true],[2,4,gl.BYTE,true]]);
    gl.bindVertexArray(null);
    return {vao,chunks};
  });
  return {shader,draw(view,shadow=false) {
    const {vao,chunks}=levels[view.zoom<1.05?2:view.zoom<2.5?1:0];
    gl.bindVertexArray(vao);
    gl.uniform1i(shader.shadow,shadow);
    let from=0,count=0;
    for(const chunk of chunks) {
      if(!visible(view,chunk))continue;
      if(from+count!==chunk.first) {
        if(count)gl.drawArrays(gl.TRIANGLES,from,count);
        from=chunk.first;
        count=0;
      }
      count+=chunk.count;
    }
    if(count)gl.drawArrays(gl.TRIANGLES,from,count);
  }};
}

// Broad facets roll over the sea. Bands of color follow the depth and rings of foam
// travel to the shore. The grid is anchored to the world, so panning never moves it.
export function water(gl) {
  const shader=program(gl,`${camera}${noise}
    uniform vec3 grid; // first corner and spacing of a camera-sized patch
    uniform int columns;
    out vec3 at;
    out vec2 spot;
    void main() {
      vec2 cell = floor(grid.xy/grid.z+.5)+vec2(gl_VertexID%columns,gl_VertexID/columns);
      vec2 p = (cell+(vec2(random2d(cell),random2d(cell+71.))-.5)*.7)*grid.z;
      float swell = sin(dot(p,vec2(.13,.09))+time*.9)+sin(dot(p,vec2(-.07,.16))+time*1.3)
        +1.4*sin(random2d(cell+9.)*6.28+time*1.1);
      spot = p;
      at = world(vec3(p.x,SEA-.22+.10*swell,p.y));
      gl_Position = project(at);
    }`,`${camera}${light}${noise}${veil}
    in vec3 at;
    in vec2 spot;
    uniform sampler2D atlas;
    out vec4 color;
    float shore(vec2 p) {
      float m = texture(atlas,(p+vec2(1000.5,850.5))/vec2(2000.,1700.)).b*255.-128., d = abs(m);
      return sign(m)*(d<64. ? d/16. : 4.-40.*log(max(.002,1.-(d-64.)/63.)));
    }
    void main() {
      vec3 n = normalize(cross(dFdx(at),dFdy(at)));
      if(n.y<0.) n = -n;
      bool open = any(greaterThan(abs(spot),vec2(998.,848.)));
      float deep = open ? 90. : -shore(spot), d = max(0.,deep);
      float ripple = noise(spot*.42+vec2(time*.16,-time*.11));
      float edge = d+(ripple-.5)*1.7;
      vec3 rgb = vec3(.43,.86,.80);
      rgb = mix(rgb,vec3(.22,.72,.75),smoothstep(1.4,2.1,edge));
      rgb = mix(rgb,vec3(.115,.54,.62),smoothstep(4.6,6.2,edge));
      rgb = mix(rgb,vec3(.08,.42,.52),smoothstep(11.,17.,edge));
      rgb = mix(rgb,vec3(.06,.31,.42),smoothstep(26.,58.,edge));
      vec3 bright = mix(n,vec3(0.,1.,0.),.35);
      float facet = clamp(dot(normalize(bright),sun)-sun.y,-.09,.12);
      rgb *= 1.+facet*1.25;
      // Foam: a steady line at the beach, then rings that thin out on their way in.
      float beach = 1.-smoothstep(.34,.52,edge+.22*sin(time*.9+noise(spot*.12)*9.));
      float run = fract(edge*.30+time*.13+noise(spot*.09)*1.3);
      float ring = smoothstep(.80,.86,run)*(1.-smoothstep(.93,.97,run))
        *step(edge,7.5)*smoothstep(.30,.42,noise(spot*.33+vec2(4.,time*.10)));
      float open_sun = mix(1.,sunlit(at,vec3(0.,1.,0.)),.62);
      vec3 half_way = normalize(sun+vec3(0.,slope));
// Only scattered facets catch the sun. Seen straight against it, the sea stays calm.
      float glint = pow(max(0.,dot(n,half_way)),190.)*smoothstep(.02,.11,1.-half_way.y)
        *smoothstep(.52,.70,noise(spot*.21+vec2(time*.08,3.)));
      // Islets too small for the mesh lie here as sand with a green crown.
      float islet = smoothstep(.12,-.06,deep);
      rgb = mix(rgb,mix(vec3(.87,.77,.52),vec3(.50,.62,.30),smoothstep(-.9,-1.2,deep+(ripple-.5)*.8)),islet);
      rgb = illuminate(rgb,vec3(0.,1.,0.),open_sun);
      vec3 white = illuminate(vec3(.97,1.,1.),vec3(0.,1.,0.),open_sun);
      rgb = mix(rgb,white,(1.-islet)*max(beach*.92,ring*mix(.62,.12,smoothstep(1.,7.5,edge))));
      rgb += min(glint,.6)*sunlight*open_sun*.42*(1.-islet);
      color = vec4(gloomy(rgb,islet*dark(spot)),1.);
    }`);
  const vao=gl.createVertexArray();
  gl.bindVertexArray(vao);
  gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER,gl.createBuffer());
  let columns=0,rows=0;
  return {shader,draw(view) {
    const {w,h,zoom,pitch,c,s,left,top}=view;
    const dx=w/zoom,dy=h/(zoom*pitch),cx=left+dx/2,cy=top/pitch+dy/2;
    const spacing=zoom<.8?22:zoom<1.6?13:zoom<3.4?8.5:6;
    const nx=Math.ceil((Math.abs(dx*c)+Math.abs(dy*s))/spacing)+5;
    const ny=Math.ceil((Math.abs(dx*s)+Math.abs(dy*c))/spacing)+5;
    gl.bindVertexArray(vao);
    if(nx>columns || ny>rows || nx*ny<columns*rows/2) {
      columns=nx+8;
      rows=ny+8;
      const indices=new Uint32Array(6*(columns-1)*(rows-1));
      let n=0;
      for(let y=0;y<rows-1;y++)for(let x=0;x<columns-1;x++) {
        const a=y*columns+x,b=a+columns;
        indices.set((x+y)%2?[a,b,a+1,b,b+1,a+1]:[a,b,b+1,a,b+1,a+1],n);
        n+=6;
      }
      gl.bufferData(gl.ELEMENT_ARRAY_BUFFER,indices,gl.STATIC_DRAW);
    }
    gl.uniform1i(shader.columns,columns);
    gl.uniform3f(shader.grid,
      Math.floor((cx*c+cy*s)/spacing-columns/2)*spacing,
      Math.floor((cy*c-cx*s)/spacing-rows/2)*spacing,spacing);
    gl.drawElements(gl.TRIANGLES,6*(columns-1)*(rows-1),gl.UNSIGNED_INT,0);
  }};
}

// The color of every province, a glow along the frontiers and the land out of sight, drawn
// from above. They only change with the game, the mode or the lens, never with the camera.
// When a border moves, only the land around it is painted again.
export function territory(gl,el) {
  const box=[-460,-520,930,1190];
  const texture=(unit,scale,format)=>{
    gl.activeTexture(unit);
    gl.bindTexture(gl.TEXTURE_2D,gl.createTexture());
    gl.texStorage2D(gl.TEXTURE_2D,1,format,box[2]*scale,box[3]*scale);
    gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_MIN_FILTER,gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_WRAP_S,gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_WRAP_T,gl.CLAMP_TO_EDGE);
    gl.activeTexture(gl.TEXTURE0);
  };
  // The glow is soft, so it needs fewer pixels than the edges of the provinces.
  const COLORS=2,GLOW=1;
  texture(gl.TEXTURE2,COLORS,gl.RGB8);
  texture(gl.TEXTURE5,GLOW,gl.R8);
  texture(gl.TEXTURE6,1,gl.R8);
  const sheet=document.createElement("canvas"),pen=sheet.getContext("2d");
  const shroud=Object.assign(document.createElement("canvas"),{width:box[2],height:box[3]}).getContext("2d",{willReadFrequently:true});
  const send=(unit,format,canvas,x=0,z=0)=>{
    gl.activeTexture(unit);
    gl.texSubImage2D(gl.TEXTURE_2D,0,x,z,format,gl.UNSIGNED_BYTE,canvas);
    gl.activeTexture(gl.TEXTURE0);
  };
  // Paint one part of the map, given in whole map units, into a texture.
  const render=(unit,scale,format,[x,z,w,h],draw)=>{
    sheet.width=w*scale;
    sheet.height=h*scale;
    pen.setTransform(scale,0,0,scale,-x*scale,-z*scale);
    draw();
    send(unit,format,sheet,(x-box[0])*scale,(z-box[1])*scale);
  };
  // The box around outlines that came or went between two lists, or nothing if they agree.
  const changed=(before,after,margin)=>{
    const old=new Set(before),now=new Set(after);
    let [l,t,r,b]=[Infinity,Infinity,-Infinity,-Infinity];
    for(const shape of [...before.filter(a=>!now.has(a)),...after.filter(a=>!old.has(a))])
      for(const [,x,z] of shape.slice(shape.indexOf("|")).matchAll(/(-?\d+(?:\.\d+)?),(-?\d+(?:\.\d+)?)/g)) {
        l=Math.min(l,x);r=Math.max(r,x);t=Math.min(t,z);b=Math.max(b,z);
      }
    if(l>r)return null;
    l=Math.max(box[0],Math.floor(l-margin));t=Math.max(box[1],Math.floor(t-margin));
    r=Math.min(box[0]+box[2],Math.ceil(r+margin));b=Math.min(box[1]+box[3],Math.ceil(b+margin));
    return r>l&&b>t?[l,t,r-l,b-t]:null;
  };
  const paths=new Map();
  const outline=id=>el(id)?.getAttribute("d")??"";
  const path=id=>{
    if(!paths.has(id))paths.set(id,new Path2D(outline(id)));
    return paths.get(id);
  };
  let sight,shade;
  const conceal=()=>{
    const stamp=(el("veil")._html??"")+"|"+(el("seen")._html??"");
    if(sight===stamp)return;
    sight=stamp;
    shroud.setTransform(1,0,0,1,0,0);
    shroud.fillStyle="#000";
    shroud.fillRect(0,0,box[2],box[3]);
    shroud.setTransform(1,0,0,1,-box[0],-box[1]);
    // The dark reaches over the beach, then land in sight takes its own place back.
    for(const [list,hue,rim] of [["veil","#fff",7],["seen","#000",1]]) {
      shroud.fillStyle=shroud.strokeStyle=hue;
      shroud.lineWidth=rim;
      for(const use of el(list).children) {
        const province=list==="seen"&&use.getAttribute("clip-path")?.match(/#c(\d+)/)?.[1];
        const shape=path(use.getAttribute("href").slice(1));
        shroud.save();
        if(province)shroud.clip(path("p"+province),"evenodd");
        shroud.fill(shape,"evenodd");
        shroud.stroke(shape);
        shroud.restore();
      }
    }
    send(gl.TEXTURE6,gl.RED,shroud.canvas);
    shade=el("veil").firstChild&&shroud.getImageData(0,0,box[2],box[3]).data;
  };
  // Whether a point of the map lies out of sight.
  const dark=(x,z)=>{
    const i=Math.round(x-box[0]),j=Math.round(z-box[1]);
    return !!shade&&i>=0&&j>=0&&i<box[2]&&j<box[3]&&shade[4*(j*box[2]+i)]>127;
  };
  const glow=()=>{
    pen.fillStyle="#000";
    pen.fillRect(...box);
    // Overlapping strokes fade the glow inland from each frontier.
    pen.globalCompositeOperation="lighter";
    pen.lineJoin=pen.lineCap="round";
    pen.strokeStyle="#fff";
    const bold=document.body.dataset.mode==="3";
    for(const node of el("borders").children) {
      if(!node.dataset.rank)continue;
      const own=node.dataset.rank==="2",edge=new Path2D(node.getAttribute("d"));
      for(const width of bold?[24,18,12.5,8,4]:own?[15,11,7.5,4.5,2]:[8,5,2.4]) {
        pen.globalAlpha=own||bold?.18:.17;
        pen.lineWidth=width;
        pen.stroke(edge);
      }
    }
  };
  const colors=()=>{
    pen.fillStyle="#8a8f7c";
    pen.fillRect(...box);
    for(const use of el("provinces").children) {
      pen.fillStyle=use.getAttribute("fill");
      pen.fill(path(use.getAttribute("href").slice(1)),"evenodd");
    }
    // Areas under occupation take the color of the invader, up to the province border. The
    // land behind a moving border has it in full, so nothing jumps when the seat falls.
    for(const use of el("occupied").children) {
      const gain=use.classList.contains("gain");
      const hue=use.getAttribute("fill"),province=use.getAttribute("clip-path")?.match(/#c(\d+)/)?.[1];
      if(!province || !hue.startsWith("#"))continue;
      pen.save();
      pen.clip(path("p"+province),"evenodd");
      pen.globalAlpha=gain?1:use.classList.contains("contested")?.45:.9;
      pen.fillStyle=hue;
      pen.fill(gain?new Path2D(use.getAttribute("d")):path(use.getAttribute("href").slice(1)),"evenodd");
      pen.restore();
    }
  };
  let lines,rims=[],mode,paint,fills=[];
  return {box,dark,update() {
    conceal();
    const now=document.body.dataset.mode,fresh=mode!==now;
    mode=now;
    if(fresh||el("borders")._html!==lines) {
      lines=el("borders")._html;
      const next=Array.from(el("borders").querySelectorAll("[data-rank]")).flatMap(node=>
        node.getAttribute("d").split("M").slice(1).map(run=>node.dataset.rank+"|"+run));
      const area=fresh?box:changed(rims,next,14);
      if(area)render(gl.TEXTURE5,GLOW,gl.RED,area,glow);
      rims=next;
    }
    const land=Array.from(el("provinces").children,use=>use.getAttribute("fill")+use.getAttribute("href"));
    const stamp=land.join()+(el("occupied")._html??"");
    if(!fresh&&paint===stamp)return;
    paint=stamp;
    const next=[...land.map(a=>a+"|"+outline(a.slice(a.indexOf("#p")+1))),...Array.from(el("occupied").children,
      use=>(use.getAttribute("fill")??"")+use.classList+"|"+(use.getAttribute("d")??outline(use.getAttribute("href").slice(1))))];
    const area=fresh?box:changed(fills,next,2);
    if(area)render(gl.TEXTURE2,COLORS,gl.RGB,area,colors);
    fills=next;
  }};
}
