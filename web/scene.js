// GPU presentation only. The client supplies geometry, projected anchors,
// labels, hit regions, route legs, effects and camera state from Rust.
import {camera,groundVertex,groundFragment,patch,scenery} from "./terrain.js";

const el=id=>document.getElementById(id);
const reduced=matchMedia("(prefers-reduced-motion: reduce)");
const rad=Math.PI/180;

const objectVertex=`#version 300 es
precision highp float;
${camera}
layout(location=0) in vec4 vertex;  // XYZ, packed 24-bit RGB
layout(location=1) in vec4 origin;  // XYZ in view space, scale
layout(location=2) in vec2 heading;
uniform bool roads;
uniform bool shadow;
out vec3 position;
flat out vec3 paint;
flat out float fogged;
void main(){
    int bits = int(vertex.w);
    paint = vec3(bits>>16,(bits>>8)&255,bits&255)/255.;
    vec3 v = vertex.xyz;
    v.xz = rotateXZ(v.xz,heading);
    v *= origin.w;
    if(shadow) {
        v.xz += v.y*vec2(.55,.36);
        v.y = 0.;
    }
    position = roads ? world(v) : origin.xyz+v;
    fogged = local ? 0. : fogAt(roads ? v.xz : ground(origin.xyz));
    gl_Position = project(position);
}`;

const objectFragment=`#version 300 es
precision highp float;
${camera}
in vec3 position;
flat in vec3 paint;
flat in float fogged;
uniform bool shadow;
out vec4 color;
void main() {
    if(shadow){ color=vec4(.025,.069,.105,.38*(1.-.7*fogged)); return; }
    vec3 n=normalize(cross(dFdx(position),dFdy(position)));
    if(dot(n.yz,slope)<0.) n=-n;
    float sun=max(0.,dot(n,normalize(vec3(-.65,.88,-.36))));
    float sky=.5+.5*n.y;
    float rim=max(0.,dot(n,vec3(.69,.33,.64)));
    vec3 lit=paint*(vec3(.39,.46,.54)+.185*sky+vec3(.54,.50,.40)*sun)+.095*rim;
    lit*=mix(vec3(1.),vec3(.62,.74,.91),night);
    if(paint.r>.93 && paint.g>.65 && paint.b<.64) lit+=night*.53*vec3(1.,.75,.28);
    float gray=dot(lit,vec3(.3,.59,.11));
    lit=mix(lit,mix(vec3(gray),lit,.3)*.42+vec3(.05,.07,.09),fogged*.85);
    color=vec4(lit,1.);
}`;

const particleVertex=`#version 300 es
precision highp float;
${camera}
layout(location=0) in vec4 source;
layout(location=1) in vec4 tint;
uniform float ratio;
out vec4 rgba;
void main(){
    gl_Position=project(source.xyz);
    gl_PointSize=source.w*ratio;
    rgba=tint;
}`;
const particleFragment=`#version 300 es
precision highp float;
in vec4 rgba;
out vec4 color;
void main(){
    float r=length(gl_PointCoord-.5)*2.;
    float a=1.-smoothstep(.04,1.,r);
    color=vec4(rgba.rgb,rgba.a*a);
}`;

function program(gl,vert,frag) {
  const id=gl.createProgram();
  for(const [type,source] of [[gl.VERTEX_SHADER,vert],[gl.FRAGMENT_SHADER,frag]]) {
    const shader=gl.createShader(type);
    gl.shaderSource(shader,source);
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

function viewState(stage) {
  const local=stage.dataset.local==="true";
  const {x,y,width}=el("atlas").viewBox.baseVal;
  const w=stage.clientWidth,h=stage.clientHeight;
  const zoom=local?1:w/width;
  const pitch=local ? .56 : Number(stage.dataset.pitch);
  const yaw=local?0:Number(stage.dataset.bearing)*rad;
  const palette=new Float32Array(112*3);
  for(const use of el("provinces").children){
    const id=Number(use.dataset.action.split(":")[1])+2;
    const hex=parseInt(use.getAttribute("fill").slice(1),16);
    palette.set([(hex>>16)/255,(hex>>8&255)/255,(hex&255)/255],id*3);
  }
  // Hills flatten as the camera closes in, so the grid and the pieces on it stay level.
  const relief=local?1:Math.min(1,Math.pow(3/zoom,1.25));
  const build=!!document.body.dataset.build;
  const cells=local?0:Math.min(1,Math.max(0,(zoom-6)/6))*(build?.8:.35);
  const veiling=local?0:(document.body.dataset.mode==="3"?1:.6);
  return {local,w,h,zoom,pitch,yaw,c:Math.cos(yaw),s:Math.sin(yaw),palette,relief,cells,veiling,
    left:local?0:x,top:local?0:y,night:el("weather").dataset.night==="true",
    fx:el("map").dataset.fx==="on",follow:stage.dataset.follow==="true",
    natural:stage.dataset.natural==="true"};
}

// Read the Rust layout only when it changes. Invisible SVG instances keep
// their original pointer targets, titles and keyboard/drag semantics.
function anchors(view, meshes) {
  const {local,w,h,yaw,fx,follow}=view;
  const items=[];
  const root=el("stage").getBoundingClientRect();
  const selector=local?"#ground .mini use":"#labels use, #movement use, #scenery use, #works use";
  for(const use of document.querySelectorAll(selector)) {
    if(use.closest("#scenery")&&!fx)continue;
    if(use.closest('[data-drag^="hands:"]'))continue;
    let key=use.getAttribute("href").slice(1).split("-")[0];
    const mesh=meshes.get(key);
    if(!mesh)continue;
    const matrix=use.getScreenCTM();
    if(!matrix)continue;
    const x=matrix.e-root.left,y=matrix.f-root.top;
    if(x < -140 || x > w+140 || y < -140 || y > h+140)continue;
    const size=.925*Math.hypot(matrix.a,matrix.b);
    if(!size)continue;
    let angle=use.hasAttribute("data-azimuth")?Number(use.dataset.azimuth):mesh.angle+yaw;
    if(key==="mtown"){
      const id=use.closest("[data-action]")?.dataset.action.split(":")[1];
      angle+=(Number(id)%5-2)*.22;
    }
    const vehicle=use.closest("[data-vehicle],[data-travel]");
    const battle=use.closest("[data-battle]");
    const unit=use.closest(".squad,.posted,[data-drag^='soldiers:']");
    items.push({key,x,y,size,angle,vehicle,battle,unit,element:use,
      busy:!!use.closest('[data-busy="true"]'),
      animated:vehicle?.dataset.running==="true"||local,
      chosen:!!use.closest(".chosen,[aria-pressed=true]"),
      muted:follow&&!!use.closest("#labels")});
  }
  return items;
}

function bufferAttribute(gl,location,count,stride,offset,divisor=0) {
  gl.enableVertexAttribArray(location);
  gl.vertexAttribPointer(location,count,gl.FLOAT,false,stride*4,offset*4);
  gl.vertexAttribDivisor(location,divisor);
}

function makeModels(gl,meshes) {
  const buffers=new Map();
  for(const [name,mesh] of meshes) {
    const vao=gl.createVertexArray();
    gl.bindVertexArray(vao);
    gl.bindBuffer(gl.ARRAY_BUFFER,gl.createBuffer());
    gl.bufferData(gl.ARRAY_BUFFER,mesh.vertices,gl.STATIC_DRAW);
    bufferAttribute(gl,0,4,4,0);
    const instances=gl.createBuffer();
    gl.bindBuffer(gl.ARRAY_BUFFER,instances);
    bufferAttribute(gl,1,4,6,0,1);
    bufferAttribute(gl,2,2,6,4,1);
    buffers.set(name,{vao,instances,count:mesh.vertices.length/4,batch:[]});
  }
  return {
    add(name,x,y,z,size,angle) {
      buffers.get(name).batch.push(x,y,z,size,Math.cos(angle),Math.sin(angle));
    },
    draw(shader,shadow=false) {
      gl.uniform1i(shader.shadow,shadow);
      for(const [key,{vao,instances,count,batch}] of buffers){
        if(!batch.length)continue;
        gl.bindVertexArray(vao);
        gl.bindBuffer(gl.ARRAY_BUFFER,instances);
        gl.bufferData(gl.ARRAY_BUFFER,new Float32Array(batch),gl.DYNAMIC_DRAW);
        gl.uniform1i(shader.roads,key==="roads");
        gl.drawArraysInstanced(gl.TRIANGLES,0,count,batch.length/6);
        if(!shadow)batch.length=0;
      }
    }
  };
}

function addTerrainDetails(objects,view,scatter,trees) {
  const {w,h,local,left,top,zoom,pitch,c,s,yaw,relief}=view;
  if(local){
    // Leave the interactive work sites clear. Frame the camp with trees.
    for(let i=0;i<145;i++) {
      const t=i*.61803398875%1, d=3+16*(i*.3827%1);
      const x=i%4<2?t*w:(i%4===2?d:w-d);
      const y=i%4>=2?t*h:(i%4===0?d:h-d);
      objects.add("grove",x,0,y/pitch,2.1+(i%7)*.49,i);
    }
    return;
  }
  if(zoom<1.25)return;
  objects.add("roads",0,0,0,1,0);
  for(const a of scatter) {
    const x=(a.x*c-a.z*s-left)*zoom;
    const y=((a.x*s+a.z*c)*pitch-top)*zoom;
    if(x < -50 || x>w+50 || y < -50 || y>h+110)continue;
    // Woods keep a natural size close up instead of towering over the grid.
    objects.add(a.type,x,a.h*zoom*relief,y/pitch,a.size*Math.min(zoom,7),a.angle+yaw);
  }
  for(let i=0;i<trees.length;i+=6)objects.add(trees[i],trees[i+1],trees[i+2],trees[i+3],trees[i+4],trees[i+5]);
}

// Close up, copses and farmsteads fill the grid squares. A hash of each square places them,
// so they stay put while the camera moves. Clearances follow the scatter's rules.
function deepTrees(view,land) {
  const {w,h,local,left,top,zoom,pitch,c,s,relief}=view;
  const result=[];
  if(local||zoom<8)return result;
  const density=Math.min(1,(zoom-8)/6);
  const dx=w/zoom,dy=h/(zoom*pitch),cx=left+dx/2,cy=top/pitch+dy/2;
  const wx=cx*c+cy*s,wy=cy*c-cx*s,r=Math.hypot(dx,dy)/2+2;
  const fract=v=>v-Math.floor(v);
  for(let gy=Math.floor(wy-r);gy<=wy+r;gy++){
    if(gy<-849||gy>848)continue;
    for(let gx=Math.floor(wx-r);gx<=wx+r;gx++){
      if(gx<-999||gx>998)continue;
      const u=fract(Math.sin(gx*12.9898+gy*78.233)*43758.5453);
      if(u>.2*density)continue;
      const at=4*((gy+850)*2000+gx+1000);
      const height=land[at]*18/255;
      if(land[at+1]<2||height<.34||height>8.5)continue;
      const v=fract(u*917.31),X=gx+.2+.6*v,Z=gy+.2+.6*fract(v*31.7);
      const x=(X*c-Z*s-left)*zoom,y=((X*s+Z*c)*pitch-top)*zoom;
      if(x< -60||x>w+60||y< -60||y>h+120)continue;
      const farm=height<1.55&&v<.14;
      result.push(farm?(v<.07?"hamlet":"crops"):"grove",x,height*zoom*relief,y/pitch,zoom*(farm?.07:.1)*(.75+.5*v),v*6.3);
    }
  }
  return result;
}

function dust(points,item,t,pitch) {
  const {key,x,y,size:k,battle,angle,vehicle}=item;
  const dot=(dx,dy,dz,r,red,green,blue,alpha)=>{
    points.push(x+dx*k,dy*k,y/pitch+dz*k,Math.max(1.5,r*k),red,green,blue,alpha);
  };
  if(key==="mworks" || battle) {
    const fire=battle?.dataset.battle==="true";
    const chimney=key==="mworks";
    for(let i=0;i<28;i++){
      const u=(t*.26+i*.618)%1,spread=3+u*18;
      const dx=chimney?13:Math.sin(i*37)*39;
      const height=chimney?61:15;
      dot(dx+Math.sin(i*14)*spread+u*32,height+u*108,Math.cos(i)*spread,12+u*35,
        .25+u*.36,.28+u*.33,.32+u*.3,(1-u)*.74);
      if(fire) {
        const f=(t*.83+i*.67)%1;
        dot(dx+9*f,6+f*62,Math.cos(i)*19,4+10*(1-f),1,.75-f*.48,.13,1-f);
      }
    }
  }
  if(item.busy) {
    // Hammers, chisels and dust at a site under construction.
    for(let i=0;i<18;i++){
      const u=(t*.9+i*.618)%1;
      dot(Math.sin(i*7.3)*24,8+u*62,Math.cos(i*3.1)*19,3+5*(1-u),1,.8,.38,(1-u)*.9);
    }
    for(let i=0;i<8;i++){
      const u=(t*.3+i*.37)%1;
      dot(Math.sin(i*5)*26+u*12,4+u*30,Math.cos(i*2)*20,14+u*26,.74,.68,.58,(1-u)*.35);
    }
  }
  if(key==="mballoons") {
    for(let j=0;j<3;j++) {
      const u=(t*.33+j/3+x*.03)%1;
      const tint=[[1,.74,.24],[1,.25,.43],[.38,.95,1]][j];
      for(let i=0;i<30;i++) {
        const a=i*2.4,r=Math.sqrt(u)*95;
        dot(110+j*57+r*Math.cos(a),154+r*Math.sin(a)-79*u*u,Math.cos(i*17)*r*.4,10,...tint,1-u);
      }
    }
  }
  const boat=["mship","myacht","mcruiser","rig4"].includes(key);
  if(boat||vehicle?.dataset.running==="true") {
    for(let i=0;i<26;i++){
      const u=(t*.67+i*.618)%1, back=-48-u*67;
      const side=(i%2?1:-1)*(12+u*29);
      dot(back*Math.cos(angle)-side*Math.sin(angle),boat?1:u*25,back*Math.sin(angle)+side*Math.cos(angle),
        boat?7+u*13:12+u*26,1,boat?1:.84,boat?1:.62,(1-u)*(boat ? .69 : .52));
    }
  }
}

// Rust determines which basins have mist and how dense it is. Place soft
// particles at several heights there, behind labels and in front of slopes.
function fogBanks(view) {
  const level=Number(el("weather").dataset.fog);
  if(view.local||!view.fx||!level)return [];
  const root=el("stage").getBoundingClientRect();
  const alpha=level*(view.zoom>3.2 ? .017 : .038);
  const banks=[];
  for(const [id,node] of Array.from(el("fog").children).entries()){
    const m=node.getScreenCTM();
    const x=m.e-root.left,y=m.f-root.top;
    if(x < -180 || x>view.w+180 || y < -140 || y>view.h+140)continue;
    banks.push({x,y,alpha,seed:id*2.7});
  }
  return banks;
}

// Draw ground markings before the buildings. Cache the exact SVG paths and
// their strokes, including their constant screen widths at different zooms.
function markings(gl) {
  const layer=document.createElement("canvas");
  const ctx=layer.getContext("2d");
  const texture=gl.createTexture();
  const shader=program(gl,`#version 300 es
    out vec2 uv;
    void main(){
      uv=vec2(gl_VertexID==1?2.:0.,gl_VertexID==2?2.:0.);
      gl_Position=vec4((uv-.5)*vec2(2.,-2.),0.,1.);
    }`,`#version 300 es
    precision highp float;
    in vec2 uv;
    uniform sampler2D ink;
    out vec4 color;
    void main(){color=texture(ink,uv);}`);
  gl.activeTexture(gl.TEXTURE1);
  gl.bindTexture(gl.TEXTURE_2D,texture);
  gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_MIN_FILTER,gl.LINEAR);
  gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_MAG_FILTER,gl.LINEAR);
  gl.activeTexture(gl.TEXTURE0);
  const paths=new WeakMap();
  const getPath=node=>{
    if(!paths.has(node))paths.set(node,new Path2D(node.getAttribute("d")));
    return paths.get(node);
  };
  let previous="";
  return (view,ratio)=>{
    const {w,h,local,left,top,zoom,c,s,pitch,follow}=view;
    const stamp=[w,h,local,left,top,zoom,c,s,pitch,follow,ratio,el("selection")._html,el("commerce")._html];
    if(previous!==stamp.join()||el("borders")._html!==layer.borders){
      layer.width=gl.canvas.width;
      layer.height=gl.canvas.height;
      ctx.scale(ratio,ratio);
      ctx.lineJoin=ctx.lineCap="round";
      const stroke=(node,matrix,color,width)=>{
        const path=new Path2D();
        path.addPath(getPath(node),matrix);
        ctx.strokeStyle=color;
        ctx.lineWidth=width;
        ctx.stroke(path);
      };
      if(local){
        const rect=el("ground").getBoundingClientRect();
        const stage=el("stage").getBoundingClientRect();
        const m=new DOMMatrix([rect.width/100,0,0,rect.height/100,rect.left-stage.left,rect.top-stage.top]);
        const path=document.querySelector("#ground .paths path");
        const size=Math.max(4,Math.min(w,h)*.014);
        stroke(path,m,"#665d41aa",size+3);
        stroke(path,m,"#ccb788",size);
        stroke(path,m,"#e3ce9e",size*.55);
      }else{
        const m=new DOMMatrix([zoom*c,zoom*s*pitch,-zoom*s,zoom*c*pitch,-left*zoom,-top*zoom]);
        for(const node of el("provinces").children){
          stroke(el(node.getAttribute("href").slice(1)),m,"#112d3d66",.65);
        }
        for(const node of el("borders").children) {
          stroke(node,m,node.getAttribute("stroke")+"c4",node.getAttribute("stroke-width"));
        }
        const selected=el("selection").querySelector('use[stroke="#ffffff"]');
        if(selected&&!follow) {
          const path=el(selected.getAttribute("href").slice(1));
          stroke(path,m,"#153f51c4",4.6);
          stroke(path,m,"#f4fcff",2.5);
        }
        // Cargo routes are already projected. Keep them below the truck
        // roofs while the accessible departure/arrival badges stay on top.
        const transform=new DOMMatrix([zoom,0,0,zoom,-left*zoom,-top*zoom]);
        for(const node of el("commerce").children){
          if(node.localName!=="path")continue;
          const dash=node.getAttribute("stroke-dasharray");
          ctx.setLineDash(dash?dash.split(" ").map(Number):[]);
          const matrix=node.hasAttribute("transform")
            ?transform.multiply(node.transform.baseVal.consolidate().matrix):transform;
          stroke(node,matrix,node.getAttribute("stroke"),Number(node.getAttribute("stroke-width")));
        }
      }
      gl.activeTexture(gl.TEXTURE1);
      gl.texImage2D(gl.TEXTURE_2D,0,gl.RGBA,gl.RGBA,gl.UNSIGNED_BYTE,layer);
      gl.activeTexture(gl.TEXTURE0);
      previous=stamp.join();
      layer.borders=el("borders")._html;
    }
    gl.useProgram(shader.id);
    gl.uniform1i(shader.ink,1);
    gl.bindVertexArray(null);
    gl.disable(gl.DEPTH_TEST);
    gl.enable(gl.BLEND);
    gl.blendFunc(gl.SRC_ALPHA,gl.ONE_MINUS_SRC_ALPHA);
    gl.drawArrays(gl.TRIANGLES,0,3);
    gl.disable(gl.BLEND);
  };
}

// What the player sees, in map coordinates at half a texel per map unit: their land and
// their allies' in red, the circles around their garrisons, columns and towers in green.
// Rust writes the same shapes into the SVG mask of the flat map.
function veilLayer(gl) {
  const canvas=document.createElement("canvas");
  canvas.width=1000;
  canvas.height=850;
  const ctx=canvas.getContext("2d");
  const texture=gl.createTexture();
  gl.activeTexture(gl.TEXTURE2);
  gl.bindTexture(gl.TEXTURE_2D,texture);
  gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_MIN_FILTER,gl.LINEAR);
  gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_MAG_FILTER,gl.LINEAR);
  gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_WRAP_S,gl.CLAMP_TO_EDGE);
  gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_WRAP_T,gl.CLAMP_TO_EDGE);
  gl.texImage2D(gl.TEXTURE_2D,0,gl.RGBA,1,1,0,gl.RGBA,gl.UNSIGNED_BYTE,new Uint8Array([255,255,0,255]));
  gl.activeTexture(gl.TEXTURE0);
  const paths=new Map();
  let previous=null;
  return ()=>{
    const node=el("veil");
    if(!node||node._html===undefined||node._html===previous)return;
    previous=node._html;
    ctx.setTransform(1,0,0,1,0,0);
    ctx.globalCompositeOperation="source-over";
    ctx.fillStyle="#000";
    ctx.fillRect(0,0,canvas.width,canvas.height);
    ctx.setTransform(.5,0,0,.5,500,425);
    ctx.globalCompositeOperation="lighter";
    ctx.fillStyle="#f00";
    for(const item of node.children){
      if(item.localName!=="use")continue;
      const id=item.getAttribute("href").slice(1);
      if(!paths.has(id))paths.set(id,new Path2D(el(id).getAttribute("d")));
      ctx.fill(paths.get(id),"evenodd");
    }
    for(const item of node.children){
      if(item.localName!=="circle")continue;
      const x=Number(item.getAttribute("cx")),y=Number(item.getAttribute("cy")),r=Number(item.getAttribute("r"));
      const fade=ctx.createRadialGradient(x,y,0,x,y,r);
      fade.addColorStop(0,"#0f0");
      fade.addColorStop(.7,"#0f0");
      fade.addColorStop(1,"#000");
      ctx.fillStyle=fade;
      ctx.beginPath();
      ctx.arc(x,y,r,0,Math.PI*2);
      ctx.fill();
    }
    gl.activeTexture(gl.TEXTURE2);
    gl.bindTexture(gl.TEXTURE_2D,texture);
    gl.texImage2D(gl.TEXTURE_2D,0,gl.RGBA,gl.RGBA,gl.UNSIGNED_BYTE,canvas);
    gl.activeTexture(gl.TEXTURE0);
  };
}

function renderer(gl,meshes,image) {
  const ground=program(gl,groundVertex,groundFragment);
  const object=program(gl,objectVertex,objectFragment);
  const particle=program(gl,particleVertex,particleFragment);
  const drawGround=patch(gl,ground);
  const objects=makeModels(gl,meshes);
  const lines=markings(gl);
  const sight=veilLayer(gl);
  const scatter=scenery(image);
  const cloud=gl.createVertexArray();
  gl.bindVertexArray(cloud);
  const mist=gl.createBuffer();
  gl.bindBuffer(gl.ARRAY_BUFFER,mist);
  bufferAttribute(gl,0,4,8,0);
  bufferAttribute(gl,1,4,8,4);
  gl.bindTexture(gl.TEXTURE_2D,gl.createTexture());
  gl.pixelStorei(gl.UNPACK_COLORSPACE_CONVERSION_WEBGL,gl.NONE);
  gl.texImage2D(gl.TEXTURE_2D,0,gl.RGB,gl.RGB,gl.UNSIGNED_BYTE,image);
  gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_MAG_FILTER,gl.LINEAR);
  gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_MIN_FILTER,gl.LINEAR);

  let view,items,banks,trees=[],interpolateUntil=0;
  return (now,dirty)=>{
    const stage=el("stage"), canvas=gl.canvas;
    if(dirty) {
      view=viewState(stage);
      items=anchors(view,meshes);
      banks=fogBanks(view);
      trees=deepTrees(view,scatter.land);
      sight();
      if(items.some(a=>a.animated))interpolateUntil=now+580;
    }
    const {w,h,local,left,top,pitch,zoom,c,s,fx,night}=view;
    const animated=fx&&!reduced.matches;
    const t=animated?now*.001:0;
    const ratio=Math.min(devicePixelRatio,1.75,Math.sqrt(2300000/(w*h)));
    const width=Math.round(w*ratio),height=Math.round(h*ratio);
    if(canvas.width!==width||canvas.height!==height){
      canvas.width=width;
      canvas.height=height;
      gl.viewport(0,0,width,height);
    }
    const activate=shader=>{
      gl.useProgram(shader.id);
      gl.uniform2f(shader.viewport,w,h);
      gl.uniform2f(shader.slope,pitch,Math.sqrt(1-pitch*pitch));
      if(shader.turn)gl.uniform2f(shader.turn,c,s);
      if(shader.frame)gl.uniform3f(shader.frame,left,top,zoom);
      if(shader.time)gl.uniform1f(shader.time,t);
      if(shader.night)gl.uniform1f(shader.night,night&&fx?1:0);
      if(shader.local)gl.uniform1i(shader.local,local);
      if(shader.relief)gl.uniform1f(shader.relief,view.relief);
      if(shader.veiling)gl.uniform1f(shader.veiling,view.veiling);
      if(shader.veil)gl.uniform1i(shader.veil,2);
    };
    gl.enable(gl.DEPTH_TEST);
    gl.clearColor(.027,.16,.265,1);
    gl.clear(gl.COLOR_BUFFER_BIT|gl.DEPTH_BUFFER_BIT|gl.STENCIL_BUFFER_BIT);
    activate(ground);
    gl.uniform1i(ground.natural,view.natural);
    gl.uniform3fv(ground.palette,view.palette);
    gl.uniform1f(ground.cells,view.cells);
    drawGround(view);
    activate(object);
    addTerrainDetails(objects,view,scatter,trees);
    objects.draw(object);
    lines(view,ratio);
    activate(object);

    // Keep the command pieces readable even on the far side of a ridge.
    gl.clear(gl.DEPTH_BUFFER_BIT);
    const points=[];
    const root=stage.getBoundingClientRect();
    for(const a of items){
      if(a.animated&&now<=interpolateUntil){
        const m=a.element.getScreenCTM();
        if(m){a.x=m.e-root.left;a.y=m.f-root.top}
      }
      const {x,y,key,angle,unit,chosen}=a;
      const size=a.size*(a.muted ? .63 : 1);
      const bob=animated&&/^(myacht|mcruiser|mship|mhotair|mballoons|rig4)$/.test(key)
        ?Math.sin(t*1.6+x*.02)*size*4:0;
      const z=y/pitch;
      objects.add(key,x,bob,z,size,angle);
      if(unit && (key==="msoldier"||key==="mrival")){
        for(const side of [-1,1])objects.add(key,x+side*35*size,0,z-12*size,size*.76,angle+.15*side);
      }
      if(chosen || (a.key==="mrome" && size>.8)){
        for(let i=0;i<78;i++){
          const theta=i*Math.PI/39+t*.32;
          const radius=(unit?56:75)*size;
          points.push(x+Math.cos(theta)*radius,1,z+Math.sin(theta)*radius,3.8,.46,1,.95,.87);
        }
      }
      if(fx)dust(points,a,t,pitch);
    }
    // A stencil prevents overlapping triangles from darkening a shadow
    // more than once. Vehicle and building silhouettes turn with them.
    gl.disable(gl.DEPTH_TEST);
    gl.enable(gl.BLEND);
    gl.blendFunc(gl.SRC_ALPHA,gl.ONE_MINUS_SRC_ALPHA);
    gl.enable(gl.STENCIL_TEST);
    gl.stencilFunc(gl.EQUAL,0,255);
    gl.stencilOp(gl.KEEP,gl.KEEP,gl.INCR);
    objects.draw(object,true);
    gl.disable(gl.STENCIL_TEST);
    gl.disable(gl.BLEND);
    gl.enable(gl.DEPTH_TEST);
    objects.draw(object);
    for(const bank of banks){
      for(let i=0;i<14;i++){
        const phase=bank.seed+i*2.4;
        const x=bank.x+(i-7)*12+26*Math.sin(t*.12+phase*.06);
        const z=bank.y/pitch+26*Math.cos(phase);
        points.push(x,18+10*Math.sin(phase+t*.16),z,64+29*Math.cos(phase),.91,.96,1.,bank.alpha);
      }
    }
    if(fx && local) {
      for(let i=0;i<95;i++){
        const f=(t*.075+i*.619)%1;
        points.push((i*179+t*9)%w,f*70,(i*137%h)/pitch,4,1,.93,.52,.9*Math.sin(f*Math.PI));
      }
    }
    if(points.length){
      activate(particle);
      gl.enable(gl.BLEND);
      gl.depthMask(false);
      gl.bindVertexArray(cloud);
      gl.bindBuffer(gl.ARRAY_BUFFER,mist);
      gl.bufferData(gl.ARRAY_BUFFER,new Float32Array(points),gl.DYNAMIC_DRAW);
      gl.uniform1f(particle.ratio,ratio);
      gl.drawArrays(gl.POINTS,0,points.length/8);
      gl.disable(gl.BLEND);
      gl.depthMask(true);
    }
    return animated||now<interpolateUntil;
  };
}

export async function startScene(meshes) {
  const stage=el("stage"),canvas=el("world");
  const fallback=()=>{delete stage.dataset.scene};
  try {
    const gl=canvas.getContext("webgl2",{alpha:false,antialias:true,stencil:true});
    if(!gl)return;
    const image=new Image();
    image.src="/landscape.png";
    await image.decode();
    let draw=renderer(gl,meshes,image);
    let dirty=true,queued=false,last=-Infinity;
    function schedule(){
      if(queued||document.hidden||gl.isContextLost())return;
      queued=true;
      requestAnimationFrame(frame);
    }
    function refresh(){dirty=true;schedule()}
    function frame(now) {
      queued=false;
      if(gl.isContextLost()||document.hidden)return;
      if(stage.dataset.tilt!=="true"&&stage.dataset.local!=="true"){
        fallback();
        return;
      }
      if(!dirty&&now-last<32)return schedule();
      try {
        const more=draw(now,dirty);
        if(dirty&&gl.getError()!==gl.NO_ERROR)throw Error("Unable to draw the terrain");
        stage.dataset.scene="live";
        dirty=false;
        last=now;
        if(more)schedule();
      } catch(error) {
        fallback();
        console.warn("Using the atlas renderer",error);
      }
    }
    const observer=new MutationObserver(refresh);
    for(const id of ["map","field"])observer.observe(el(id),{childList:true,subtree:true,attributes:true,attributeFilter:["viewBox","data-fx","data-night","data-fog"]});
    observer.observe(stage,{attributes:true,attributeFilter:["data-local","data-tilt","data-bearing","data-pitch","data-follow","data-natural"]});
    observer.observe(document.body,{attributes:true,attributeFilter:["data-build","data-mode"]});
    new ResizeObserver(refresh).observe(stage);
    reduced.addEventListener("change",refresh);
    document.addEventListener("visibilitychange",refresh);
    canvas.addEventListener("webglcontextlost",event=>{event.preventDefault();fallback()});
    canvas.addEventListener("webglcontextrestored",()=>{
      draw=renderer(gl,meshes,image);
      refresh();
    });
    schedule();
  } catch(error){
    fallback();
    console.warn("Using the atlas renderer",error);
  }
}
