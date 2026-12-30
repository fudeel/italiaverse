// The flight over Italy on the home page. It draws the map of the game itself: the same land,
// towns, troops and light, with the meshes from the WebAssembly client. It runs in a worker
// where the browser can hand over a canvas, so the page scrolls smoothly while it loads.
import {program,hash,smooth} from "./camera.js";
import {objectVertex,objectFragment,makeModels,shadowMap,daylight,muster,color} from "./models.js";
import {landscape,ground,water} from "./terrain.js";
import {ribbons,polylines,ease,STYLE} from "./ribbons.js";
import {plant,settle} from "./scatter.js";
import {particles,wildlife,fireworks,wake,trail} from "./life.js";
import {HUES} from "./regions.js";

const RAD=Math.PI/180;
const at=(lat,lon)=>[(lon-12.5)*75,(42-lat)*100];
const ROMA=at(41.89,12.48),AQUILA=at(42.35,13.40),NAPOLI=at(40.85,14.27),TERAMO=at(42.66,13.70),BOLOGNA=at(44.49,11.34);
// Open ground under the Gran Sasso, wide enough for two armies.
const FIELD=[90,-78];

// Where the camera stands in each chapter. `span` is the ground it shows, in kilometres, `side`
// where the subject lies on a wide screen, `tint` how much the governments color the land and
// `act` what happens there.
const COUNTRY={spot:[14,62],span:930,tall:1130};
const TOUR=[
  {...COUNTRY,yaw:-11,tilt:47,hour:9.4,side:.68,tint:.5},
  {act:"region",follow:true,yaw:-8,tilt:58,hour:11.5,side:.66,tint:1.25},
  {act:"trade",spot:[BOLOGNA[0]+4,BOLOGNA[1]-2],span:150,yaw:24,tilt:38,hour:14.6,side:.34,tint:.30},
  {act:"war",spot:[FIELD[0]+4,FIELD[1]+3],span:66,yaw:-20,tilt:32,hour:18.4,side:.64,tint:.3},
  {act:"sea",spot:[NAPOLI[0]-2,NAPOLI[1]+7],span:155,yaw:16,tilt:35,hour:19.5,side:.35,tint:.24},
  {act:"night",spot:[22,56],span:930,tall:1120,yaw:9,tilt:49,hour:23,side:.67,tint:.9},
  {act:"party",spot:[ROMA[0],ROMA[1]+1],span:62,tall:80,yaw:-20,tilt:31,hour:21.2,side:.5,drop:.70,tint:.2}
];
// The whole country with one region in the light, to choose where to start.
const CHOICE=[{act:"region",...COUNTRY,whole:true,yaw:0,tilt:62,hour:11.5,side:.64,drop:.5,tint:1.1}];

async function engine() {
  const meshes=new Map(),facts={};
  let wasm;
  const text=(p,n)=>new TextDecoder().decode(new Uint8Array(wasm.memory.buffer,p,n));
  const host={
    mesh(p,n,angle,ptr,count){meshes.set(text(p,n),{angle,vertices:new Float32Array(wasm.memory.buffer,ptr,count).slice()})},
    html(p,n,q,m){facts[text(p,n)]=text(q,m)},
    attr(p,n,q,m,v,k){facts[text(p,n)+"."+text(q,m)]=text(v,k)},
    post(){},alert(){}
  };
  const get=url=>fetch(url).then(r=>{if(!r.ok)throw Error(url);return r});
  const [module,geo,catalog,image]=await Promise.all([
    WebAssembly.instantiateStreaming(get("/game.wasm"),{host}),
    get("/api/map").then(r=>r.text()),get("/catalog.json").then(r=>r.text()),
    get("/landscape.png").then(r=>r.blob()).then(b=>createImageBitmap(b,{colorSpaceConversion:"none",premultiplyAlpha:"none"}))
  ]);
  wasm=module.instance.exports;
  for(const message of ["catalog:"+catalog,"geo:"+geo]) {
    const bytes=new TextEncoder().encode(message),ptr=wasm.allocate(bytes.length);
    new Uint8Array(wasm.memory.buffer,ptr,bytes.length).set(bytes);
    wasm.event(ptr,bytes.length,0,0,0);
  }
  const line=id=>facts.map.match(new RegExp('id="'+id+'"[^>]* d="([^"]*)"'))[1];
  return {meshes,image,topo:JSON.parse(geo),places:JSON.parse(facts["world.data-places"]),
    streams:JSON.parse(facts["world.data-rivers"]),roads:polylines(line("roadbed")),
    lanes:polylines(facts.map.match(/d="([^"]*)" stroke="#9fdcff"/)?.[1])};
}

// Outlines of the regions from the same map file as the borders of the game.
function atlas({transform:{scale,translate},arcs,objects}) {
  const lines=arcs.map(points=>{
    let x=0,y=0;
    return points.map(([dx,dy])=>[((x+=dx)*scale[0]+translate[0]-12.5)*75,(42-((y+=dy)*scale[1]+translate[1]))*100]);
  });
  const sides=arcs.map(()=>new Set()),uses=arcs.map(()=>0),home=[],land=Array.from({length:20},()=>new Path2D());
  const boxes=Array.from({length:20},()=>[1e9,1e9,-1e9,-1e9]);
  for(const g of objects.provinces.geometries) {
    const r=g.properties.reg_istat_code_num-1;
    home.push(r);
    for(const ring of g.type==="Polygon"?g.arcs:g.arcs.flat()) {
      let first=true;
      for(const n of ring) {
        const i=n<0?~n:n;
        sides[i].add(r);
        uses[i]++;
        for(const [x,z] of n<0?[...lines[i]].reverse():lines[i]) {
          first?land[r].moveTo(x,z):land[r].lineTo(x,z);
          first=false;
          const b=boxes[r];
          if(ring.length>1||lines[i].length>60){b[0]=Math.min(b[0],x);b[1]=Math.min(b[1],z);b[2]=Math.max(b[2],x);b[3]=Math.max(b[3],z)}
        }
      }
      land[r].closePath();
    }
  }
  return {land,home,boxes,
    borders:lines.filter((_,i)=>sides[i].size>1),
    outline:r=>lines.filter((_,i)=>sides[i].has(r)&&(sides[i].size>1||uses[i]===1))};
}

// The color of every government, a glow along the borders, and the shade that falls on the rest
// of the country while one region is in the light. Drawn from above, as the game does it.
function claims(gl,map) {
  const box=[-460,-520,930,1190];
  const make=(unit,scale)=>{
    const w=Math.round(box[2]*scale),h=Math.round(box[3]*scale);
    const canvas=self.document?Object.assign(document.createElement("canvas"),{width:w,height:h}):new OffscreenCanvas(w,h);
    gl.activeTexture(unit);
    gl.bindTexture(gl.TEXTURE_2D,gl.createTexture());
    for(const [k,v] of [[gl.TEXTURE_MIN_FILTER,gl.LINEAR],[gl.TEXTURE_WRAP_S,gl.CLAMP_TO_EDGE],[gl.TEXTURE_WRAP_T,gl.CLAMP_TO_EDGE]])gl.texParameteri(gl.TEXTURE_2D,k,v);
    gl.activeTexture(gl.TEXTURE0);
    const ctx=canvas.getContext("2d");
    ctx.setTransform(scale,0,0,scale,-box[0]*scale,-box[1]*scale);
    ctx.lineJoin=ctx.lineCap="round";
    return ctx;
  };
  const tint=make(gl.TEXTURE2,1),glow=make(gl.TEXTURE5,1),veil=make(gl.TEXTURE6,.4);
  const send=(unit,ctx,inner,format)=>{
    gl.activeTexture(unit);
    gl.texImage2D(gl.TEXTURE_2D,0,inner,format,gl.UNSIGNED_BYTE,ctx.canvas);
    gl.activeTexture(gl.TEXTURE0);
  };
  tint.fillStyle="#8a8f7c";
  tint.fillRect(...box);
  tint.lineWidth=1.4;
  map.land.forEach((path,r)=>{
    tint.fillStyle=tint.strokeStyle=HUES[r];
    tint.fill(path,"evenodd");
    tint.stroke(path);
  });
  glow.fillRect(...box);
  glow.globalCompositeOperation="lighter";
  glow.globalAlpha=.17;
  glow.strokeStyle="#fff";
  const borders=new Path2D();
  for(const run of map.borders)run.forEach(([x,z],i)=>i?borders.lineTo(x,z):borders.moveTo(x,z));
  for(const width of [8,5,2.4]){glow.lineWidth=width;glow.stroke(borders)}
  send(gl.TEXTURE2,tint,gl.RGB,gl.RGB);
  send(gl.TEXTURE5,glow,gl.R8,gl.RED);
  let drawn;
  return {box,dim(region,level) {
    const key=region+","+Math.round(level*24);
    if(drawn===key)return;
    drawn=key;
    const v=Math.round(level*255);
    veil.fillStyle=`rgb(${v},${v},${v})`;
    veil.fillRect(...box);
    veil.fillStyle=veil.strokeStyle="#000";
    veil.lineWidth=3;
    veil.fill(map.land[region],"evenodd");
    veil.stroke(map.land[region]);
    send(gl.TEXTURE6,veil,gl.R8,gl.RED);
  }};
}

// The shortest way over the roads of the game, for whoever travels in a scene.
function journeys(roads) {
  const key=([x,z])=>Math.round(x*4)+","+Math.round(z*4),nodes=new Map();
  for(const [a,b] of roads)for(const [p,q] of [[a,b],[b,a]]) {
    if(!nodes.has(key(p)))nodes.set(key(p),{p,ways:[]});
    nodes.get(key(p)).ways.push(q);
  }
  const all=[...nodes.values()];
  const near=([x,z])=>all.reduce((a,b)=>Math.hypot(b.p[0]-x,b.p[1]-z)<Math.hypot(a.p[0]-x,a.p[1]-z)?b:a).p;
  return (...stops)=>{
    const path=[];
    for(let i=1;i<stops.length;i++) {
      const from=near(stops[i-1]),to=near(stops[i]);
      const cost=new Map([[key(from),0]]),back=new Map(),open=[from];
      while(open.length) {
        const here=open.splice(open.reduce((m,p,k)=>cost.get(key(p))<cost.get(key(open[m]))?k:m,0),1)[0];
        if(key(here)===key(to))break;
        for(const next of nodes.get(key(here)).ways) {
          const c=cost.get(key(here))+Math.hypot(next[0]-here[0],next[1]-here[1]);
          if(c<(cost.get(key(next))??1e9)){cost.set(key(next),c);back.set(key(next),here);open.push(next)}
        }
      }
      const leg=[to];
      while(back.has(key(leg[0]))&&key(leg[0])!==key(from))leg.unshift(back.get(key(leg[0])));
      path.push(...leg.slice(path.length?1:0));
    }
    const lengths=[0];
    for(let i=1;i<path.length;i++)lengths.push(lengths[i-1]+Math.hypot(path[i][0]-path[i-1][0],path[i][1]-path[i-1][1]));
    return {path,total:lengths.at(-1),at(d) {
      let k=1;
      while(k<lengths.length-1&&lengths[k]<d)k++;
      const [x,z]=path[k-1],[u,v]=path[k],f=Math.max(0,Math.min(1,(d-lengths[k-1])/(lengths[k]-lengths[k-1]||1)));
      return {x:x+(u-x)*f,z:z+(v-z)*f,angle:Math.atan2(v-z,u-x)};
    }};
  };
}

function theatre(gl,{meshes,image,topo,places,streams,roads,lanes},quality,stops) {
  const map=landscape(image),borders=atlas(topo),land=ground(gl,map),sea=water(gl),lines=ribbons(gl),claim=claims(gl,borders);
  const object=program(gl,objectVertex,objectFragment),models=makeModels(gl,meshes);
  const pieces=models.batch(),flock=models.batch(),cloud=particles(gl);
  let shadows=shadowMap(gl,quality.shadow);
  gl.activeTexture(gl.TEXTURE0);
  gl.bindTexture(gl.TEXTURE_2D,gl.createTexture());
  gl.pixelStorei(gl.UNPACK_COLORSPACE_CONVERSION_WEBGL,gl.NONE);
  gl.texImage2D(gl.TEXTURE_2D,0,gl.RGB,gl.RGB,gl.UNSIGNED_BYTE,image);
  for(const [k,v] of [[gl.TEXTURE_MAG_FILTER,gl.LINEAR],[gl.TEXTURE_MIN_FILTER,gl.LINEAR],
    [gl.TEXTURE_WRAP_S,gl.CLAMP_TO_EDGE],[gl.TEXTURE_WRAP_T,gl.CLAMP_TO_EDGE]])gl.texParameteri(gl.TEXTURE_2D,k,v);
  const height=(x,z)=>Math.max(.02,map.height(x,z));
  lines.set("rivers",streams.map(r=>r.points),height,{style:STYLE.river,width:1.3,pixels:.8,widths:streams.map(r=>r.width)});
  lines.set("roads",roads,height,{style:STYLE.road,width:.80,pixels:.6,ink:[1,1,1,.9]});
  lines.set("lanes",lanes,()=>.02,{style:STYLE.lane,width:.10,pixels:1.15,ink:[.80,.95,1,.62],step:400});
  lines.set("frontiers",borders.borders.map(run=>ease(run,.7)),height,{style:STYLE.region,width:.42,pixels:1.2,ink:[1,.98,.90,.62]});
  const {trees,clear}=plant(map,roads,streams,places);
  const wild=models.fixed(trees);
  const streets=settle(places,places.towns.map(t=>t.capital?8:4).join(),map,clear),towns=models.fixed(streets);
  const lamps=streets.filter(h=>h.lift===0);
  const hearths=streets.filter(h=>h.type==="house"&&h.seed<.28).map(h=>{
    const c=Math.cos(h.angle),s=Math.sin(h.angle);
    return {x:h.x,z:h.z,seed:h.seed,fx:.46*c+.32*s,fz:.46*s-.32*c};
  });
  const life=wildlife(map,roads,lanes,places.buoys,trees.filter(a=>a.smoke),()=>hearths);

  // Trade between the great cities, for the chapter at night.
  const seats=places.towns.filter(t=>t.capital);
  const near=(x,z)=>seats.reduce((a,b)=>Math.hypot(b.x-x,b.z-z)<Math.hypot(a.x-x,a.z-z)?b:a);
  const cities=[at(45.07,7.69),at(45.46,9.19),at(45.44,12.34),at(43.77,11.25),ROMA,NAPOLI,at(41.12,16.87),at(38.12,13.36),at(39.22,9.12)].map(([x,z])=>near(x,z));
  const deals=[[0,1],[1,2],[1,3],[2,3],[3,4],[4,5],[5,6],[5,7],[4,8],[7,8],[2,6]].map(([a,b],i)=>{
    const [p,q]=[cities[a],cities[b]],bend=(i%2?1:-1)*.16,run=[];
    for(let k=0;k<=36;k++) {
      const u=k/36,w=4*u*(1-u)*bend;
      run.push([p.x+(q.x-p.x)*u-(q.z-p.z)*w,p.z+(q.z-p.z)*u+(q.x-p.x)*w]);
    }
    return run;
  });
  lines.set("deals",deals,()=>15,{style:STYLE.cargo,width:.6,pixels:2.5,ink:[1,.86,.50,.95]});

  const route=journeys(roads);
  const convoys=[
    [route(at(44.80,10.33),at(44.65,10.93),BOLOGNA,at(44.29,11.88)),"rig1",3.2],[route(at(44.84,11.62),BOLOGNA,at(43.93,10.92)),"rig0",2.6],
    [route(at(44.29,11.88),BOLOGNA,at(44.65,10.93),at(45.16,10.79)),"rig2",2.9],[route(BOLOGNA,at(44.42,12.20)),"rig3",2.3]
  ];
  const columns=[
    [route(at(42.40,12.86),AQUILA,TERAMO),[14,4,2,0,0],HUES[11],0],[route(at(43.11,12.39),at(42.85,13.58)),[8,0,3,4,0],HUES[11],.45],
    [route(at(42.46,14.21),TERAMO),[9,3,0,0,0],HUES[12],.2]
  ];

  let chosen=-1,centre=[0,0],reach=300;
  const pick=r=>{
    if(r===chosen)return;
    chosen=r;
    const [a,b,c,d]=borders.boxes[r];
    centre=[(a+c)/2,(b+d)/2];
    reach=Math.max(170,1.75*Math.max(c-a,(d-b)*.95));
    lines.set("own",borders.outline(r).map(run=>ease(run,.7)),height,{style:STYLE.region,width:.7,pixels:2.6,ink:[1,.86,.42,1]});
    lines.set("casing",borders.outline(r).map(run=>ease(run,.7)),height,{style:STYLE.region,width:1,pixels:4.4,ink:[.03,.12,.16,.7]});
  };
  pick(11);

  // The camera between two chapters: it rises on the way and comes down again.
  const eye={x:14,z:72,zoom:.8,lift:0};
  function camera(p,w,h,t,lean) {
    const i=Math.max(0,Math.min(stops.length-2,Math.floor(p))),f=smooth(.16,.84,p-i),portrait=w<h*.95;
    const frame=stop=>{
      const spot=stop.follow?centre:stop.spot,pitch=Math.sin(stop.tilt*RAD),span=stop.follow?reach:stop.span;
      const tall=stop.tall??span*.72,zoom=stop.whole?Math.min(w*(portrait?.96:.66)/890,h*.95/(stop.tall*pitch)):portrait?Math.min(w/(span*(stop.tall?.88:.66)),h*.62/(tall*pitch)):Math.min(w*.62/(span*.80),h/(tall*pitch));
      return {spot,zoom,sx:portrait?.5:stop.side,sy:stop.drop??(portrait?.35:.5),yaw:stop.yaw,tilt:stop.tilt,hour:stop.hour,tint:stop.tint};
    };
    const a=frame(stops[i]),b=frame(stops[i+1]??stops[i]),mix=(u,v)=>u+(v-u)*f;
    const gap=Math.hypot(b.spot[0]-a.spot[0],b.spot[1]-a.spot[1])*Math.min(a.zoom,b.zoom)/Math.hypot(w,h);
    const rise=Math.max(0,Math.min(1.5,Math.log(1+gap*2.2)))*Math.sin(Math.PI*f);
    const zoom=Math.exp(mix(Math.log(a.zoom),Math.log(b.zoom))-rise);
    const yaw=(mix(a.yaw,b.yaw)+2.6*Math.sin(t*.07)+lean[0]*3.5)*RAD,pitch=Math.sin((mix(a.tilt,b.tilt)+rise*9+lean[1]*2)*RAD);
    const c=Math.cos(yaw),s=Math.sin(yaw),x=mix(a.spot[0],b.spot[0]),z=mix(a.spot[1],b.spot[1]);
    const view={w,h,zoom,pitch,yaw,c,s,left:x*c-z*s-w*mix(a.sx,b.sx)/zoom,top:(x*s+z*c)*pitch-h*mix(a.sy,b.sy)/zoom,natural:true,
      hour:mix(a.hour,b.hour),tint:mix(a.tint,b.tint),x,z};
    view.rise=(x,z)=>{
      const u=x/zoom+view.left,v=z/zoom+view.top/pitch;
      return height(u*c+v*s,v*c-u*s)*zoom;
    };
    return view;
  }

  let view;
  return {pick,provinces:HUES.map((_,r)=>borders.home.filter(q=>q===r).length),
    // The region under a point of the page, or -1 for the sea and the countries around.
    region(px,py) {
      if(!view)return -1;
      const u=px/view.zoom+view.left,v=(py/view.zoom+view.top)/view.pitch;
      const id=map.id(u*view.c+v*view.s,v*view.c-u*view.s);
      return id>1?borders.home[id-2]??-1:-1;
    },
    resize(next){shadows.free();shadows=shadowMap(gl,next.shadow)},
    draw({p,w,h,t,ratio,lean,moving}) {
      view=camera(p,w,h,t,lean);
      const {left,top,pitch,zoom,c,s}=view,canvas=gl.canvas;
      const width=Math.round(w*ratio),tall=Math.round(h*ratio);
      if(canvas.width!==width||canvas.height!==tall){canvas.width=width;canvas.height=tall}
      const sky=daylight(view.hour,view.yaw),near=act=>{const k=stops.findIndex(stop=>stop.act===act);return k<0?0:1-smooth(.35,.75,Math.abs(p-k))};
      claim.dim(chosen,.48*near("region"));
      const activate=shader=>{
        gl.useProgram(shader.id);
        gl.uniform2f(shader.viewport,w,h);
        gl.uniform2f(shader.slope,pitch,Math.sqrt(1-pitch*pitch));
        gl.uniform2f(shader.turn,c,s);
        gl.uniform3f(shader.frame,left,top,zoom);
        gl.uniform1f(shader.time,t);
        gl.uniform1f(shader.night,sky.night);
        gl.uniform1f(shader.winter,0);
        gl.uniform3fv(shader.sun,sky.sun);
        gl.uniform3fv(shader.sunlight,sky.sunlight);
        gl.uniform3fv(shader.skylight,sky.skylight);
        gl.uniform4f(shader.reach,w,h/pitch,Math.max(60,20*zoom),Math.max(190,44*zoom));
        gl.uniform1i(shader.shade,3);
        if(shader.tint){gl.uniform1i(shader.tint,2);gl.uniform1i(shader.frontier,5);gl.uniform1f(shader.calm,1-near("region"));gl.uniform1f(shader.bold,.7*near("region"));gl.uniform1f(shader.dusk,.7*near("region"));gl.uniform1f(shader.overcast,1);gl.uniform4f(shader.tintFrame,...claim.box)}
        if(shader.veil){gl.uniform1i(shader.veil,6);gl.uniform4f(shader.veilFrame,...claim.box)}
        if(shader.politics)gl.uniform1f(shader.politics,view.tint);
      };
      const points=[],flat=(x,z)=>[(x*c-z*s-left)*zoom,(x*s+z*c-top/pitch)*zoom];
      const seen=(x,z,m=160)=>{const [u,v]=flat(x,z);return u>-m&&u<w+m&&v*pitch>-m&&v*pitch<h+m};
      // A marker as the map of the game knows it, so troops fight and march the same way.
      const marker=(key,x,z,size,angle,more)=>{
        const [u,v]=flat(x,z);
        muster(pieces,points,{key,x:u,y:v*pitch,size,angle:angle+view.yaw,seed:.3,animated:false,troop:/^m(soldier|cavalry|cannon|ranger)$/.test(key),
          element:{classList:{contains:()=>false},dataset:{}},hue:color(more.dye??HUES[11]),...more},t,view,moving);
      };
      life(flock,points,view,t,sky.night,()=>false);
      if(near("trade")>0)for(const [road,rig,speed] of convoys)for(let i=0;i<3;i++) {
        const d=(t*speed+i*road.total/3)%road.total,{x,z,angle}=road.at(d);
        if(!seen(x,z))continue;
        const [u,v]=flat(x,z),size=.078*zoom*near("trade");
        pieces.add(rig,u,height(x,z)*zoom,v,size,angle+view.yaw,{seed:i*.3,hue:color(HUES[7])});
        if(moving)trail(pieces,u,v,angle+view.yaw,size,t);
      }
      if(near("war")>0) {
        const size=.058*zoom*near("war");
        for(const [road,army,dye,phase] of columns) {
          const goal=road.total-5.5,d=(t*1.15+phase*goal)%(goal+4),{x,z,angle}=road.at(Math.min(d,goal));
          marker("msoldier",x,z,size,angle,{army,dye,vehicle:true,animated:d<goal,seed:phase+.2,element:{classList:{contains:()=>false},dataset:{hue:dye}}});
        }
        marker("msoldier",FIELD[0]-7,FIELD[1],size*1.5,0,{army:[20,5,3,0,0],dye:HUES[11],battle:{dataset:{battle:"true",foe:HUES[12]}},element:{classList:{contains:()=>false},dataset:{hue:HUES[11]}}});
      }
      if(near("sea")>0)for(const [i,key] of ["msiegeship","msiegeship","mcruiser","myacht","mship"].entries()) {
        const a=i*1.26+t*.045,r=[9,13,11,17,20][i],x=NAPOLI[0]-15+r*Math.cos(a)*1.15,z=NAPOLI[1]+15+r*Math.sin(a)*.62,angle=Math.atan2(Math.cos(a)*.62,-Math.sin(a)*1.15);
        if(map.shore(x,z)>-1.4||!seen(x,z))continue;
        const [u,v]=flat(x,z),size=.068*zoom*near("sea");
        pieces.add(key,u,Math.sin(t*1.5+i)*size*1.6-.5*zoom,v,size,angle+view.yaw,{seed:i*.2});
        wake(points,u,v,angle+view.yaw,size,t,1.3);
      }
      if(near("party")>0&&moving)for(const [i,[dx,dz]] of [[-11,-9],[2,-14],[14,-8]].entries()) {
        const [u,v]=flat(ROMA[0]+dx,ROMA[1]+dz);
        fireworks(pieces,[u,v],t+i*2.1,.052*zoom*near("party"),i*.37);
      }
      if(near("region")>0) {
        const seat=seats.filter(q=>borders.home[places.towns.indexOf(q)]===chosen)[0];
        if(seat) {
          const [u,v]=flat(seat.x,seat.z),k=near("region")*Math.min(1.5,.7+zoom*.16);
          pieces.add("mbanner",u,height(seat.x,seat.z)*zoom+6,v,k*.95,.12+view.yaw*.2,{hue:color(HUES[chosen]),seed:.4});
        }
      }
      if(sky.night>.05) {
        const lamp=(q,y,out,size,alpha)=>{const [u,v]=flat(q.x,q.z);if(u>-90&&u<w+90&&v>-90&&v<h/pitch+90)points.push(u,y*zoom,v+out,size,1,.72,.32,alpha*sky.night)};
        const far=1-smooth(1.2,2.4,zoom);
        for(const town of places.towns) {
          lamp(town,2,0,Math.max(town.capital?46:26,town.r*zoom*(town.capital?4.2:3.2)),.26+.30*far);
          if(far>0)lamp(town,2,0,town.capital?15:9,far);
        }
        if(zoom>1.3)for(const house of lamps)lamp(house,.6,.9*zoom,(1.5+1.3*house.seed)*zoom,.85);
      }
      // At night, small lights run along every deal.
      if(near("night")>0)for(const [i,run] of deals.entries())for(let k=0;k<3;k++) {
        const u=((t*.07+i*.31+k/3)%1)*36,j=Math.min(35,Math.floor(u)),f=u-j,[a,b]=[run[j],run[j+1]],[x,z]=flat(a[0]+(b[0]-a[0])*f,a[1]+(b[1]-a[1])*f);
        points.push(x,15*zoom,z,13,1,.93,.66,near("night"));
      }
      pieces.upload();
      flock.upload();

      gl.enable(gl.DEPTH_TEST);
      gl.depthMask(true);
      gl.disable(gl.BLEND);
      gl.bindFramebuffer(gl.FRAMEBUFFER,shadows.target);
      gl.viewport(0,0,shadows.size,shadows.size);
      gl.clear(gl.DEPTH_BUFFER_BIT);
      gl.enable(gl.POLYGON_OFFSET_FILL);
      gl.polygonOffset(1.5,3);
      activate(land.shader);
      gl.uniform1i(land.shader.shade,4);
      land.draw(view,true);
      activate(object);
      gl.uniform1i(object.shade,4);
      gl.uniform1i(object.shadow,1);
      wild.draw(object,view,true);
      towns.draw(object,view,true);
      pieces.draw(object);
      flock.draw(object);
      gl.disable(gl.POLYGON_OFFSET_FILL);
      gl.bindFramebuffer(gl.FRAMEBUFFER,null);
      gl.viewport(0,0,width,tall);
      gl.clearColor(.04,.27,.40,1);
      gl.clear(gl.COLOR_BUFFER_BIT|gl.DEPTH_BUFFER_BIT);
      activate(land.shader);
      land.draw(view);
      activate(sea.shader);
      gl.uniform1i(sea.shader.atlas,0);
      sea.draw(view);
      activate(lines.shader);
      gl.enable(gl.BLEND);
      gl.blendFunc(gl.SRC_ALPHA,gl.ONE_MINUS_SRC_ALPHA);
      gl.depthMask(false);
      lines.draw(["lanes","rivers","roads"]);
      gl.depthMask(true);
      gl.disable(gl.BLEND);
      activate(object);
      gl.uniform1i(object.shadow,0);
      gl.uniform1i(object.hidden,0);
      wild.draw(object,view);
      towns.draw(object,view);
      activate(lines.shader);
      gl.enable(gl.BLEND);
      gl.depthMask(false);
      if(zoom<2.6)lines.draw(["frontiers"]);
      if(near("region")>.4)lines.draw(["casing","own"]);
      if(near("night")>.2)lines.draw(["deals"]);
      gl.depthMask(true);
      gl.disable(gl.BLEND);
      activate(object);
      pieces.draw(object);
      flock.draw(object);
      if(points.length) {
        activate(cloud.shader);
        gl.enable(gl.BLEND);
        gl.depthMask(false);
        cloud.draw(points,ratio);
        gl.disable(gl.BLEND);
        gl.depthMask(true);
      }
    }
  };
}

// Messages in: size, scroll, region, point, lean and run. Messages out: ready, over and fail.
export function flight(canvas,start,tell) {
  const steps=[{ratio:1.75,pixels:3200000,shadow:2048},{ratio:1.25,pixels:1700000,shadow:1536},{ratio:1,pixels:900000,shadow:1024}];
  const state={w:1,h:1,dpr:1,p:0,goal:0,region:11,lean:[0,0],aim:[0,0],run:true,calm:false,...start};
  let level=start.light?1:0,stage,queued=false,last=0,clock=20,slow=0,frames=0,under=-2;
  const wake=()=>{if(!queued&&stage&&state.run){queued=true;requestAnimationFrame(frame)}};
  function frame(now) {
    queued=false;
    if(!state.run)return;
    const gap=now-last,dt=Math.min(.1,gap*.001);
    // Fewer pixels when frames take long, and only the picture where nothing helps.
    if(!state.calm&&gap<1500&&++frames>12) {
      slow=Math.max(0,slow+(gap>30?Math.min(8,gap/24):-1));
      if(slow>(level<2?70:260)) {
        if(level===2&&gap>150){state.run=false;return tell({fail:"No graphics card",still:true})}
        if(level<2)stage.resize(steps[++level]);
        slow=frames=0;
      }
    }
    last=now;
    if(!state.calm)clock+=dt;
    const follow=state.calm?1:1-Math.exp(-Math.min(.5,gap*.001)*4.2);
    state.p+=(state.goal-state.p)*follow;
    for(const k of [0,1])state.lean[k]+=(state.aim[k]-state.lean[k])*(1-Math.exp(-dt*2.4));
    stage.pick(state.region);
    const {ratio,pixels}=steps[level];
    stage.draw({p:state.p,w:state.w,h:state.h,t:clock,lean:state.lean,moving:!state.calm,
      ratio:Math.min(state.dpr,ratio,Math.sqrt(pixels/(state.w*state.h)))});
    if(!state.calm||Math.abs(state.goal-state.p)>.0005)wake();
  }
  const gl=canvas.getContext("webgl2",{alpha:false,antialias:true,powerPreference:"high-performance"});
  if(!gl)tell({fail:"WebGL 2"});
  else engine().then(parts=>{
    stage=theatre(gl,parts,steps[level],start.choice?CHOICE:TOUR);
    state.p=state.goal;
    last=performance.now();
    frame(last);
    if(gl.getError()!==gl.NO_ERROR)throw Error("Unable to draw");
    tell({ready:true,provinces:stage.provinces});
  }).catch(error=>tell({fail:String(error)}));
  canvas.addEventListener("webglcontextlost",event=>{event.preventDefault();state.run=false;tell({fail:"Context lost"})});
  return message=>{
    if(message.point) {
      const over=stage?stage.region(...message.point):-1;
      if(over!==under||message.click)tell({over:under=over,click:message.click});
      return;
    }
    Object.assign(state,message);
    wake();
  };
}

if(!self.document) {
  let steer;
  self.onmessage=({data})=>{
    if(data.canvas)steer=flight(data.canvas,data.start,message=>self.postMessage(message));
    else steer?.(data);
  };
}
