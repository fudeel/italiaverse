// Every figure, tree, building and vehicle: one shader, many copies of each mesh, the light of
// the day and the way a marker of the game turns into troops. The map of the game and the
// flight over Italy on the home page draw with the same models.
import {camera,light,veil,layout,smooth} from "./camera.js";
import {visible} from "./terrain.js";
import {smoke,fire,shells,fireworks,wake,trail} from "./life.js";

const STRIDE=13; // floats per instance: place, size, turn, step, gait, hue, seed, lift

// Moving parts are marked in Rust: each vertex names its joint and the joint's pivot.
export const objectVertex=`${camera}${light}${veil}
layout(location=0) in vec4 vertex;  // XYZ, packed 24-bit RGB
layout(location=1) in vec4 rig;     // joint, pivot
layout(location=2) in vec4 origin;  // place and size, in the world or on the screen
layout(location=3) in vec4 pose;    // cos and sin of heading, step, gait
layout(location=4) in vec4 hue;     // cloth color, seed
layout(location=5) in float lift;
uniform bool placed;
uniform bool secret;    // buildings and fields leave the map where nobody sees them
uniform bool shadow;
uniform bool outline;   // figures all in their hue, drawn around the real ones
uniform vec2 nudge;     // how far beside them, in pixels
out vec3 at;
out float height;
flat out vec4 paint;
flat out float seed;
flat out float cold;
flat out float gloom;
vec2 spin(vec2 p, float a) { float c=cos(a), s=sin(a); return mat2(c,s,-s,c)*p; }
void main() {
    int bits = int(vertex.w), joint = int(rig.x+.5);
    paint = vec4(vec3(bits>>16,(bits>>8)&255,bits&255)/255.,0.);
    vec3 v = vertex.xyz, hub = rig.yzw;
    float walk = pose.w<1.5 ? min(pose.w,1.) : 0., act = pose.w>1.5 ? 1. : 0.;
    float t = time+hue.w*20.;
    if(joint==1||joint==2) {          // legs
        float side = joint==1 ? 1. : -1.;
        v.xy = hub.xy+spin(v.xy-hub.xy,side*walk*.62*sin(pose.z));
    } else if(joint==3||joint==4) {   // arms, the right one works
        float side = joint==3 ? -1. : 1.;
        float swing = side*walk*.5*sin(pose.z);
        if(joint==4 && act>0.) swing = -.55+1.15*pow(abs(sin(t*2.6)),2.);
        v.xy = hub.xy+spin(v.xy-hub.xy,swing);
    } else if(joint==5) {             // turning slowly on a mast
        v.xz = hub.xz+spin(v.xz-hub.xz,t*.8);
    } else if(joint==6) {             // sails and fans facing +x
        v.yz = hub.yz+spin(v.yz-hub.yz,t*.9);
    } else if(joint==7) {             // barrels recoil when they fire
        float kick = act*exp(-7.*fract(t*.55));
        v.x -= kick*9.;
    } else if(joint==8) {             // leaves in the wind
        float bend = v.y*.028;
        v.x += bend*sin(time*1.4+origin.x*.31+origin.z*.17);
        v.z += bend*.6*sin(time*1.1+origin.z*.27);
    } else if(joint==9||joint==16) {  // cloth in the wind, dyed with the hue
        float free = length(v.xz-hub.xz);
        v.z += free*.17*sin(free*.16-t*4.6);
        v.y += free*.05*sin(free*.12-t*3.3);
        if(joint==9) paint.rgb = hue.rgb;
    } else if(joint==10) {            // windows light up at night
        paint.a = step(fract(hue.w*7.3+hub.x*.37+hub.y*.21),.72)*smoothstep(.35,.75,night);
    } else if(joint==11) {            // nodding beam
        v.xy = hub.xy+spin(v.xy-hub.xy,.24*sin(t*1.5));
    } else if(joint==12||joint==19) { // dyed with the hue
        paint.rgb = hue.rgb;
    } else if(joint==13) {            // wheels
        v.xy = hub.xy+spin(v.xy-hub.xy,-pose.z*walk*1.4);
    } else if(joint==14) {            // flames and lamps
        paint.a = 1.;
    } else if(joint==17) {            // sparks take the hue and glow
        paint = vec4(hue.rgb,1.);
    } else if(joint==18) {            // wings beat, then glide
        float beat = sin(time*9.+hue.w*40.)*smoothstep(-.35,.25,sin(time*.8+hue.w*30.));
        v.yz = hub.yz+spin(v.yz-hub.yz,sign(hub.z)*(.12+.62*beat));
    }
    if(outline) paint.rgb = hue.rgb;
    if(joint>0 && joint<5 || joint==15 || joint==19) v.y += abs(sin(pose.z))*walk*2.2;
    height = v.y;
    seed = hue.w;
    gloom = placed ? dark(origin.xz) : 0.;
    cold = origin.y+5.5*smoothstep(420.,-460.,origin.z);
    vec3 p;
    if(placed) {
        v.xz = rotateXZ(v.xz,pose.xy);
        // Trees rise from the ground as the camera comes closer.
        float grow = lift>0. ? smoothstep(lift,lift*1.45,frame.z) : 1.;
        p = world(origin.xyz+v*origin.w*grow);
    } else {
        v.xz = rotateXZ(v.xz,pose.xy);
        p = origin.xyz+v*origin.w;
    }
    at = p;
    gl_Position = shadow ? umbra(p) : project(p);
    gl_Position.xy += 2.*nudge/viewport;
    if(secret && gloom>.5) gl_Position = vec4(2.,2.,2.,1.);
}`;

export const objectFragment=`${camera}${light}${veil}
in vec3 at;
in float height;
flat in vec4 paint;
flat in float seed;
flat in float cold;
flat in float gloom;
uniform bool shadow;
uniform bool hidden;
uniform bool outline;
uniform float winter;
uniform float leafy;
uniform float tall;
out vec4 color;
void main() {
    if(shadow) return;
    if(outline) { color=vec4(paint.rgb,1.); return; }
    if(hidden) { color=vec4(mix(paint.rgb,vec3(.72,.95,1.),.6),.42); return; }
    vec3 n = normalize(cross(dFdx(at),dFdy(at)));
    if(dot(n.yz,slope)<0.) n = -n;
    vec3 base = paint.rgb*(.94+.12*seed);
    // Leaves turn towards autumn, and upward facets hold snow in winter.
    if(leafy>0.) {
        base = mix(base,base*vec3(1.12,1.,.76),seed*.5*leafy);
        base = mix(base,vec3(.90,.94,.98),step(.45,n.y)*leafy*step(10.2-winter*3.6+seed*2.4,cold));
    }
    base *= mix(.80,1.,smoothstep(0.,tall,height));
    vec3 rgb = illuminate(base,n,sunlit(at,n));
    float rim = pow(max(0.,1.-dot(n,vec3(0.,slope))),3.);
    rgb += rim*.10*skylight;
    rgb = mix(rgb,vec3(1.,.80,.42)*(paint.a>.99?max(paint.rgb*1.15,vec3(.2)):vec3(1.)),paint.a);
    color = vec4(gloomy(rgb,gloom),1.);
}`;

// The outline by side: the player's own, friends and enemies. Under the pointer there are also the
// troops of everybody else, and buildings without a side. The same colors are in style.css.
export const GLOW={ours:[.20,.90,.44],friend:[.24,.58,1],foe:[1,.25,.24],other:[.93,.96,1],place:[.42,.85,1]};
export function color(hex) {
  const v=parseInt((hex||"#d9e4ea").slice(1),16);
  return [(v>>16)/255,(v>>8&255)/255,(v&255)/255];
}

// One mesh, many copies. Fixed scenery stays on the GPU, sorted into blocks for culling.
export function makeModels(gl,meshes) {
  const models=new Map();
  for(const [name,mesh] of meshes) {
    const vertices=gl.createBuffer();
    gl.bindBuffer(gl.ARRAY_BUFFER,vertices);
    gl.bufferData(gl.ARRAY_BUFFER,mesh.vertices,gl.STATIC_DRAW);
    let tall=0;
    for(let i=1;i<mesh.vertices.length;i+=8)tall=Math.max(tall,mesh.vertices[i]);
    models.set(name,{vertices,tall,count:mesh.vertices.length/8});
  }
  const bind=(model,instances)=>{
    const vao=gl.createVertexArray();
    gl.bindVertexArray(vao);
    gl.bindBuffer(gl.ARRAY_BUFFER,model.vertices);
    layout(gl,32,0,0,[[0,4],[1,4]]);
    gl.bindBuffer(gl.ARRAY_BUFFER,instances);
    layout(gl,STRIDE*4,0,1,[[2,4],[3,4],[4,4],[5,1]]);
    gl.bindVertexArray(null);
    return vao;
  };
  const leafy=/^(grove|pine|oak|cypress|parasol|olive|vines|bush)/;
  const natural=/^(grove|pine|oak|cypress|parasol|olive|palm|bush|rock|volcano)/;
  const batch=()=>{
    const lists=new Map();
    return {
      add(name,x,y,z,size,angle,{step=0,gait=0,hue=[.85,.9,.92],seed=0,lift=0}={}) {
        let list=lists.get(name);
        if(!list) {
          if(!models.has(name))return;
          const instances=gl.createBuffer();
          lists.set(name,list={instances,vao:bind(models.get(name),instances),data:[]});
        }
        list.data.push(x,y,z,size,Math.cos(angle),Math.sin(angle),step,gait,...hue,seed,lift);
      },
      upload() {
        for(const list of lists.values()) {
          list.total=list.data.length/STRIDE;
          if(list.total) {
            gl.bindBuffer(gl.ARRAY_BUFFER,list.instances);
            gl.bufferData(gl.ARRAY_BUFFER,new Float32Array(list.data),gl.DYNAMIC_DRAW);
          }
          list.data.length=0;
        }
      },
      draw(shader) {
        gl.uniform1i(shader.placed,0);
        gl.uniform1i(shader.secret,0);
        gl.uniform1f(shader.leafy,0);
        for(const [name,{vao,total}] of lists) {
          if(!total)continue;
          const {count,tall}=models.get(name);
          gl.uniform1f(shader.tall,tall*.45);
          gl.bindVertexArray(vao);
          gl.drawArraysInstanced(gl.TRIANGLES,0,count,total);
        }
      }
    };
  };
  // Scenery: [{type,x,y,z,size,angle,seed,lift,hue}] in map units.
  const fixed=list=>{
    const BLOCK=140,FAR=3.3,sets=[];
    const groups=Map.groupBy(list.filter(a=>models.has(a.type)),a=>a.type);
    for(const [name,items] of groups) {
      const key=a=>Math.floor((a.z+850)/BLOCK)*100+Math.floor((a.x+1000)/BLOCK);
      items.sort((a,b)=>key(a)-key(b));
      const data=new Float32Array(items.length*STRIDE),blocks=[];
      items.forEach((a,i)=>{
        data.set([a.x,a.y,a.z,a.size,Math.cos(a.angle),Math.sin(a.angle),0,0,...(a.hue||[.8,.3,.22]),a.seed??0,a.lift??0],i*STRIDE);
        const k=key(a);
        if(blocks.at(-1)?.k!==k)blocks.push({k,first:i,count:0,lift:9,r:BLOCK/2+12,top:20,
          x:(k%100+.5)*BLOCK-1000,z:(Math.floor(k/100)+.5)*BLOCK-850});
        const block=blocks.at(-1);
        block.count++;
        block.lift=Math.min(block.lift,a.lift??0);
      });
      const buffer=gl.createBuffer(),model=models.get(name),lean=models.get(name+"-far");
      gl.bindBuffer(gl.ARRAY_BUFFER,buffer);
      gl.bufferData(gl.ARRAY_BUFFER,data,gl.STATIC_DRAW);
      sets.push({buffer,blocks,leaves:leafy.test(name),secret:!natural.test(name),low:/^(bush|rock|hay|sheep|crops|vines|site)/.test(name),
        near:{...model,vao:bind(model,buffer)},far:lean&&{...lean,vao:bind(lean,buffer)}});
    }
    return {
      draw(shader,view,shadow=false) {
        gl.uniform1i(shader.placed,1);
        for(const {near,far,buffer,blocks,leaves,secret,low} of sets) {
          if(shadow&&low&&view.zoom<FAR)continue;
          const {vao,tall,count}=view.zoom<FAR&&far||near;
          let bound=false;
          for(const block of blocks) {
            if(block.lift>view.zoom||!visible(view,block))continue;
            if(!bound) {
              gl.bindVertexArray(vao);
              gl.bindBuffer(gl.ARRAY_BUFFER,buffer);
              gl.uniform1f(shader.tall,tall*.45);
              gl.uniform1f(shader.leafy,leaves?1:0);
              gl.uniform1i(shader.secret,secret?1:0);
              bound=true;
            }
            layout(gl,STRIDE*4,block.first*STRIDE*4,1,[[2,4],[3,4],[4,4],[5,1]]);
            gl.drawArraysInstanced(gl.TRIANGLES,0,count,block.count);
          }
        }
      },
      free() {
        for(const {buffer,near,far} of sets) {
          gl.deleteBuffer(buffer);
          for(const model of [near,far])if(model)gl.deleteVertexArray(model.vao);
        }
      }
    };
  };
  return {batch,fixed,tall:name=>models.get(name).tall};
}

// The sun crosses the sky with the campaign clock, and its light warms near the horizon.
export function daylight(hour,yaw) {
  const day=smooth(5.2,7.4,hour)*(1-smooth(18.6,20.8,hour));
  const arc=Math.max(0,Math.min(1,(hour-5.5)/15));
  const dir=day>.02?[.86*Math.cos(Math.PI*arc),.62+.34*Math.sin(Math.PI*arc),-.34]:[-.5,.86,-.36];
  const low=1-smooth(.62,.86,dir[1]);
  const c=Math.cos(yaw),s=Math.sin(yaw),l=Math.hypot(...dir);
  const mix=(a,b,t)=>a.map((v,i)=>v+(b[i]-v)*t);
  const sun=mix([1.62,1.50,1.26],[1.72,1.22,.76],low);
  return {
    sun:[(dir[0]*c-dir[2]*s)/l,dir[1]/l,(dir[0]*s+dir[2]*c)/l],
    sunlight:mix([.37,.45,.68],sun,day),
    skylight:mix([.31,.39,.62],mix([.60,.70,.86],[.62,.60,.72],low),day),
    night:1-day
  };
}

export function shadowMap(gl,size) {
  const texture=gl.createTexture(),target=gl.createFramebuffer();
  gl.activeTexture(gl.TEXTURE3);
  gl.bindTexture(gl.TEXTURE_2D,texture);
  gl.texStorage2D(gl.TEXTURE_2D,1,gl.DEPTH_COMPONENT24,size,size);
  gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_COMPARE_MODE,gl.COMPARE_REF_TO_TEXTURE);
  gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_MAG_FILTER,gl.LINEAR);
  gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_MIN_FILTER,gl.LINEAR);
  gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_WRAP_S,gl.CLAMP_TO_EDGE);
  gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_WRAP_T,gl.CLAMP_TO_EDGE);
  gl.activeTexture(gl.TEXTURE0);
  gl.bindFramebuffer(gl.FRAMEBUFFER,target);
  gl.framebufferTexture2D(gl.FRAMEBUFFER,gl.DEPTH_ATTACHMENT,gl.TEXTURE_2D,texture,0);
  gl.drawBuffers([gl.NONE]);
  gl.readBuffer(gl.NONE);
  gl.bindFramebuffer(gl.FRAMEBUFFER,null);
  return {target,size,free(){gl.deleteFramebuffer(target);gl.deleteTexture(texture)}};
}

// Turn one marker into the figures it stands for.
export function muster(pieces,points,a,t,view,animated) {
  const {key,x,hue,seed,chosen}=a;
  const size=a.size*(a.muted?.63:1)*(a.battle?1.2:1)*(a.hot?1.1:1),z=a.y/view.pitch-(a.troop&&!a.vehicle&&!a.battle?16*a.size:0);
  const moving=a.animated&&animated,siege=!!a.battle,fighting=a.battle?.dataset.battle==="true";
  const foot=/^m(soldier|rival|ranger)$/.test(key);
  const angle=siege&&a.troop?0:a.angle;
  const gait=fighting||a.element.classList.contains("work")?2:moving?1:0,step=moving?t*8.5:0;
  const c=Math.cos(angle),s=Math.sin(angle);
  const put=(name,dx,dz,k=1,turn=0,more={})=>
    pieces.add(name,x+(dx*c-dz*s)*size,0,z+(dx*s+dz*c)*size,size*k,angle+turn,{hue,gait,seed,...more});
  if(a.troop) {
    // Men in front, armor behind them, guns at the rear. Feet fall out of step.
    const [infantry,tanks,guns,rangers=0,boats=0]=a.army&&a.army.some(n=>n)?a.army:
      {mcavalry:[0,2,0],mcannon:[0,0,2],mranger:[0,0,0,3],mamphibian:[0,0,0,0,2]}[key]||[3,0,0];
    const men=infantry+rangers,armor=tanks+boats;
    const alone=!armor&&!guns,rank=key==="mrival"?key:"msoldier";
    const squad=!men?0:alone?Math.min(6,2+men):Math.min(4,1+men);
    const lines=alone?[[28,0],[4,-34],[4,34],[-34,-18],[-34,18],[52,-30]]:[[62,-24],[60,26],[38,-58],[36,58]];
    // Every kind shows up in its share, and at least once.
    const share=(part,all,n)=>!part?0:part===all?n:Math.min(n-1,Math.max(1,Math.round(n*part/all)));
    const hoods=share(rangers,men,squad),line=Math.min(2,armor),wet=share(boats,armor,line);
    lines.slice(0,squad).forEach(([dx,dz],i)=>
      put(i<squad-hoods?rank:"mranger",dx,dz,alone?.76:.62,siege?0:.16*Math.sin(i*2.4),{step:step+i*1.7,seed:(seed+i*.23)%1}));
    for(const [kind,count,dx] of [["mcavalry",line,men?0:18],["mcannon",Math.min(2,guns),armor?-72:men?-22:0]])
      for(let i=0;i<count;i++)put(kind==="mcavalry"&&i>=line-wet?"mamphibian":kind,dx-(i?10:0),count>1?(i?32:-32):0,men||armor&&guns||count>1?.70:.95,0,{step,seed:(seed+i*.4)%1});
    if(a.element.dataset.hue) {
      pieces.add("mbanner",x-22*size-8,0,z-24*size,.40+size*.42,.12,{hue,seed});
      if(!fighting)pieces.add("mring",x,1,z,(alone?72:98)*size,0,{hue:GLOW[a.side]||hue.map(v=>.25+.75*v)});
    }
    if(fighting) {
      // The defenders hold the other side of the field.
      const foe=color(a.battle.dataset.foe||"#5b6b86");
      [[150,-30],[160,12],[186,-8],[182,36]].forEach(([dx,dz],i)=>
        put("mrival",dx,dz,.78,Math.PI,{hue:foe,seed:(seed+i*.31)%1}));
      const k=size*1.5;
      for(const [side,from] of [[1,34],[-1,146]])for(let i=0;i<3;i++) {
        const shot=(t*.9+i*.37+(side<0?.5:0)+seed)%1,row=(i-1)*24;
        if(shot<.09)pieces.add("spark",x+(from+side*22)*size,44*size,z+row*size,6*size,t,{hue:[1,.85,.4]});
        else if(shot<.30)points.push(x+(from+side*(22+(shot-.09)*380))*size,42*size,z+row*size,4.5,1,.93,.6,1);
      }
      shells(pieces,[x+92*size,z],t,k,seed);
      smoke(pieces,[x+150*size,4,z-40*size],t,{count:11,rise:170*k,size:23*k,drift:64*k,spread:9*k,speed:.11,from:[.20,.19,.20],to:[.66,.64,.63],seed});
      smoke(pieces,[x+60*size,4,z+34*size],t,{count:8,rise:120*k,size:15*k,drift:44*k,spread:7*k,speed:.13,from:[.26,.24,.23],to:[.72,.70,.68],seed:seed+.4});
      fire(pieces,[x+150*size,2,z-40*size],t,9*k,seed);
      fire(pieces,[x+60*size,2,z+36*size],t,7*k,seed+.3);
    } else if(siege) {
      smoke(pieces,[x+70*size,2,z-20*size],t,{count:6,rise:80*size,size:11*size,drift:28*size,spread:5*size,seed});
      fire(pieces,[x+70*size,1,z-20*size],t,7*size,seed);
    } else if(moving&&!foot)trail(pieces,x,z,angle,size,t);
  } else {
    const afloat=/^(myacht|mcruiser|mship|msiegeship|rig4)$/.test(key),aloft=/^m(hotair|balloons)$/.test(key);
    const y=animated?(afloat?Math.sin(t*1.5+seed*9)*size*1.6-1.5:aloft?(Math.sin(t*.8+seed*9)+1)*size*9:0):0;
    if(/^m(worker|farmer|logger|mason)$/.test(key)&&a.vehicle) {
      for(const [i,[dx,dz]] of [[20,0],[-12,-22],[-14,24]].entries())
        put(["mworker","mmason","mlogger"][i],dx,dz,.86,0,{step:step+i*2.1,seed:(seed+i*.3)%1});
    } else pieces.add(key,x,y,z,size,angle,{hue,seed,step,gait});
    if(afloat)wake(points,x,z,angle,size,t,moving?1.6:.5);
    else if(moving&&!/^mworker$/.test(key))trail(pieces,x,z,angle,size,t);
    if(key==="mworks")for(const [i,[dx,dy,dz]] of [[9,72,-20],[22,60,-14],[34,51,-22]].entries())
      smoke(pieces,[x+(dx*c-dz*s)*size,dy*size,z+(dx*s+dz*c)*size],t,{count:6,rise:86*size,size:12*size,drift:52*size,spread:2*size,speed:.12,from:[.40,.37,.33],to:[.76,.73,.66],seed:i*.27});
    // A port under attack burns between the bursts, and its ruins go on smoking.
    if(fighting) {
      shells(pieces,[x,z],t,size*1.5,seed);
      smoke(pieces,[x-20*size,8*size,z],t,{count:9,rise:150*size,size:20*size,drift:52*size,spread:8*size,speed:.12,from:[.20,.19,.20],to:[.66,.64,.63],seed});
      fire(pieces,[x-18*size,4*size,z+10*size],t,9*size,seed);
    } else if(key==="mruins")smoke(pieces,[x-20*size,4*size,z],t,{count:5,rise:80*size,size:11*size,drift:30*size,spread:5*size,speed:.10,seed});
    if(key==="mfoundry")smoke(pieces,[x+(24*c+18*s)*size,64*size,z+(24*s-18*c)*size],t,{count:5,rise:70*size,size:9*size,drift:30*size,spread:2*size});
    if(key==="mballoons"&&animated)fireworks(pieces,[x+50*size,z],t,size*1.7,seed);
  }
  if(chosen||a.hot)ring(points,x,z,(a.troop?66:75)*size,t,view,1,a.hot&&!chosen?GLOW[a.hot]:undefined);
}
// Lights that circle whatever is selected.
export function ring(points,x,z,r,t,view,alpha,hue=[1,.97,.80]) {
  const n=Math.round(Math.min(30,Math.max(12,r*.2)))*4;
  for(let i=0;i<n;i++) {
    const theta=i*Math.PI*2/n+t*.5,pulse=1+.05*Math.sin(t*3);
    const u=x+Math.cos(theta)*r*pulse,v=z+Math.sin(theta)*r*pulse;
    points.push(u,view.rise(u,v)+4,v,i%4?8:14,...hue,alpha);
  }
}
