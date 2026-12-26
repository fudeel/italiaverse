// Everything that moves on its own: smoke, fire, fireworks, wakes, mist, clouds,
// gulls, boats and road traffic. Positions are functions of time, so nothing piles up.
import {camera,program,layout,hash,smooth} from "./camera.js";

export function particles(gl) {
  const shader=program(gl,`${camera}
    layout(location=0) in vec4 source;
    layout(location=1) in vec4 tint;
    uniform float ratio;
    out vec4 rgba;
    void main() {
      gl_Position=project(source.xyz);
      gl_PointSize=source.w*ratio;
      rgba=tint;
    }`,`
    in vec4 rgba;
    out vec4 color;
    void main() {
      float r=length(gl_PointCoord-.5)*2.;
      color=vec4(rgba.rgb,rgba.a*(1.-smoothstep(.04,1.,r)));
    }`);
  const vao=gl.createVertexArray(),buffer=gl.createBuffer();
  gl.bindVertexArray(vao);
  gl.bindBuffer(gl.ARRAY_BUFFER,buffer);
  layout(gl,32,0,0,[[0,4],[1,4]]);
  gl.bindVertexArray(null);
  return {shader,draw(points,ratio) {
    gl.bindVertexArray(vao);
    gl.bindBuffer(gl.ARRAY_BUFFER,buffer);
    gl.bufferData(gl.ARRAY_BUFFER,new Float32Array(points),gl.DYNAMIC_DRAW);
    gl.uniform1f(shader.ratio,ratio);
    gl.drawArrays(gl.POINTS,0,points.length/8);
  }};
}
const TAU=Math.PI*2;
const fract=v=>v-Math.floor(v);
const wave=t=>1-Math.abs(fract(t)*2-1);

// World position to view space, as the shaders do it.
function lens(view) {
  const {c,s,left,top,zoom,pitch}=view;
  return (x,y,z)=>[(x*c-z*s-left)*zoom,y*zoom,(x*s+z*c-top/pitch)*zoom];
}
function inside(view,[x,y,z],margin) {
  const v=z*view.pitch-y*Math.sqrt(1-view.pitch**2);
  return x>-margin&&x<view.w+margin&&v>-margin&&v<view.h+margin;
}

// Faceted puffs swell as they rise and shrink away. They need no transparency.
export function smoke(pieces,[x,y,z],t,{count=7,rise=60,size=9,drift=26,spread=4,speed=.16,from=[.34,.33,.34],to=[.80,.80,.80],seed=0}) {
  for(let i=0;i<count;i++) {
    const u=fract(t*speed+i/count+seed),k=size*Math.sin(Math.PI*Math.pow(u,.62))*(.55+.75*u);
    if(k<.4)continue;
    const a=i*2.4+seed*9;
    pieces.add("puff",x+drift*u*u+Math.sin(a+u*3)*spread*(1+u*2),y+rise*u,z+Math.cos(a+u*2)*spread*(1+u),k,a+u*2,
      {hue:from.map((v,j)=>v+(to[j]-v)*Math.min(1,u*1.5)),seed:fract(i*.37)});
  }
}
export function fire(pieces,[x,y,z],t,size,seed=0) {
  for(let i=0;i<5;i++) {
    const u=fract(t*1.3+i*.2+seed),a=i*2.4+seed*7;
    pieces.add("spark",x+Math.cos(a)*size*.7,y+size*2.3*u,z+Math.sin(a)*size*.5,size*(1-u)*.85,a,{hue:[1,.86-.55*u,.22-.12*u]});
  }
}
// Rounds land around a fight: a flash, flying earth and a ring of dust.
export function shells(pieces,[x,z],t,k,seed) {
  for(let i=0;i<4;i++) {
    const beat=t*.42+i*.27+seed,n=Math.floor(beat),u=fract(beat);
    const px=x+(hash(n,i*7)-.5)*150*k,pz=z+(hash(n,i*7+3)-.5)*92*k;
    if(u<.10) {
      pieces.add("spark",px,6*k,pz,(9-60*u)*k,n,{hue:[1,.96,.72]});
      for(let j=0;j<5;j++) {
        const a=j*TAU/5+n*2,r=(5+90*u)*k;
        pieces.add("spark",px+Math.cos(a)*r,(7+60*u*(j%2+1))*k,pz+Math.sin(a)*r,(5.5-45*u)*k,a,{hue:[1,.62,.20]});
      }
    }
    if(u<.55)for(let j=0;j<6;j++) {
      const a=j*TAU/6+n,r=(8+70*u)*k;
      pieces.add("puff",px+Math.cos(a)*r,(70*u-150*u*u)*k+3,pz+Math.sin(a)*r*.8,(5.5-9*u)*k,a,{hue:[.42,.33,.25]});
    }
  }
}
export function fireworks(pieces,[x,z],t,k,seed) {
  const colors=[[1,.83,.36],[1,.38,.48],[.45,.86,1],[.74,.55,1],[.5,1,.70]];
  for(let j=0;j<3;j++) {
    const beat=t*.30+j/3+seed,n=Math.floor(beat),u=fract(beat);
    const px=x+(hash(n,j)-.5)*130*k,top=(120+hash(n,j+9)*50)*k;
    if(u<.28) {
      pieces.add("spark",px,top*u/.28,z,2.4*k,0,{hue:[1,.9,.6]});
      continue;
    }
    const f=(u-.28)/.72,hue=colors[(n+j*2)%5];
    for(let i=0;i<22;i++) {
      const y=1-2*(i+.5)/22,r=Math.sqrt(1-y*y),a=i*2.4,d=62*k*(1-(1-f)**3);
      pieces.add("spark",px+d*r*Math.cos(a),top+d*y-34*k*f*f,z+d*r*Math.sin(a),3.6*k*(1-f)**.7,a,{hue});
    }
  }
}
export function wake(points,x,z,angle,k,t,speed=1) {
  const c=Math.cos(angle),s=Math.sin(angle);
  for(let i=0;i<18;i++) {
    const u=fract(t*.5*speed+i*.618),side=i%2?1:-1;
    const back=(-34-u*70)*k,out=side*(7+u*24)*k;
    points.push(x+back*c-out*s,.6,z+back*s+out*c,(6+u*12)*k,.93,1,1,(1-u)*.55);
  }
}
export function trail(pieces,x,z,angle,k,t) {
  const c=Math.cos(angle),s=Math.sin(angle);
  for(let i=0;i<7;i++) {
    const u=fract(t*.9+i/7),back=(-42-u*46)*k,out=(i%2?1:-1)*(9+u*9)*k;
    pieces.add("puff",x+back*c-out*s,(3+u*14)*k,z+back*s+out*c,(2.5+7*Math.sin(Math.PI*u))*k,i,{hue:[.84,.76,.60]});
  }
}

// Life that belongs to the place, not to the game: it never blocks or explains anything.
export function wildlife(map,roads,lanes,buoys,volcanoes,towns) {
  const boats=[],gulls=[],clouds=[];
  for(let i=0;i<900&&(boats.length<34||gulls.length<46);i++) {
    const x=hash(i,71)*1040-520,z=hash(i,72)*1300-600,d=map.shore(x,z);
    if(d<-11&&d>-90&&boats.length<34)boats.push({x,z,r:4+hash(i,73)*9,turn:hash(i,74)>.5?1:-1,phase:hash(i,75)*TAU});
    else if(Math.abs(d)<7&&map.id(x,z)!==1&&gulls.length<46)gulls.push({x,z,r:4+hash(i,76)*7,phase:hash(i,77)*TAU,n:2+Math.floor(hash(i,78)*4)});
  }
  for(let i=0;i<30;i++)clouds.push({x:hash(i,81)*1900-950,z:-760+1500*(i+.5)/30,size:.7+hash(i,83)*.8,speed:1.5+hash(i,84)*1.5});
  // Cars and ships wander along a fixed chain of roads or lanes, there and back.
  const wander=(lines,count,legs,salt)=>{
    const key=([x,z])=>Math.round(x*4)+","+Math.round(z*4),exits=new Map(),trips=[];
    for(const [a,b] of lines)for(const [p,q] of [[a,b],[b,a]]) {
      if(!exits.has(key(p)))exits.set(key(p),[]);
      exits.get(key(p)).push(q);
    }
    for(let i=0;i<count;i++) {
      let at=lines[Math.floor(hash(i,salt)*lines.length)][0],before=null;
      const path=[at],lengths=[0];
      for(let k=0;k<legs;k++) {
        const next=exits.get(key(at)).filter(p=>!before||key(p)!==key(before));
        if(!next.length)break;
        const to=next[Math.floor(hash(i*17+k,salt+1)*next.length)];
        lengths.push(lengths.at(-1)+Math.hypot(to[0]-at[0],to[1]-at[1]));
        path.push(to);
        before=at;
        at=to;
      }
      if(path.length>2)trips.push({path,lengths,i});
    }
    return trips;
  };
  const cars=wander(roads,170,16,91).map(({i,...trip})=>({...trip,speed:1.5+hash(i,93)*.9,phase:hash(i,94)*2,
    hue:[[.88,.35,.26],[.95,.93,.88],[.26,.56,.70],[.95,.73,.28],[.35,.42,.47]][i%5]}));
  const follow=({path,lengths},distance)=>{
    const total=lengths.at(-1),lap=((distance%(2*total))+2*total)%(2*total),back=lap>total,d=back?2*total-lap:lap;
    let k=1;
    while(k<lengths.length-1&&lengths[k]<d)k++;
    const [x,z]=path[k-1],[u,v]=path[k],f=(d-lengths[k-1])/(lengths[k]-lengths[k-1]||1),angle=Math.atan2(v-z,u-x);
    return {x:x+(u-x)*f,z:z+(v-z)*f,angle:back?angle+Math.PI:angle,side:back?-1:1};
  };
  // Merchant ships keep to open water, clear of the harbors.
  const open=lanes.filter(line=>line.every(([x,z])=>map.shore(x,z)<-3.5));
  const crossings=wander(open,26,9,95).map(({i,...trip})=>({...trip,speed:2.6,phase:i*31}));
  return (pieces,points,view,t,night,dark)=>{
    const {zoom,yaw}=view,at=lens(view);
    const put=(name,x,y,z,size,angle,more)=>{
      const p=at(x,y,z);
      if(inside(view,p,size*zoom*14+20))pieces.add(name,...p,size*zoom,angle+yaw,more);
    };
    if(view.sky)for(const [i,cloud] of clouds.entries()) {
      const x=((cloud.x+950+t*cloud.speed)%1900)-950;
      // Clouds keep to the open sea and thin out as the camera comes down.
      const size=cloud.size*smooth(-10,-48,map.shore(x,cloud.z))*smooth(2.7,1.7,zoom)*smooth(.35,.7,zoom+.2);
      if(size>.05)put("cloud",x,30+5*hash(i,85),cloud.z,size,.2*Math.sin(i),{seed:hash(i,86)});
    }
    if(zoom>1.1)for(const b of boats) {
      const a=b.phase+b.turn*t*1.1/b.r,x=b.x+b.r*Math.cos(a),z=b.z+b.r*Math.sin(a),angle=a+b.turn*Math.PI/2;
      const p=at(x,-.55+.09*Math.sin(t*1.7+b.phase),z);
      if(!inside(view,p,60))continue;
      const size=1.15*zoom*smooth(1.1,1.7,zoom);
      pieces.add("sail",...p,size,angle+yaw,{seed:hash(b.phase*99,1)});
      if(zoom>2)wake(points,p[0],p[2],angle+yaw,size*.030,t,.7);
    }
    // Buoys grow slowly with the camera and light up after dark.
    if(zoom>.75)for(const [i,[x,z]] of buoys.entries()) {
      const p=at(x,-.35+.12*Math.sin(t*1.3+i*1.7),z);
      if(!inside(view,p,40))continue;
      const size=(2.6+1.15*zoom)*smooth(.75,1.15,zoom);
      pieces.add("buoy",...p,size,yaw+.1*Math.sin(t*.9+i),{seed:hash(i,97)});
      if(night>.2)points.push(p[0],p[1]+2.1*size,p[2],size*4.5,1,.80,.42,.75*night*(.55+.45*Math.sin(t*2.1+i*2.3)));
    }
    for(const f of crossings) {
      const {x,z,angle}=follow(f,(t+f.phase)*f.speed),p=at(x,-.5,z);
      if(!inside(view,p,90))continue;
      const size=.058*Math.max(zoom,1.3);
      pieces.add("mship",...p,size,angle+yaw);
      wake(points,p[0],p[2],angle+yaw,size*1.1,t);
    }
    if(zoom>1.5)for(const g of gulls) {
      const p=at(g.x,9,g.z);
      if(!inside(view,p,130))continue;
      for(let i=0;i<g.n;i++) {
        const a=g.phase+t*.42+i*.5,r=g.r*(1+.18*i),x=g.x+r*Math.cos(a),z=g.z+r*.8*Math.sin(a);
        pieces.add("gull",...at(x,8.5+i*.5+1.2*Math.sin(t*.7+i),z),.62*zoom*smooth(1.5,2.1,zoom),a+Math.PI/2+yaw,{seed:fract(g.phase+i*.31)});
      }
    }
    if(zoom>1.9)for(const car of cars) {
      const {x,z,angle}=follow(car,(t+car.phase*400)*car.speed);
      if(dark(x,z))continue;
      put("car",x-Math.sin(angle)*.26,.06,z+Math.cos(angle)*.26,.62*smooth(1.9,2.4,zoom),angle,{hue:car.hue});
    }
    for(const v of volcanoes) {
      const p=at(v.x,v.y+6*v.size,v.z);
      if(inside(view,p,260)&&zoom>.7)smoke(pieces,p,t,{count:9,rise:12*zoom,size:1.5*zoom,drift:8*zoom,spread:.4*zoom,speed:.07,from:[.38,.34,.34],to:[.86,.86,.88]});
    }
    if(zoom>3)for(const h of towns()) {
      const p=at(h.x+h.fx,1.75,h.z+h.fz);
      if(inside(view,p,30)&&!dark(h.x,h.z))smoke(pieces,p,t,{count:6,rise:2.7*zoom,size:.36*zoom,drift:1.1*zoom,spread:.04*zoom,speed:.13,from:[.66,.66,.67],to:[.88,.88,.89],seed:h.seed});
    }
  };
}

// Mist, smog and smouldering ground lie where Rust says. Soft particles hang at several heights.
export function mist(view,el) {
  const root=el("stage").getBoundingClientRect(),banks=[],embers=[],showers=[];
  if(!view.fx)return {banks,embers,showers};
  const near=(node,add)=>{
    const m=node.getScreenCTM();
    if(!m)return;
    const x=m.e-root.left,y=m.f-root.top;
    if(x>-180 && x<view.w+180 && y>-140 && y<view.h+140)add(x,y);
  };
  const thin=view.zoom>3.2?.5:1;
  for(const [i,node] of document.querySelectorAll("#fumes .haze").entries())
    near(node,(x,y)=>banks.push({x,y,seed:i*1.9,hue:[.50,.45,.36],alpha:.085*thin}));
  for(const [i,node] of document.querySelectorAll("#fumes .smoulder").entries())
    near(node,(x,y)=>embers.push({x,y,seed:i*.37%1}));
  if(view.sky)for(const [i,node] of document.querySelectorAll("#showers>[data-size]").entries())
    near(node,(x,y)=>showers.push({x,y,kind:node.dataset.sky,seed:hash(i,3),
      reach:Number(node.dataset.size)*1.15*view.zoom}));
  return {banks,embers,showers};
}
// The weather over one local area: a low bank of fog, or a cloud and whatever falls from it, if
// anything does.
export function shower(points,{x,y,kind,seed,reach},t,view) {
  const z=y/view.pitch,snow=kind==="snow",storm=kind==="storm",tall=16+Math.min(70,reach*.7);
  const soft=(n,high,size,shade,alpha)=>{
    for(let i=0;i<n;i++) {
      const a=i*2.4+seed*9,r=reach*.7*Math.sqrt((i+.5)/n);
      points.push(x+r*Math.cos(a)+reach*.12*Math.sin(t*.13+a),high+5*Math.sin(t*.3+a),z+r*Math.sin(a),size,...shade,alpha);
    }
  };
  if(kind==="cloud")return soft(4,tall,24+reach*1.6,[.60,.66,.74],.20);
  if(kind==="fog")return soft(5,8+reach*.08,24+reach*1.5,[.90,.94,.98],view.zoom>5?.15:.21);
  soft(3,tall,24+reach*1.5,snow?[.80,.86,.94]:storm?[.13,.14,.24]:[.27,.35,.47],storm?.40:snow?.15:.28);
  const n=Math.round(Math.max(2,Math.min(snow?22:storm?20:14,reach*(snow?.34:storm?.32:.24)))),speed=snow?.16:storm?1.5:1.15;
  for(let i=0;i<n;i++) {
    const u=fract(t*speed+hash(i,seed*9999)),a=i*2.4+seed*50,r=reach*Math.sqrt((i+.5)/n);
    const sway=snow?9*Math.sin(t*.9+i*1.7):-14*u,px=x+r*Math.cos(a)+sway,pz=z+r*Math.sin(a),py=tall*(1-u);
    // A dark rim keeps drops and flakes readable over pale fields.
    const show=Math.min(1,u*5);
    if(snow)points.push(px,py,pz,11,.20,.30,.45,.42*show,px,py,pz,6,1,1,1,show);
    else {
      points.push(px+.8,py+3,pz,9,.05,.13,.28,.40*show,px+2.4,py+10,pz,9,.05,.13,.28,.40*show);
      for(let k=0;k<5;k++)points.push(px+k*.8,py+k*3,pz,4.2,.82,.93,1,show*(1-k*.14));
    }
  }
  // Lightning: a double flash twice in a minute or so, never in step with the next storm.
  if(storm) {
    const beat=t*.025+seed*70,f=fract(beat)*9.2;
    if(f<.018||f>.03&&f<.042) {
      const side=(hash(Math.floor(beat),seed*50)-.5)*reach;
      points.push(x+side,tall,z,reach*3.2,.80,.86,1,.5);
      let bx=x+side;
      for(let k=0;k<=12;k++) {
        bx+=(hash(k,Math.floor(beat))-.5)*10;
        points.push(bx,tall*(1-k/12),z,5.5,1,1,.92,1);
      }
    }
  }
}
